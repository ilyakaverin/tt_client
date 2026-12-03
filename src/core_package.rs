//! Installed RPM metadata, not the version of a running process.

use std::ffi::OsStr;

use gtk::{gio, glib};

const PACKAGE: &str = "trusttunnel-core";

fn parse_version(output: &str) -> Result<String, glib::Error> {
    let version = output.trim();
    if version.is_empty()
        || !version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-+_~^:".contains(&byte))
    {
        return Err(glib::Error::new(
            gio::IOErrorEnum::InvalidData,
            "Unexpected RPM version output",
        ));
    }
    Ok(version.to_owned())
}

pub async fn installed_version() -> Result<String, glib::Error> {
    let args = [
        OsStr::new("/usr/bin/rpm"),
        OsStr::new("-q"),
        OsStr::new("--queryformat"),
        OsStr::new("%{VERSION}-%{RELEASE}.%{ARCH}\\n"),
        OsStr::new(PACKAGE),
    ];
    let process = gio::Subprocess::newv(
        &args,
        gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_PIPE,
    )?;
    let (stdout, _) = process.communicate_utf8_future(None).await?;
    if !process.is_successful() {
        return Err(glib::Error::new(
            gio::IOErrorEnum::Failed,
            "Core RPM query failed",
        ));
    }
    parse_version(stdout.as_deref().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_one_installed_version() {
        assert_eq!(
            parse_version("1.3.0-1.fc44.x86_64\n").unwrap(),
            "1.3.0-1.fc44.x86_64"
        );
    }

    #[test]
    fn rejects_missing_or_multiple_versions() {
        assert!(parse_version("").is_err());
        assert!(parse_version("1.3.0\n1.3.1\n").is_err());
        assert!(parse_version("package is not installed").is_err());
    }
}
