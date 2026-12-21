//! Follows the core's own connection reports for the running service.
//!
//! Core 1.3.0 has no state API. Its CLI logs `Successfully connected to
//! endpoint` on entering CONNECTED and `Waiting recovery: to next=` after a
//! non-fatal loss. CONNECTING, RECOVERING and WAITING_FOR_NETWORK are silent,
//! and a fatal loss stops the process. A report is the core's claim at that
//! time, not a check of routes or DNS.

use std::ffi::OsStr;
use std::path::Path;

use gtk::gio::{self, prelude::*};
use gtk::glib;

use crate::state::CoreReport;
use crate::systemd::Invocation;

const JOURNALCTL: &str = "/usr/bin/journalctl";
// Filter in journald so debug-level connection logs never reach the GUI.
const GREP: &str =
    "--grep=Successfully connected to endpoint[[:space:]]*$|Waiting recovery: to next=";

pub fn parse_line(line: &str) -> Option<CoreReport> {
    let line = line.trim_end();
    // The recovery line ends with an error text that is not under the core's
    // control, so it takes precedence over the connected suffix.
    if line.contains("Waiting recovery: to next=") {
        Some(CoreReport::Recovering)
    } else if line.ends_with("Successfully connected to endpoint") {
        Some(CoreReport::Connected)
    } else {
        None
    }
}

/// Whether this user can read the system journal (on Fedora, wheel and adm
/// members can). Without access journalctl shows nothing instead of failing.
pub fn journal_readable() -> bool {
    let Ok(machine) = std::fs::read_to_string("/etc/machine-id") else {
        return false;
    };
    let machine = machine.trim();
    if machine.len() != 32 || !machine.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return false;
    }
    ["/var/log/journal", "/run/log/journal"].iter().any(|root| {
        std::fs::File::open(Path::new(root).join(machine).join("system.journal")).is_ok()
    })
}

/// A running journalctl reader. Dropping it stops the process; `on_end` then
/// does not run.
pub struct Follower {
    process: gio::Subprocess,
    task: Option<glib::JoinHandle<()>>,
}

impl Drop for Follower {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.process.force_exit();
    }
}

/// Replay this invocation's earlier reports, then wait for new ones.
pub fn follow(
    invocation: &Invocation,
    on_report: impl Fn(CoreReport) + 'static,
    on_end: impl FnOnce() + 'static,
) -> Result<Follower, glib::Error> {
    let id = format!("_SYSTEMD_INVOCATION_ID={}", invocation.id);
    let pid = format!("_PID={}", invocation.pid);
    let args = [
        JOURNALCTL,
        "--follow",
        "--lines=all",
        "--quiet",
        "--no-pager",
        "--output=cat",
        GREP,
        "_SYSTEMD_UNIT=trusttunnel.service",
        &id,
        &pid,
    ];
    let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
    let process = gio::Subprocess::newv(
        &args,
        gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE,
    )?;
    let stdout = process
        .stdout_pipe()
        .ok_or_else(|| glib::Error::new(gio::IOErrorEnum::Failed, "No journal output"))?;
    let lines = gio::DataInputStream::new(&stdout);
    let task = glib::MainContext::default().spawn_local(async move {
        while let Ok(Some(line)) = lines.read_line_future(glib::Priority::DEFAULT).await {
            if let Some(report) = parse_line(&String::from_utf8_lossy(&line)) {
                on_report(report);
            }
        }
        on_end();
    });
    Ok(Follower {
        process,
        task: Some(task),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_the_core_state_messages() {
        assert_eq!(
            parse_line("12:00:01.000 INFO TRUSTTUNNEL Successfully connected to endpoint\n"),
            Some(CoreReport::Connected)
        );
        assert_eq!(
            parse_line("12:00:09.000 INFO TRUSTTUNNEL Waiting recovery: to next=1000ms error=1 x"),
            Some(CoreReport::Recovering)
        );
        assert_eq!(parse_line("Successfully connected to endpoint soon"), None);
        assert_eq!(parse_line("Connecting to endpoint"), None);
        assert_eq!(parse_line(""), None);
    }

    #[test]
    fn a_recovery_error_text_cannot_claim_a_connection() {
        assert_eq!(
            parse_line(
                "Waiting recovery: to next=1000ms error=1 Successfully connected to endpoint"
            ),
            Some(CoreReport::Recovering)
        );
    }
}
