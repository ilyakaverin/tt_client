//! Fixed-path, root-protected profile storage metadata.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

pub const DIRECTORY: &str = "/etc/trusttunnel";
pub const ROUTING_CATALOG: &str = ".routing.toml";
pub const ROUTING_PENDING: &str = ".routing-pending";
pub const MAX_PROFILES: usize = 128;

pub fn saved_profiles(
    directory: &Path,
) -> io::Result<impl Iterator<Item = io::Result<(String, std::path::PathBuf)>>> {
    Ok(fs::read_dir(directory)?.filter_map(|entry| {
        let path = match entry {
            Ok(entry) => entry.path(),
            Err(error) => return Some(Err(error)),
        };
        let id = path.file_stem()?.to_str()?;
        if path.extension().and_then(|ext| ext.to_str()) != Some("toml") || !valid_id(id) {
            return None;
        }
        let id = id.to_owned();
        Some(Ok((id, path)))
    }))
}

pub fn lock_profile(file: &File, shared: bool) -> io::Result<()> {
    match if shared {
        file.try_lock_shared()
    } else {
        file.try_lock()
    } {
        Ok(()) => Ok(()),
        Err(std::fs::TryLockError::WouldBlock) => Err(io::ErrorKind::ResourceBusy.into()),
        Err(std::fs::TryLockError::Error(error)) => Err(error),
    }
}

pub const MAX_BYTES: u64 = 4 * 1024 * 1024;

pub fn verify_directory(path: &Path, private: bool) -> io::Result<()> {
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

pub fn open_profile_lock(directory: &Path) -> io::Result<File> {
    let path = directory.join(".profiles.lock");
    match verify_file(&path) {
        Ok(()) => OpenOptions::new().read(true).write(true).open(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            match OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
            {
                Ok(file) => Ok(file),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    verify_file(&path)?;
                    OpenOptions::new().read(true).write(true).open(path)
                }
                Err(error) => Err(error),
            }
        }
        Err(error) => Err(error),
    }
}

pub use trusttunnel_gui::routing::valid_id;

pub fn verify_file(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.uid() != 0 || meta.mode() & 0o7777 != 0o600 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Unsafe profile file",
        ));
    }
    Ok(())
}

pub fn profile_name(path: &Path) -> io::Result<String> {
    verify_file(path)?;
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Profile too large",
        ));
    }
    let name = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| text.parse::<toml::Table>().ok())
        .and_then(|table| {
            let endpoint = table.get("endpoint")?.as_table()?;
            ["name", "hostname"].iter().find_map(|key| {
                endpoint
                    .get(*key)
                    .and_then(toml::Value::as_str)
                    .filter(|value| !value.trim().is_empty())
                    .map(str::to_owned)
            })
        })
        .unwrap_or_else(|| "Unnamed profile".into());
    Ok(name.chars().filter(|c| !c.is_control()).take(120).collect())
}
