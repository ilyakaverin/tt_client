//! One-shot read-only profile inventory. Never return authentication data.
#[path = "../profile_store.rs"]
mod profile_store;

use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::process::ExitCode;

use toml::{Table, Value};
use trusttunnel_gui::routing::{Assignment, Catalog, MAX_DOCUMENT_BYTES};

fn row(id: &str, name: String) -> Table {
    let mut row = Table::new();
    row.insert("id".into(), Value::String(id.into()));
    row.insert("name".into(), Value::String(name));
    row
}

fn selected_routing_name(directory: &Path) -> io::Result<String> {
    let path = directory.join(profile_store::ROUTING_CATALOG);
    match profile_store::verify_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok("Custom".into()),
        Err(error) => return Err(error),
    }
    let mut text = String::new();
    fs::File::open(path)?
        .take(MAX_DOCUMENT_BYTES as u64 + 1)
        .read_to_string(&mut text)?;
    let catalog = Catalog::parse(&text).map_err(|_| io::ErrorKind::InvalidData)?;
    match catalog.selected().map(|id| catalog.assignment(id)) {
        None | Some(Assignment::Custom) => Ok("Custom".into()),
        Some(Assignment::Default) => Ok("Default".into()),
        Some(Assignment::Named(id)) => catalog
            .rulesets()
            .get(id)
            .map(|ruleset| ruleset.name.clone())
            .ok_or_else(|| io::ErrorKind::InvalidData.into()),
    }
}

fn run() -> io::Result<()> {
    if std::env::args_os().len() != 1 {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let directory = Path::new(profile_store::DIRECTORY);
    profile_store::verify_directory(Path::new("/etc"), false)?;
    profile_store::verify_directory(directory, true)?;
    let profiles = directory.join("profiles");
    profile_store::verify_directory(&profiles, true)?;
    let lock = profile_store::open_profile_lock(directory)?;
    lock.lock_shared()?;
    match fs::symlink_metadata(directory.join(profile_store::ROUTING_PENDING)) {
        Ok(_) => return Err(io::ErrorKind::WouldBlock.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut rows = Vec::new();
    match profile_store::profile_name(&directory.join("client.toml")) {
        Ok(name) => {
            let mut current = row("current", name);
            if let Ok(name) = selected_routing_name(directory) {
                current.insert("routing_name".into(), name.into());
            }
            rows.push(Value::Table(current));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    for entry in fs::read_dir(profiles)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("toml") {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|value| value.to_str()) else {
            continue;
        };
        if !profile_store::valid_id(id) {
            continue;
        }
        if rows.len() >= 128 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        rows.push(Value::Table(row(id, profile_store::profile_name(&path)?)));
    }
    let mut output = Table::new();
    output.insert("profiles".into(), Value::Array(rows));
    let text = toml::to_string(&output).map_err(|_| io::ErrorKind::InvalidData)?;
    print!("{text}");
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => ExitCode::from(9),
        Err(_) => ExitCode::FAILURE,
    }
}
