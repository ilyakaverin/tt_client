//! One-shot, administrator-authorized profile creation.
//! No user-selected privileged paths or network operations.

#[path = "../config_bytes.rs"]
mod config_bytes;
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
    let text = std::str::from_utf8(&output.stdout)
        .map_err(|_| io::ErrorKind::InvalidData)?;
    Ok(output.status.success()
        && text.lines().any(|line| {
            matches!(line, "ActiveState=inactive" | "ActiveState=failed")
        })
        && text.lines().any(|line| line == "Job=0"))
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
    if args.len() == 1 && args[0] == "delete" {
        let mut id = String::new();
        io::stdin().lock().take(64).read_to_string(&mut id)?;
        return delete(directory, &profiles, id.trim());
    }
    if !args.is_empty() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take((config_bytes::MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    match publish(directory, &bytes, 0) {
        Ok(()) => return Ok(0),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let id = fs::read_to_string("/proc/sys/kernel/random/uuid")?;
    let id = id.trim();
    if !profile_store::valid_id(id) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    publish_named(&profiles, &format!("{id}.toml"), &bytes, 0)?;
    Ok(3)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) if error.kind() == io::ErrorKind::InvalidData => ExitCode::from(4),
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
    fn never_follows_an_existing_destination_symlink() {
        let dir = TestDirectory::new();
        let target = dir.0.join("target");
        fs::write(&target, b"original").unwrap();
        symlink(&target, dir.0.join("client.toml")).unwrap();
        assert!(publish(&dir.0, config_bytes::EXAMPLE.as_bytes(), dir.owner()).is_err());
        assert_eq!(fs::read(target).unwrap(), b"original");
    }
}
