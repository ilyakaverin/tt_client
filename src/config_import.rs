//! Send generated configuration to the authorized one-shot helper.

use std::ffi::OsStr;

use gtk::gio;
use gtk::glib;

pub const HELPER: &str = "/usr/libexec/trusttunnel-import-config";

pub async fn install(bytes: Vec<u8>) -> Result<&'static str, &'static str> {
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
    let input = glib::Bytes::from_owned(bytes);
    process
        .communicate_future(Some(&input))
        .await
        .map_err(|_| "Save cancelled or failed. Check before retrying.")?;
    if process.is_successful() {
        return Ok("Profile saved and configured as the first connection. Connect to test it.");
    }
    if process.has_exited() {
        match process.exit_status() {
            3 => return Ok("Profile saved. Your existing connection is unchanged."),
            4 => return Err("The installer rejected the profile."),
            _ => {}
        }
    }
    Err("Import cancelled or failed. No existing configuration was replaced.")
}

pub async fn delete(id: &str) -> Result<(), &'static str> {
    change("delete", id).await
}

pub async fn select(id: &str) -> Result<(), &'static str> {
    change("select", id).await
}

pub async fn rename(id: &str, name: &str) -> Result<(), &'static str> {
    let input = format!("{id}\n{name}");
    change("rename", &input).await
}

pub async fn edit(id: &str, patch: &str) -> Result<(), &'static str> {
    let input = format!("{id}\n{patch}");
    change("edit", &input).await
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
    let input = glib::Bytes::from_owned(id.as_bytes().to_vec());
    process
        .communicate_future(Some(&input))
        .await
        .map_err(|_| "Profile change failed. Refresh the profile list.")?;
    if process.is_successful() {
        return Ok(());
    }
    if process.has_exited() && process.exit_status() == 6 {
        return Err("Disconnect the VPN before changing the selected profile.");
    }
    Err("Profile change cancelled or failed. Refresh the profile list.")
}
