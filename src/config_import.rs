//! Send generated configuration to the authorized one-shot helper.

use std::ffi::OsStr;

use gtk::gio;
use gtk::glib;

const PENDING_ROUTING: &str = "Open Routing profiles to recover an interrupted change.";

pub const HELPER: &str = "/usr/libexec/trusttunnel-import-config";

pub async fn install(
    bytes: Vec<u8>,
    assignment: &str,
    revision: i64,
) -> Result<&'static str, &'static str> {
    // Wiped on every return path, including a failed launch.
    let bytes = crate::secret::SecretBytes(bytes);
    let args = [
        OsStr::new("/usr/bin/pkexec"),
        OsStr::new("--disable-internal-agent"),
        OsStr::new(HELPER),
        OsStr::new("save"),
    ];
    let process = gio::Subprocess::newv(
        &args,
        gio::SubprocessFlags::STDIN_PIPE
            | gio::SubprocessFlags::STDOUT_SILENCE
            | gio::SubprocessFlags::STDERR_SILENCE,
    )
    .map_err(|_| "Cannot launch the profile installer.")?;
    let header = format!("routing {assignment} {revision}\n");
    // Allocate once so no unwiped intermediate buffer holds credentials.
    let mut request = Vec::with_capacity(header.len() + bytes.0.len());
    request.extend_from_slice(header.as_bytes());
    request.extend_from_slice(bytes.as_ref());
    drop(bytes);
    let input = glib::Bytes::from_owned(crate::secret::SecretBytes(request));
    process
        .communicate_future(Some(&input))
        .await
        .map_err(|_| "Save cancelled or failed. Check before retrying.")?;
    if process.is_successful() {
        return Ok("Profile saved and configured as the first connection. Connect to test it.");
    }
    if process.has_exited() {
        match process.exit_status() {
            11 => return Err("The 128-profile limit has been reached. Delete a profile first."),
            3 => return Ok("Profile saved. Your existing connection is unchanged."),
            4 => return Err("The installer rejected the profile."),
            6 => return Err("Disconnect the VPN before saving the selected profile."),
            10 => return Err("Profile storage is busy. Try again."),
            8 => return Err("Routing profiles changed. Reopen this form and try again."),
            _ => {}
        }
    }
    Err("Import cancelled or failed. No existing configuration was replaced.")
}

pub async fn delete(
    id: &str,
    revision: Option<i64>,
    selected: Option<&str>,
) -> Result<(), &'static str> {
    if id == "current" {
        let revision = revision.ok_or("Refresh the profile list before deleting.")?;
        let request = format!("current\n{revision}\n{}", selected.unwrap_or(""));
        return change("delete", &request).await;
    }
    change("delete", id).await
}

pub async fn select(id: &str) -> Result<(), &'static str> {
    change("select", id).await
}

pub async fn read(id: &str) -> Result<toml::Table, &'static str> {
    let text = read_text("read", id).await?;
    text.parse::<toml::Table>()
        .map_err(|_| "Invalid profile response.")
}

pub async fn routing_catalog() -> Result<trusttunnel_gui::routing::Catalog, &'static str> {
    let text = match read_text("routing-read", "").await {
        Err(PENDING_ROUTING) => {
            edit_routing(&toml::Table::from_iter([(
                "operation".into(),
                "recover".into(),
            )]))
            .await?;
            read_text("routing-read", "").await?
        }
        result => result?,
    };
    trusttunnel_gui::routing::Catalog::parse(&text).map_err(|_| "Invalid routing profile response.")
}

pub async fn edit_routing(request: &toml::Table) -> Result<(), &'static str> {
    let input = toml::to_string(request).map_err(|_| "Cannot encode the routing profile.")?;
    change("routing-edit", &input).await
}

async fn read_text(command: &str, id: &str) -> Result<String, &'static str> {
    let args = [
        OsStr::new("/usr/bin/pkexec"),
        OsStr::new("--disable-internal-agent"),
        OsStr::new(HELPER),
        OsStr::new(command),
    ];
    let process = gio::Subprocess::newv(
        &args,
        gio::SubprocessFlags::STDIN_PIPE
            | gio::SubprocessFlags::STDOUT_PIPE
            | gio::SubprocessFlags::STDERR_SILENCE,
    )
    .map_err(|_| "Cannot open profile reader.")?;
    let input = glib::Bytes::from_owned(id.as_bytes().to_vec());
    let (output, _) = process
        .communicate_future(Some(&input))
        .await
        .map_err(|_| "Cannot read profile.")?;
    if !process.is_successful() {
        if process.has_exited() && process.exit_status() == 9 {
            return Err(PENDING_ROUTING);
        }
        if process.has_exited() && process.exit_status() == 10 {
            return Err("Profile storage is busy. Try again.");
        }
        return Err("Profile read cancelled or failed.");
    }
    let output = output.ok_or("Empty profile response.")?;
    String::from_utf8(output.as_ref().to_vec()).map_err(|_| "Invalid profile response.")
}

pub async fn edit(id: &str, patch: &str) -> Result<(), &'static str> {
    // The patch can carry a new password; build it without reallocation.
    let mut input = String::with_capacity(id.len() + 1 + patch.len());
    input.push_str(id);
    input.push('\n');
    input.push_str(patch);
    let result = change("edit", &input).await;
    crate::secret::wipe_string(&mut input);
    result
}

pub async fn assign_current_routing(
    assignment: &str,
    selected: &str,
    revision: i64,
) -> Result<(), &'static str> {
    let patch = toml::Table::from_iter([
        ("routing_assignment".into(), assignment.into()),
        ("routing_revision".into(), revision.into()),
        ("routing_selected".into(), selected.into()),
    ]);
    let patch = toml::to_string(&patch).map_err(|_| "Cannot encode the routing assignment.")?;
    edit("current", &patch).await
}

async fn change(operation: &str, id: &str) -> Result<(), &'static str> {
    let args = [
        OsStr::new("/usr/bin/pkexec"),
        OsStr::new("--disable-internal-agent"),
        OsStr::new(HELPER),
        OsStr::new(operation),
    ];
    let process = gio::Subprocess::newv(
        &args,
        gio::SubprocessFlags::STDIN_PIPE
            | gio::SubprocessFlags::STDOUT_SILENCE
            | gio::SubprocessFlags::STDERR_SILENCE,
    )
    .map_err(|_| "Cannot launch the profile helper.")?;
    let input = glib::Bytes::from_owned(crate::secret::SecretBytes(id.as_bytes().to_vec()));
    process
        .communicate_future(Some(&input))
        .await
        .map_err(|_| "Profile change failed. Refresh the profile list.")?;
    if process.is_successful() {
        return Ok(());
    }
    if process.has_exited() {
        match process.exit_status() {
            6 => return Err("Disconnect the VPN before changing the selected profile."),
            4 => return Err("The helper rejected the profile data."),
            7 => return Err("Reassign the VPN profiles using this ruleset before deleting it."),
            10 => return Err("Profile storage is busy. Try again."),
            8 => return Err("Routing profiles changed. Reopen this form and try again."),
            _ => {}
        }
    }
    Err("Profile change cancelled or failed. Refresh the profile list.")
}
