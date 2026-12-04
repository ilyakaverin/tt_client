//! Read-only profile names, no secrets or periodic polling.
use std::ffi::OsStr;

use gtk::gio;

pub struct Item {
    pub id: String,
    pub name: String,
    pub routing_name: Option<String>,
    pub routing: Option<Routing>,
}

pub struct Routing {
    pub assignment: String,
    pub selected: String,
    pub revision: i64,
    pub choices: Vec<(String, String)>,
}

impl Routing {
    fn from_row(row: &toml::Value) -> Option<Self> {
        let field = |key| row.get(key)?.as_str().map(str::to_owned);
        let choices = row
            .get("routing_choices")?
            .as_table()?
            .iter()
            .map(|(id, name)| Some((id.clone(), name.as_str()?.to_owned())))
            .collect::<Option<_>>()?;
        Some(Self {
            assignment: field("routing_assignment")?,
            selected: field("routing_selected")?,
            revision: row.get("routing_revision")?.as_integer()?,
            choices,
        })
    }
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
                routing_name: field("routing_name").ok(),
                routing: Routing::from_row(row),
            })
        })
        .collect()
}
