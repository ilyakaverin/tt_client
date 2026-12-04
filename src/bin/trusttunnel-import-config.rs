//! One-shot, administrator-authorized profile creation.
//! No user-selected privileged paths or network operations.

#[path = "../config_bytes.rs"]
mod config_bytes;
#[path = "../profile_patch.rs"]
mod profile_patch;
#[path = "../profile_store.rs"]
#[allow(dead_code)]
mod profile_store;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::ExitCode;

fn publish(directory: &Path, bytes: &[u8], owner: u32) -> io::Result<()> {
    publish_named(directory, "client.toml", bytes, owner)
}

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

fn delete(directory: &Path, profiles: &Path, id: &str) -> io::Result<u8> {
    let path = if id == "current" {
        if !service_stopped()? {
            return Ok(6);
        }
        directory.join("client.toml")
    } else if profile_store::valid_id(id) {
        profiles.join(format!("{id}.toml"))
    } else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    profile_store::verify_file(&path)?;
    fs::remove_file(&path)?;
    File::open(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?.sync_all()?;
    Ok(0)
}

// Preserve the previous configuration before publishing the new one.
// All inputs are fixed-path, root-protected files. The caller holds the
// profile mutation lock; external systemd callers remain independent.
fn select_profile(
    directory: &Path,
    profiles: &Path,
    id: &str,
    stopped: impl Fn() -> io::Result<bool>,
    owner: u32,
) -> io::Result<u8> {
    if !profile_store::valid_id(id) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if !stopped()? {
        return Ok(6);
    }
    let source = profiles.join(format!("{id}.toml"));
    verify_selection_file(&source, owner)?;
    let mut bytes = Vec::new();
    File::open(&source)?
        .take((config_bytes::MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    config_bytes::validate(&bytes)
        .map_err(|message| io::Error::new(io::ErrorKind::InvalidData, message))?;

    let current = directory.join("client.toml");
    match verify_selection_file(&current, owner) {
        Ok(()) => {
            let backup = profiles.join(format!("{}.toml", new_id()?));
            fs::hard_link(&current, &backup)?;
            // Make the previous profile durable before replacing it.
            File::open(profiles)?.sync_all()?;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    // Check again immediately before publishing. An external administrator
    // can still start the unit independently; never claim a global lock.
    if !stopped()? {
        return Ok(6);
    }
    let staged = directory.join(format!(".select-{}", std::process::id()));
    fs::hard_link(&source, &staged)?;
    if let Err(error) = fs::rename(&staged, &current) {
        let _ = fs::remove_file(&staged);
        return Err(error);
    }
    File::open(directory)?.sync_all()?;
    // If cleanup fails or the process is interrupted, duplicates may
    // remain, but neither configuration is deliberately discarded.
    fs::remove_file(&source)?;
    File::open(profiles)?.sync_all()?;
    Ok(0)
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

fn rename_profile(
    directory: &Path,
    profiles: &Path,
    id: &str,
    name: &str,
    owner: u32,
) -> io::Result<()> {
    update_profile(directory, profiles, id, owner, |bytes| {
        renamed_config(bytes, name)
    })
}

fn update_profile(
    directory: &Path,
    profiles: &Path,
    id: &str,
    owner: u32,
    transform: impl FnOnce(&[u8]) -> io::Result<Vec<u8>>,
) -> io::Result<()> {
    let path = if id == "current" {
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
    let staged = parent.join(format!(".update-{}", std::process::id()));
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

    // Serialize profile mutations; this does not lock external systemd callers.
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(directory.join(".profiles.lock"))?;
    lock.lock()?;
    if args.len() == 1 && args[0] == "read" {
        let mut id = String::new();
        io::stdin().lock().take(65).read_to_string(&mut id)?;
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
        let snapshot = profile_patch::snapshot(&bytes)?;
        let text = toml::to_string(&snapshot).map_err(|_| io::ErrorKind::InvalidData)?;
        io::stdout().lock().write_all(text.as_bytes())?;
        return Ok(0);
    }
    if args.len() == 1 && args[0] == "edit" {
        let mut input = String::new();
        io::stdin()
            .lock()
            .take((profile_patch::MAX_PATCH_BYTES + 65) as u64)
            .read_to_string(&mut input)?;
        let (id, patch) = input.split_once('\n').ok_or(io::ErrorKind::InvalidInput)?;
        if id == "current" && !service_stopped()? {
            return Ok(6);
        }
        update_profile(directory, &profiles, id, 0, |bytes| {
            let updated = profile_patch::apply(bytes, patch)?;
            if id == "current" && !service_stopped()? {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            Ok(updated)
        })?;
        return Ok(0);
    }
    if args.len() == 1 && args[0] == "rename" {
        let mut input = String::new();
        io::stdin().lock().take(1025).read_to_string(&mut input)?;
        if input.len() > 1024 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let (id, name) = input.split_once('\n').ok_or(io::ErrorKind::InvalidInput)?;
        rename_profile(directory, &profiles, id, name, 0)?;
        return Ok(0);
    }
    if args.len() == 1 && (args[0] == "delete" || args[0] == "select") {
        let mut id = String::new();
        io::stdin().lock().take(64).read_to_string(&mut id)?;
        if args[0] == "select" {
            return select_profile(directory, &profiles, id.trim(), service_stopped, 0);
        }
        return delete(directory, &profiles, id.trim());
    }
    if args.len() != 1 || args[0] != "save" {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take((config_bytes::MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    let bytes = config_bytes::normalize_generated(&bytes)
        .map_err(|message| io::Error::new(io::ErrorKind::InvalidData, message))?;
    match publish(directory, &bytes, 0) {
        Ok(()) => return Ok(0),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let id = new_id()?;
    publish_named(&profiles, &format!("{id}.toml"), &bytes, 0)?;
    Ok(3)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) if error.kind() == io::ErrorKind::InvalidData => ExitCode::from(4),
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => ExitCode::from(6),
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

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let serial = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("tt-import-test-{}-{serial}", std::process::id()));
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }

        fn owner(&self) -> u32 {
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
        let result = select_profile(&dir.0, &profiles, id, || Ok(true), dir.owner());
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
        let result = select_profile(&dir.0, &dir.0, id, || Ok(false), dir.owner());
        assert_eq!(result.unwrap(), 6);
        let result = select_profile(&dir.0, &dir.0, "../client", || Ok(true), dir.owner());
        assert!(result.is_err());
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
