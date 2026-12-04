//! On-demand historical endpoint evidence, not a live connectivity probe.

use std::ffi::OsStr;

use gtk::{gio, glib};

#[derive(Debug, PartialEq, Eq)]
struct Invocation {
    pid: u32,
    id: String,
}

fn parse_invocation(output: &str) -> Option<Invocation> {
    let value = |key: &str| {
        output
            .lines()
            .filter_map(|line| line.split_once('='))
            .find_map(|(name, value)| (name == key).then_some(value))
    };
    if value("ActiveState")? != "active" {
        return None;
    }
    let pid = value("MainPID")?.parse::<u32>().ok()?;
    let id = value("InvocationID")?;
    if pid == 0
        || id.len() != 32
        || !id.bytes().all(|byte| byte.is_ascii_hexdigit())
        || id.bytes().all(|byte| byte == b'0')
    {
        return None;
    }
    Some(Invocation {
        pid,
        id: id.to_owned(),
    })
}

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Connected,
    Recovery,
    Unknown,
}

fn parse_event(output: &str) -> Event {
    let line = output.trim_end();
    // A multi-line or unexpected record is not evidence.
    if line.contains('\n') {
        Event::Unknown
    } else if line.ends_with("Successfully connected to endpoint") {
        Event::Connected
    } else if line.contains("Waiting recovery: to next=") {
        Event::Recovery
    } else {
        Event::Unknown
    }
}

async fn query(args: &[&str]) -> Result<String, glib::Error> {
    let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
    let process = gio::Subprocess::newv(
        &args,
        gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_SILENCE,
    )?;
    let (stdout, _) = process.communicate_utf8_future(None).await?;
    if !process.is_successful() {
        return Err(glib::Error::new(gio::IOErrorEnum::Failed, "Query failed"));
    }
    Ok(stdout.as_deref().unwrap_or_default().to_owned())
}

async fn invocation() -> Result<Option<Invocation>, glib::Error> {
    let output = query(&[
        "/usr/bin/timeout",
        "5s",
        "/usr/bin/systemctl",
        "show",
        "trusttunnel.service",
        "--property=ActiveState",
        "--property=MainPID",
        "--property=InvocationID",
    ])
    .await?;
    Ok(parse_invocation(&output))
}

pub async fn check() -> &'static str {
    let before = match invocation().await {
        Ok(Some(invocation)) => invocation,
        Ok(None) => return "No active VPN service invocation. Tunnel readiness is unverified.",
        Err(_) => return "Cannot read the VPN service state.",
    };
    let id_match = format!("_SYSTEMD_INVOCATION_ID={}", before.id);
    let pid_match = format!("_PID={}", before.pid);
    let output = query(&[
        "/usr/bin/timeout",
        "5s",
        "/usr/bin/journalctl",
        "--boot",
        "--unit=trusttunnel.service",
        "--no-pager",
        "--quiet",
        "--output=cat",
        "--lines=1",
        "--grep=Successfully connected to endpoint[[:space:]]*$|Waiting recovery: to next=",
        &id_match,
        &pid_match,
    ])
    .await;
    if !matches!(invocation().await, Ok(Some(after)) if after == before) {
        return "VPN service changed during the check. Try again.";
    }
    match output {
        Ok(output) => match parse_event(&output) {
            Event::Connected => {
                "The core reported a successful endpoint connection during this run. Current tunnel readiness is unverified."
            }
            Event::Recovery => {
                "The last observed core event was waiting for recovery. Current tunnel readiness is unverified."
            }
            Event::Unknown => {
                "No recognized endpoint event is visible. Current tunnel readiness is unverified."
            }
        },
        Err(_) => "No readable endpoint evidence. Journal access may be restricted.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_active_invocations() {
        let valid = concat!(
            "ActiveState=active\n",
            "MainPID=123\n",
            "InvocationID=abcdef0123456789abcdef0123456789\n",
        );
        assert_eq!(parse_invocation(valid).unwrap().pid, 123);
        assert!(parse_invocation(&valid.replace("active", "inactive")).is_none());
        assert!(parse_invocation(&valid.replace("123", "0")).is_none());
        assert!(parse_invocation("ActiveState=active\nMainPID=1\nInvocationID=wrong").is_none());
    }

    #[test]
    fn recognizes_historical_events_only() {
        assert_eq!(
            parse_event("info: Successfully connected to endpoint\n"),
            Event::Connected
        );
        assert_eq!(
            parse_event("info: Waiting recovery: to next=1000ms error=1 test"),
            Event::Recovery
        );
        assert_eq!(parse_event(""), Event::Unknown);
        assert_eq!(
            parse_event("unrelated\nSuccessfully connected to endpoint"),
            Event::Unknown
        );
    }
}
