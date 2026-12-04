//! Fixed-path, root-protected profile storage metadata.
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

pub const DIRECTORY: &str = "/etc/trusttunnel";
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

pub fn valid_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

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
