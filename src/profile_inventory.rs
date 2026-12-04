//! Read-only profile names, no secrets or periodic polling.
use std::ffi::OsStr;

use gtk::gio;

pub struct Item {
    pub id: String,
    pub name: String,
    pub selected_connection: Option<String>,
}

pub async fn list() -> Result<Vec<Item>, &'static str> {
    let args = [
        OsStr::new("/usr/bin/pkexec"),
        OsStr::new("--disable-internal-agent"),
        OsStr::new("/usr/libexec/trusttunnel-list-profiles"),
    ];
    let process = gio::Subprocess::newv(
        &args,
        gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE,
    )
    .map_err(|_| "Cannot open profile list.")?;
    let (output, _) = process
        .communicate_utf8_future(None)
        .await
        .map_err(|_| "Cannot read profile list.")?;
    if !process.is_successful() {
        if process.has_exited() && process.exit_status() == 9 {
            return Err("Open Routing profiles to recover an interrupted change.");
        }
        return Err("Profile list unavailable.");
    }
    let table = output
        .as_deref()
        .unwrap_or_default()
        .parse::<toml::Table>()
        .map_err(|_| "Invalid profile list.")?;
    let rows = table
        .get("profiles")
        .and_then(toml::Value::as_array)
        .ok_or("Invalid profile list.")?;
    rows.iter()
        .map(|row| {
            let field = |name: &str| {
                row.get(name)
                    .and_then(toml::Value::as_str)
                    .map(str::to_owned)
                    .ok_or("Invalid profile metadata.")
            };
            Ok(Item {
                id: field("id")?,
                name: field("name")?,
                selected_connection: field("routing_selected").ok(),
            })
        })
        .collect()
}
