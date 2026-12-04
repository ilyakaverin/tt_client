# Profile selection (0.1.6, experimental)

The VPN profiles dialog adds Select for saved profiles. Selection asks
for confirmation and administrator authentication through the existing
change helper. It requires an inactive or failed unit without queued
jobs, never stops or starts the service, validates the selected TOML,
and preserves the previous selected configuration as a new UUID profile.
The current configuration is replaced atomically by rename after the
backup is synced. Both configurations retain their original bytes, not
a reconstructed endpoint-only representation. Existing profile paths
must be private regular files; symlinks and arbitrary IDs are rejected.
A clean first selection with no current configuration is supported.

The root-owned mutation lock serializes helper operations only.
The service state is checked twice but independent systemd starts can
race with the final publication; do not switch concurrently with external
administration. Do not claim full transactional semantics across multiple
files. Failed or interrupted selection may leave duplicate saved profiles,
including a backup from an aborted selection, rather than lose data.
If files are on different filesystems hard-link operations can fail safely.
A post-publication error may mean the selected file already changed:
the GUI refreshes inventory after every attempted mutation.
A previously selected config may have external resources or settings
that are not fully validated by the current parser. Switching can change
routing, DNS and kill switch behavior when later connecting; the
confirmation warns about this. No automatic migration or deletion
of existing manual configuration is performed on package installation.

Tests cover preservation, refusal while running and invalid IDs in
temporary directories. Live Fedora selection, correct systemctl Job
output, SELinux, Polkit, independent start races and rollback/error paths
are still pending. The older TOML chooser was removed in 0.1.4;
validate manual profile and tt:// input instead of testing that old picker.
No new Rust dependencies or background polling. Live tunnel readiness
remains unverified (ADR 0005).
