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
            5 => return Ok("Profile saved, but initial connection setup failed. Existing configuration was not replaced."),
            4 => return Err("The installer rejected the profile."),
            _ => {}
        }
    }
    Err("Import cancelled or failed. No existing configuration was replaced.")
}
