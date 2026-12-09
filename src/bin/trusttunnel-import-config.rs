//! One-shot, administrator-authorized profile creation.
//! No user-selected privileged paths or network operations.

#[path = "../config_bytes.rs"]
mod config_bytes;
#[path = "../profile_patch.rs"]
mod profile_patch;
#[path = "../profile_store.rs"]
#[allow(dead_code)]
mod profile_store;

#[path = "support/routing.rs"]
mod routing;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::ExitCode;

#[cfg(test)]
fn publish(directory: &Path, bytes: &[u8], owner: u32) -> io::Result<()> {
    publish_named(directory, "client.toml", bytes, owner)
}

#[cfg(test)]
fn publish_named(directory: &Path, name: &str, bytes: &[u8], owner: u32) -> io::Result<()> {
    config_bytes::validate(bytes)
        .map_err(|message| io::Error::new(io::ErrorKind::InvalidData, message))?;
    let temporary = directory.join(format!(".import-{}", std::process::id()));
    let destination = directory.join(name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?;
    let result = (|| {
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        if file.metadata()?.uid() != owner {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Unexpected file owner",
            ));
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        // Atomic no-clobber publication, including existing symlinks.
        fs::hard_link(&temporary, &destination)?;
        Ok(())
    })();
    drop(file);
    let cleanup = fs::remove_file(&temporary);
    result?;
    cleanup?;
    File::open(directory)?.sync_all()
}

fn parse_stopped(text: &str) -> io::Result<bool> {
    let property = |key: &str| {
        let mut values = text
            .lines()
            .filter_map(|line| line.split_once('='))
            .filter_map(|(name, value)| (name == key).then_some(value));
        let value = values.next().ok_or(io::ErrorKind::InvalidData)?;
        if values.next().is_some() {
            return Err(io::ErrorKind::InvalidData);
        }
        Ok(value)
    };
    let active = property("ActiveState")?;
    let job = property("Job")?;
    // systemctl prints an empty Job value for job ID 0 on recent systemd.
    let idle = if job.is_empty() {
        true
    } else {
        job.parse::<u32>().map_err(|_| io::ErrorKind::InvalidData)? == 0
    };
    Ok(matches!(active, "inactive" | "failed") && idle)
}

fn service_stopped() -> io::Result<bool> {
    let output = std::process::Command::new("/usr/bin/timeout")
        .args([
            "5s",
            "/usr/bin/systemctl",
            "show",
            "trusttunnel.service",
            "--all",
            "--property=ActiveState",
            "--property=Job",
        ])
        .env_clear()
        .env("LC_ALL", "C")
        .output()?;
    let text = std::str::from_utf8(&output.stdout).map_err(|_| io::ErrorKind::InvalidData)?;
    if !output.status.success() {
        return Err(io::ErrorKind::Other.into());
    }
    parse_stopped(text)
}

fn verify_selection_file(path: &Path, owner: u32) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.uid() != owner || meta.mode() & 0o7777 != 0o600 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

fn new_id() -> io::Result<String> {
    let id = fs::read_to_string("/proc/sys/kernel/random/uuid")?;
    let id = id.trim();
    if !profile_store::valid_id(id) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(id.to_owned())
}

// Change only the display name; never send existing credentials to the GUI.
fn renamed_config(bytes: &[u8], name: &str) -> io::Result<Vec<u8>> {
    if bytes.len() > config_bytes::MAX_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
    let mut document = text
        .parse::<toml::Table>()
        .map_err(|_| io::ErrorKind::InvalidData)?;
    let endpoint = document
        .get_mut("endpoint")
        .and_then(toml::Value::as_table_mut)
        .ok_or(io::ErrorKind::InvalidData)?;
    endpoint.insert("name".into(), toml::Value::String(name.into()));
    let text = toml::to_string(&document).map_err(|_| io::ErrorKind::InvalidData)?;
    if text.len() > config_bytes::MAX_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(text.into_bytes())
}

const UPDATE_PREFIX: &str = ".update-";

// Call only under the exclusive profile lock: no update is staged then, so any
// `.update-<pid>` entry was left by an interrupted helper. It can hold a full
// copy of credentials, including those of a profile deleted since.
fn remove_stale_updates(directory: &Path) -> io::Result<()> {
    let mut removed = false;
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .and_then(|name| name.strip_prefix(UPDATE_PREFIX))
        else {
            continue;
        };
        if pid.is_empty() || !pid.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        // file_type does not follow symlinks; removing a link never touches its target.
        let kind = entry.file_type()?;
        if kind.is_file() || kind.is_symlink() {
            fs::remove_file(entry.path())?;
            removed = true;
        }
    }
    if removed {
        File::open(directory)?.sync_all()?;
    }
    Ok(())
}

fn update_profile(
    directory: &Path,
    profiles: &Path,
    id: &str,
    owner: u32,
    stopped: impl Fn() -> io::Result<bool>,
    transform: impl FnOnce(&[u8]) -> io::Result<Vec<u8>>,
) -> io::Result<()> {
    let current = id == "current";
    let path = if current {
        if !stopped()? {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        directory.join("client.toml")
    } else if profile_store::valid_id(id) {
        profiles.join(format!("{id}.toml"))
    } else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    verify_selection_file(&path, owner)?;
    let mut bytes = Vec::new();
    File::open(&path)?
        .take((config_bytes::MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    let updated = transform(&bytes)?;
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let staged = parent.join(format!("{UPDATE_PREFIX}{}", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&staged)?;
    let result = (|| {
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
        if file.metadata()?.uid() != owner {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        file.write_all(&updated)?;
        file.sync_all()?;
        // Check after staging and syncing, immediately before publishing.
        if current && !stopped()? {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        fs::rename(&staged, &path)?;
        File::open(parent)?.sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
}

fn run() -> io::Result<u8> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    profile_store::verify_directory(Path::new("/etc"), false)?;
    let directory = Path::new(profile_store::DIRECTORY);
    profile_store::verify_directory(directory, true)?;
    let profiles = directory.join("profiles");
    profile_store::verify_directory(&profiles, true)?;

    let [operation] = args.as_slice() else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let operation = operation.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    let limit = match operation {
        "routing-read" => 0,
        "read" | "select" | "delete" => 65,
        "rename" => 1025,
        "edit" => profile_patch::MAX_PATCH_BYTES + 65,
        "routing-edit" => profile_patch::MAX_PATCH_BYTES + 1,
        "save" => config_bytes::MAX_BYTES + 128,
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    };
    let mut request = Vec::new();
    if limit > 0 {
        io::stdin()
            .lock()
            .take(limit as u64)
            .read_to_end(&mut request)?;
        if request.len() >= limit {
            return Err(io::ErrorKind::InvalidInput.into());
        }
    }
    let mut request = io::Cursor::new(request);

    // Serialize profile mutations; this does not lock external systemd callers.
    let lock = profile_store::open_profile_lock(directory)?;
    profile_store::lock_profile(&lock, false)?;
    let store = routing::Store {
        directory,
        profiles: &profiles,
        owner: 0,
    };
    match operation {
        "read" | "routing-read" if store.has_pending()? => return Ok(9),
        "read" | "routing-read" => {}
        "routing-edit" | "edit" | "rename" | "select" | "delete" | "save" => {
            store.recover(service_stopped)?;
            remove_stale_updates(directory)?;
            remove_stale_updates(&profiles)?;
        }
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    }
    if operation == "routing-read" {
        let (catalog, _) = store.catalog()?;
        let text = catalog
            .serialize()
            .map_err(|_| io::ErrorKind::InvalidData)?;
        io::stdout().lock().write_all(text.as_bytes())?;
        return Ok(0);
    }
    if operation == "routing-edit" {
        let mut input = String::new();
        request.read_to_string(&mut input)?;
        let request = input
            .parse::<toml::Table>()
            .map_err(|_| io::ErrorKind::InvalidInput)?;
        if request.len() == 1
            && request.get("operation").and_then(toml::Value::as_str) == Some("recover")
        {
            return Ok(0);
        }
        return routing::change_ruleset(&store, request, service_stopped);
    }
    if operation == "read" {
        let mut id = String::new();
        request.read_to_string(&mut id)?;
        let path = if id == "current" {
            directory.join("client.toml")
        } else if profile_store::valid_id(&id) {
            profiles.join(format!("{id}.toml"))
        } else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        profile_store::verify_file(&path)?;
        let mut bytes = Vec::new();
        File::open(path)?
            .take((config_bytes::MAX_BYTES + 1) as u64)
            .read_to_end(&mut bytes)?;
        let mut snapshot = profile_patch::snapshot(&bytes)?;
        let (catalog, _) = store.catalog()?;
        snapshot.insert("routing_revision".into(), catalog.revision().into());
        if id == "current" {
            snapshot.insert(
                "routing_selected".into(),
                catalog.selected().unwrap_or("").into(),
            );
        }
        let text = toml::to_string(&snapshot).map_err(|_| io::ErrorKind::InvalidData)?;
        io::stdout().lock().write_all(text.as_bytes())?;
        return Ok(0);
    }
    if operation == "edit" {
        let mut input = String::new();
        request.read_to_string(&mut input)?;
        let (id, patch) = input.split_once('\n').ok_or(io::ErrorKind::InvalidInput)?;
        let mut fields = patch
            .parse::<toml::Table>()
            .map_err(|_| io::ErrorKind::InvalidInput)?;
        if fields.contains_key("routing_assignment") {
            return routing::edit_assignment(&store, id, fields, service_stopped);
        }
        let (catalog, _) = store.catalog()?;
        if let Some(revision) = fields.remove("routing_revision") {
            if revision.as_integer() != Some(catalog.revision()) {
                return Ok(8);
            }
            if id == "current"
                && fields
                    .remove("routing_selected")
                    .as_ref()
                    .and_then(toml::Value::as_str)
                    != Some(catalog.selected().unwrap_or(""))
            {
                return Ok(8);
            }
        }
        let connection_id = if id == "current" {
            catalog.selected()
        } else {
            Some(id)
        };
        if connection_id.is_some_and(|id| catalog.effective(id).is_some())
            && (fields.contains_key("vpn_mode") || fields.contains_key("exclusions"))
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let patch = toml::to_string(&fields).map_err(|_| io::ErrorKind::InvalidInput)?;
        update_profile(directory, &profiles, id, 0, service_stopped, |bytes| {
            profile_patch::apply(bytes, &patch)
        })?;
        return Ok(0);
    }
    if operation == "rename" {
        let mut input = String::new();
        request.read_to_string(&mut input)?;
        let (id, name) = input.split_once('\n').ok_or(io::ErrorKind::InvalidInput)?;
        update_profile(directory, &profiles, id, 0, service_stopped, |bytes| {
            renamed_config(bytes, name)
        })?;
        return Ok(0);
    }
    if matches!(operation, "delete" | "select") {
        let mut id = String::new();
        request.read_to_string(&mut id)?;
        let (catalog, before_catalog) = store.catalog()?;
        return if operation == "select" {
            routing::select(&store, id.trim(), catalog, before_catalog, service_stopped)
        } else {
            let target = if let Some(expected) = id.strip_prefix("current\n") {
                let (revision, selected) = expected
                    .split_once('\n')
                    .ok_or(io::ErrorKind::InvalidInput)?;
                if revision.parse::<i64>().ok() != Some(catalog.revision())
                    || selected != catalog.selected().unwrap_or("")
                {
                    return Ok(8);
                }
                "current"
            } else if profile_store::valid_id(id.trim()) {
                id.trim()
            } else {
                return Err(io::ErrorKind::InvalidInput.into());
            };
            routing::delete(&store, target, catalog, before_catalog, service_stopped)
        };
    }
    if operation != "save" {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let bytes = request.into_inner();
    let mut input = bytes.as_slice();
    let selection = if let Some(frame) = bytes.strip_prefix(b"routing ") {
        let newline = frame
            .iter()
            .position(|&byte| byte == b'\n')
            .ok_or(io::ErrorKind::InvalidInput)?;
        if newline > 64 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let header =
            std::str::from_utf8(&frame[..newline]).map_err(|_| io::ErrorKind::InvalidInput)?;
        let (target, revision) = header.split_once(' ').ok_or(io::ErrorKind::InvalidInput)?;
        let revision = revision
            .parse::<i64>()
            .map_err(|_| io::ErrorKind::InvalidInput)?;
        input = &frame[newline + 1..];
        Some((target, revision))
    } else {
        None
    };
    let payload = config_bytes::normalize_generated(input)
        .map_err(|message| io::Error::new(io::ErrorKind::InvalidData, message))?;
    let (catalog, before_catalog) = store.catalog()?;
    routing::save(
        &store,
        payload,
        catalog,
        before_catalog,
        selection,
        service_stopped,
    )
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) if error.kind() == io::ErrorKind::InvalidData => ExitCode::from(4),
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => ExitCode::from(6),
        Err(error) if error.kind() == io::ErrorKind::ResourceBusy => ExitCode::from(10),
        Err(_) => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, symlink};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    pub(super) struct TestDirectory(pub(super) PathBuf);

    impl TestDirectory {
        pub(super) fn new() -> Self {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("tt-import-test-{}-{serial}", std::process::id()));
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }

        pub(super) fn owner(&self) -> u32 {
            fs::metadata(&self.0).unwrap().uid()
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn stopped_requires_idle_unit_and_known_job() {
        for text in [
            "ActiveState=inactive\nJob=\n",
            "Job=0\nActiveState=inactive\n",
            "ActiveState=failed\nJob=\n",
        ] {
            assert!(parse_stopped(text).unwrap());
        }
        for text in [
            "ActiveState=active\nJob=\n",
            "ActiveState=inactive\nJob=17\n",
            "ActiveState=activating\nJob=0\n",
        ] {
            assert!(!parse_stopped(text).unwrap());
        }
        assert!(parse_stopped("ActiveState=inactive\n").is_err());
        assert!(parse_stopped("ActiveState=inactive\nJob=unknown\n").is_err());
        assert!(parse_stopped("ActiveState=inactive\nJob=\nJob=1\n").is_err());
    }

    #[test]
    fn imports_once_with_private_permissions() {
        let dir = TestDirectory::new();
        publish(&dir.0, config_bytes::EXAMPLE.as_bytes(), dir.owner()).unwrap();
        let file = dir.0.join("client.toml");
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o600);
        let replacement = config_bytes::EXAMPLE.replace("test", "other");
        assert_eq!(
            publish(&dir.0, replacement.as_bytes(), dir.owner())
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(file).unwrap(), config_bytes::EXAMPLE.as_bytes());
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[test]
    fn rejects_invalid_input_before_publishing() {
        let dir = TestDirectory::new();
        assert!(publish(&dir.0, b"not toml", dir.owner()).is_err());
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
    }

    #[test]
    fn selection_preserves_previous_profile() {
        let dir = TestDirectory::new();
        let profiles = dir.0.join("profiles");
        fs::create_dir(&profiles).unwrap();
        let id = "12345678-1234-1234-1234-123456789abc";
        let original = config_bytes::EXAMPLE.as_bytes();
        let replacement = config_bytes::EXAMPLE.replace("test", "other");
        publish(&dir.0, original, dir.owner()).unwrap();
        publish_named(
            &profiles,
            &format!("{id}.toml"),
            replacement.as_bytes(),
            dir.owner(),
        )
        .unwrap();
        let store = routing::Store {
            directory: &dir.0,
            profiles: &profiles,
            owner: dir.owner(),
        };
        let (catalog, previous) = store.catalog().unwrap();
        let result = routing::select(&store, id, catalog, previous, || Ok(true));
        assert_eq!(result.unwrap(), 0);
        assert_eq!(
            fs::read(dir.0.join("client.toml")).unwrap(),
            replacement.as_bytes()
        );
        let entries: Vec<_> = fs::read_dir(&profiles).unwrap().collect();
        assert_eq!(entries.len(), 1);
        let backup = entries[0].as_ref().unwrap().path();
        assert_eq!(fs::read(backup).unwrap(), original);
    }

    #[test]
    fn selection_rejects_running_service_and_invalid_id() {
        let dir = TestDirectory::new();
        let id = "12345678-1234-1234-1234-123456789abc";
        let store = routing::Store {
            directory: &dir.0,
            profiles: &dir.0,
            owner: dir.owner(),
        };
        let (catalog, previous) = store.catalog().unwrap();
        let result = routing::select(&store, id, catalog.clone(), previous.clone(), || Ok(false));
        assert_eq!(result.unwrap(), 6);
        let result = routing::select(&store, "../client", catalog, previous, || Ok(true));
        assert!(result.is_err());
    }

    #[test]
    fn selected_edit_checks_service_after_staging_and_keeps_original_on_refusal() {
        let dir = TestDirectory::new();
        let original = config_bytes::EXAMPLE.as_bytes();
        publish(&dir.0, original, dir.owner()).unwrap();
        let staged = dir.0.join(format!(".update-{}", std::process::id()));
        let result = update_profile(
            &dir.0,
            &dir.0,
            "current",
            dir.owner(),
            || Ok(!staged.exists()),
            |bytes| renamed_config(bytes, "Replacement"),
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::WouldBlock);
        assert_eq!(fs::read(dir.0.join("client.toml")).unwrap(), original);
        assert!(!staged.exists());
    }

    #[test]
    fn removes_only_stale_update_files() {
        let dir = TestDirectory::new();
        let target = dir.0.join("target");
        fs::write(&target, b"keep").unwrap();
        fs::write(dir.0.join(".update-123"), b"password = 'stale'").unwrap();
        symlink(&target, dir.0.join(".update-456")).unwrap();
        fs::write(dir.0.join(".update-abc"), b"unrelated").unwrap();
        fs::create_dir(dir.0.join(".update-789")).unwrap();
        fs::write(dir.0.join("client.toml"), b"keep").unwrap();
        remove_stale_updates(&dir.0).unwrap();
        assert!(!dir.0.join(".update-123").exists());
        assert!(fs::symlink_metadata(dir.0.join(".update-456")).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"keep");
        assert!(dir.0.join(".update-abc").exists());
        assert!(dir.0.join(".update-789").is_dir());
        assert!(dir.0.join("client.toml").exists());
    }

    #[test]
    fn rename_preserves_other_configuration_values() {
        let original = config_bytes::EXAMPLE.replace(
            "[listener.tun]",
            "[listener.tun]\nexcluded_routes = ['10.0.0.0/8']",
        );
        let bytes = renamed_config(original.as_bytes(), "New name").unwrap();
        let mut expected = original.parse::<toml::Table>().unwrap();
        expected["endpoint"]
            .as_table_mut()
            .unwrap()
            .insert("name".into(), toml::Value::String("New name".into()));
        let actual = std::str::from_utf8(&bytes)
            .unwrap()
            .parse::<toml::Table>()
            .unwrap();
        assert_eq!(expected, actual);
        assert!(renamed_config(original.as_bytes(), " ").is_err());
        assert!(renamed_config(original.as_bytes(), "bad\0name").is_err());
    }

    #[test]
    fn never_follows_an_existing_destination_symlink() {
        let dir = TestDirectory::new();
        let target = dir.0.join("target");
        fs::write(&target, b"original").unwrap();
        symlink(&target, dir.0.join("client.toml")).unwrap();
        assert!(publish(&dir.0, config_bytes::EXAMPLE.as_bytes(), dir.owner()).is_err());
        assert_eq!(fs::read(target).unwrap(), b"original");
    }
}
