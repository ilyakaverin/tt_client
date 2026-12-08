//! Read-only profile names, no secrets or periodic polling.
use std::ffi::OsStr;

use gtk::gio;

pub struct Item {
    pub id: String,
    pub name: String,
    pub selected_connection: Option<String>,
    pub routing_revision: Option<i64>,
}

async fn query(arguments: &[&str]) -> Result<String, &'static str> {
    let mut args = vec![
        OsStr::new("/usr/bin/pkexec"),
        OsStr::new("--disable-internal-agent"),
        OsStr::new("/usr/libexec/trusttunnel-list-profiles"),
    ];
    args.extend(arguments.iter().copied().map(OsStr::new));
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
        if process.has_exited() && process.exit_status() == 10 {
            return Err("Profile storage is busy. Try again.");
        }
        return Err("Profile list unavailable.");
    }
    Ok(output.map(|value| value.to_string()).unwrap_or_default())
}

pub async fn check(operation: &str, id: &str) -> Result<(), &'static str> {
    query(&[operation, id]).await.map(|_| ())
}

pub async fn list() -> Result<Vec<Item>, &'static str> {
    list_with_status().await.map(|(items, _)| items)
}

pub async fn list_with_status() -> Result<(Vec<Item>, bool), &'static str> {
    let table = query(&[])
        .await?
        .parse::<toml::Table>()
        .map_err(|_| "Invalid profile list.")?;
    let rows = table
        .get("profiles")
        .and_then(toml::Value::as_array)
        .ok_or("Invalid profile list.")?;
    let items = rows
        .iter()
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
                routing_revision: row
                    .get("routing_revision")
                    .and_then(toml::Value::as_integer),
            })
        })
        .collect::<Result<Vec<_>, &'static str>>()?;
    let truncated = table
        .get("truncated")
        .and_then(toml::Value::as_bool)
        .unwrap_or(false);
    Ok((items, truncated))
}
