//! Select and read a local file without privileges; authorize only installation.

use std::ffi::OsStr;

use gtk::prelude::*;
use gtk::{ApplicationWindow, gio, glib};

use crate::config_bytes;

pub const HELPER: &str = "/usr/libexec/trusttunnel-import-config";

async fn read_file(file: &gio::File) -> Result<Vec<u8>, &'static str> {
    if file.path().is_none() {
        return Err("Select a local configuration file.");
    }
    let info = file
        .query_info_future(
            "standard::type",
            gio::FileQueryInfoFlags::NOFOLLOW_SYMLINKS,
            glib::Priority::DEFAULT,
        )
        .await
        .map_err(|_| "Cannot inspect the selected file.")?;
    if info.file_type() != gio::FileType::Regular {
        return Err("Select a regular file, not a symbolic link or directory.");
    }
    let stream = file
        .read_future(glib::Priority::DEFAULT)
        .await
        .map_err(|_| "Cannot open the selected file.")?;
    let mut bytes = Vec::new();
    loop {
        let chunk = stream
            .read_bytes_future(64 * 1024, glib::Priority::DEFAULT)
            .await
            .map_err(|_| "Cannot read the selected file.")?;
        if chunk.is_empty() {
            break;
        }
        if bytes.len() + chunk.len() > config_bytes::MAX_BYTES {
            return Err("Configuration exceeds the 4 MiB limit.");
        }
        bytes.extend_from_slice(chunk.as_ref());
    }
    if !config_bytes::valid(&bytes) {
        return Err("Select a non-empty UTF-8 configuration file.");
    }
    Ok(bytes)
}

async fn install(bytes: Vec<u8>) -> Result<(), &'static str> {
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
    .map_err(|_| "Cannot launch the configuration installer.")?;
    let input = glib::Bytes::from_owned(bytes);
    process
        .communicate_future(Some(&input))
        .await
        .map_err(|_| "Import cancelled or failed. Check before retrying.")?;
    if process.is_successful() {
        return Ok(());
    }
    if process.has_exited() && process.exit_status() == 3 {
        return Err("A configuration already exists. Nothing was replaced.");
    }
    Err("Import cancelled or failed. No existing configuration was replaced.")
}

pub async fn choose_and_import(window: &ApplicationWindow) {
    let dialog = gtk::FileDialog::builder()
        .title("Import first VPN configuration")
        .accept_label("Import")
        .modal(true)
        .build();
    let Ok(file) = dialog.open_future(Some(window)).await else {
        return;
    };
    let result = match read_file(&file).await {
        Ok(bytes) => install(bytes).await,
        Err(message) => Err(message),
    };
    let message = match result {
        Ok(()) => "Configuration saved. Connect to test it.",
        Err(message) => message,
    };
    gtk::AlertDialog::builder()
        .message(message)
        .modal(true)
        .build()
        .show(Some(window));
}
