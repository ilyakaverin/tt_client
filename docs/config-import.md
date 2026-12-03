# First configuration import (development)

The installed GUI's existing gear button opens a native file chooser.
The GUI reads a local regular file with its normal user privileges.
Maximum size is 4 MiB; nonempty UTF-8 without NUL is required. This checks
transport bounds only, not TOML syntax, compatibility, external paths or
server credentials. Only import a trusted, self-contained configuration.
The selected file remains untouched.

The GUI invokes a root-owned, one-shot helper at the fixed absolute path
/usr/libexec/trusttunnel-import-config using pkexec --disable-internal-agent.
The separate Polkit action requires administrator authentication for an
active session (not a retained authorization); no privileged GUI or shell.
The config bytes travel on stdin, not in arguments, logs or a shared temp
file. The helper accepts no arguments and has no network or subprocess
operations. It checks the protected root-owned directory, writes a private
0600 temporary file in it, syncs the file and publishes with an atomic
no-clobber hard link. Existing client.toml, including a symlink, is never
replaced. Only privileged administrators should be able to change the
directory or its ancestors. The helper exits after the operation. No VPN
start, stop, or restart is performed by import.

This is an initial-import-only implementation. Replacement, backup,
profile switching, schema validation, deep links and missing-config UI
state are intentionally deferred. A failure after publication can mean the
file was installed but durability/cleanup could not be confirmed.
Do not delete a working configuration to test first import on the host.

Tests exercise basic transport bounds, private permissions, no-clobber
and destination symlinks in temporary directories. Fedora CI must compile
both binaries, run the tests and package the helper and policy. Real
pkexec/Polkit, authentication cancellation, SELinux labels, first import
and runtime compatibility require a disposable desktop VM test. The
existing manual or packaged VPN must not be interrupted by the upgrade.

No new Rust dependency; GTK 4.10 feature enables FileDialog/AlertDialog.
GUI package version 0.1.1; core package unchanged. The raw GUI archive
does not ship the privileged helper; the RPM is required for import.
