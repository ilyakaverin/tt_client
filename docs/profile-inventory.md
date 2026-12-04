# Profile inventory and deletion (0.1.5)

Treat the existing /etc/trusttunnel/client.toml as the selected profile,
without reserializing or migrating it. Its name (or hostname fallback)
appears in the main window and profile list. It is not shipped by the RPM.
No profile is created on upgrade. Existing routes, credentials and DNS
are left unchanged. A first saved profile uses client.toml directly;
later saved profiles use root-generated UUID filenames. No duplicate
first profile is created by this version.

A separate read-only helper returns only IDs and display names, never
the password, username, raw config, certificate or deep-link. It accepts
no arguments; the narrow Polkit grant applies only to active local wheel
members. Names are bounded; unsafe file types, ownership and permissions
are rejected. The existing change helper requires administrator
authentication for save and delete. The GUI confirms deletion explicitly.
The selected profile may be deleted only if systemd reports inactive or
failed with no queued job; it never stops the VPN automatically.
External systemd callers are not serialized by the file lock; there is
a remaining check-to-delete race with an independent concurrent start.
No guarantee of secure erasure from storage is implied. Selecting saved
profiles, editing, backup and migration of any duplicate files created
by experimental 0.1.4 remain separate work.

The main Connect control is disabled when the inventory confirms no
selected profile. Unknown inventory preserves legacy service controls.
The profile list is refreshed on opening and after GUI mutations, not
periodically. Manual changes outside the GUI are not monitored yet.
No new Rust crate is required. CI and live Fedora authorization,
systemctl Job output, first save, deletion and list refresh are pending.
The 0.1.4 user-facing TOML picker is removed; old TOML import tests are
superseded by profile creation tests. The internal validator remains.
