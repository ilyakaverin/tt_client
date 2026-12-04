//! One-shot, administrator-authorized profile creation.
//! No user-selected privileged paths, subprocesses, or network operations.

#[path = "../config_bytes.rs"]
mod config_bytes;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::ExitCode;

const DIRECTORY: &str = "/etc/trusttunnel";

fn verify_directory(path: &Path, private: bool) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir()
        || meta.uid() != 0
        || meta.mode() & 0o022 != 0
        || (private && meta.mode() & 0o7777 != 0o700)
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Unsafe configuration directory",
        ));
    }
    Ok(())
}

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

fn run() -> io::Result<u8> {
    if std::env::args_os().len() != 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Arguments are not supported",
        ));
    }
    verify_directory(Path::new("/etc"), false)?;
    let directory = Path::new(DIRECTORY);
    verify_directory(directory, true)?;
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take((config_bytes::MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    let profiles = directory.join("profiles");
    verify_directory(&profiles, true)?;
    let id = fs::read_to_string("/proc/sys/kernel/random/uuid")?;
    let id = id.trim();
    if id.len() != 36 || !id.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b'-') {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid profile ID"));
    }
    publish_named(&profiles, &format!("{id}.toml"), &bytes, 0)?;
    // A first profile also provisions the existing service's configuration.
    // Never replace it, and keep the profile and active config separate files.
    match publish(directory, &bytes, 0) {
        Ok(()) => Ok(0),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(3),
        Err(_) => Ok(5),
    }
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
