//! One-shot read-only profile inventory. Never return authentication data.
#[path = "../profile_store.rs"]
mod profile_store;

use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::process::ExitCode;

use toml::{Table, Value};
use trusttunnel_gui::routing::{Catalog, MAX_DOCUMENT_BYTES};

fn row(id: &str, name: String) -> Table {
    let mut row = Table::new();
    row.insert("id".into(), Value::String(id.into()));
    row.insert("name".into(), Value::String(name));
    row
}

fn routing_catalog(directory: &Path) -> io::Result<Catalog> {
    let path = directory.join(profile_store::ROUTING_CATALOG);
    match profile_store::verify_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Catalog::default()),
        Err(error) => return Err(error),
    }
    let mut text = String::new();
    fs::File::open(path)?
        .take(MAX_DOCUMENT_BYTES as u64 + 1)
        .read_to_string(&mut text)?;
    Catalog::parse(&text).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn run() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let directory = Path::new(profile_store::DIRECTORY);
    profile_store::verify_directory(Path::new("/etc"), false)?;
    profile_store::verify_directory(directory, true)?;
    let profiles = directory.join("profiles");
    profile_store::verify_directory(&profiles, true)?;
    let lock = profile_store::open_profile_lock(directory)?;
    profile_store::lock_profile(&lock, true)?;
    match fs::symlink_metadata(directory.join(profile_store::ROUTING_PENDING)) {
        Ok(_) => return Err(io::ErrorKind::WouldBlock.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    match args.as_slice() {
        [] => {}
        [operation, id] if profile_store::valid_id(id) => {
            return match operation.as_str() {
                "exists" => profile_store::verify_file(&profiles.join(format!("{id}.toml"))),
                "selected" if routing_catalog(directory)?.selected() == Some(id.as_str()) =>
                    profile_store::verify_file(&directory.join("client.toml")),
                _ => Err(io::ErrorKind::InvalidInput.into()),
            };
        }
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    }
    let mut rows = Vec::new();
    match profile_store::profile_name(&directory.join("client.toml")) {
        Ok(name) => {
            let mut current = row("current", name);
            let catalog = routing_catalog(directory)?;
            current.insert(
                "routing_revision".into(),
                catalog.revision().into(),
            );
            if let Some(selected) = catalog.selected() {
                current.insert("routing_selected".into(), selected.into());
            }
            rows.push(Value::Table(current));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let available = profile_store::MAX_PROFILES - rows.len();
    let mut saved = std::collections::BTreeMap::new();
    let mut truncated = false;
    for entry in profile_store::saved_profiles(&profiles)? {
        let (id, path) = entry?;
        saved.insert(id, path);
        if saved.len() > available {
            saved.pop_last();
            truncated = true;
        }
    }
    for (id, path) in saved {
        rows.push(Value::Table(row(&id, profile_store::profile_name(&path)?)));
    }
    let mut output = Table::new();
    output.insert("profiles".into(), Value::Array(rows));
    output.insert("truncated".into(), truncated.into());
    drop(lock);
    let text = toml::to_string(&output).map_err(|_| io::ErrorKind::InvalidData)?;
    print!("{text}");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => ExitCode::from(9),
        Err(error) if error.kind() == io::ErrorKind::ResourceBusy => ExitCode::from(10),
        Err(_) => ExitCode::FAILURE,
    }
}
