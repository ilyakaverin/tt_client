# Project status — Codex handoff

Snapshot: 2026-12-04. Repository ilyakaverin/tt_client, branch main.
This document records source and CI status, not a claim of full
desktop acceptance. Recheck main and current GitHub Actions on entry.

## Current versions and build status

- GUI source: 0.2.5, code commit
  [378d668](https://github.com/ilyakaverin/tt_client/commit/378d668).
  The new-profile form reads `WidgetExt::is_visible` explicitly for both
  TLS authentication fields. Password masking remains independent of
  serialization. Cargo.lock pins the resolved dependencies.
- Latest green GUI: 0.2.5, [Fedora build #53](https://github.com/ilyakaverin/tt_client/actions/runs/47338004909).
  Formatting, strict Clippy, tests, release build, and RPM checks passed.
  Actions published the [GUI RPM artifact](https://github.com/ilyakaverin/tt_client/actions/runs/47338004909/artifacts/15842409360)
  for Fedora 44 x86_64, with seven-day retention. Previous
  [build #52](https://github.com/ilyakaverin/tt_client/actions/runs/47336097223)
  failed with E0034 at Clippy. The Actions API confirmed the RPM upload.
  The cloud machine received HTTP 403 when downloading the archive.
- Local Debian 13 x86_64 checks passed with Rust 1.94.0 and GTK 4.18.6:
  formatting, locked all-target check and strict Clippy, 43 tests,
  and the locked release build. The release GUI opened under Xvfb.
  A separate GTK form check with synthetic data covered manual input,
  masked fields, both TLS modes, a collapsed Advanced section, DNS,
  and successive static links with and without both authentication values.
- Official core 1.3.0-1.fc44.x86_64, [Core RPM #19](https://github.com/ilyakaverin/tt_client/actions/runs/47334205375)
  successful. Independent update; do not rebuild for GUI changes.
- Actual installed GUI version on the maintainer's Fedora is not confirmed
  by the last chat. Ask for rpm -q or inspect locally with consent.

## Implemented architecture and files

| Area | Source |
|---|---|
| Native GUI, version footer and controls | src/main.rs, src/state.rs, src/core_package.rs |
| Asynchronous unit lifecycle via systemd D-Bus | src/systemd.rs |
| On-demand historical endpoint evidence | src/endpoint_evidence.rs, scripts/endpoint-evidence.sh |
| Profile list, selection, deletion, edit entry | src/profile_manager.rs, src/profile_inventory.rs |
| New profile, local static tt:// decoding | src/profile_dialog.rs, src/profile.rs |
| Mobile-aligned edit and routing modal | src/profile_edit.rs |
| Narrow patch and snapshot validation | src/profile_patch.rs, src/config_bytes.rs |
| Helper subprocess integration | src/config_import.rs |
| Privileged helpers, fixed-path storage | src/bin/trusttunnel-import-config.rs, src/bin/trusttunnel-list-profiles.rs, src/profile_store.rs |
| RPMs, unit, Polkit, desktop integration | packaging/ |
| Fedora/core build jobs | .github/workflows/ |

Runtime paths: /usr/bin/trusttunnel-gui, /usr/libexec/trusttunnel/trusttunnel_client,
 /usr/libexec/trusttunnel-import-config, /usr/libexec/trusttunnel-list-profiles.
The systemd unit trusttunnel.service runs the official CLI with
-c /etc/trusttunnel/client.toml. Type=exec; Restart=no; no automatic
enable or start during installation. GUI runs as the ordinary user.
The current profile is client.toml; inactive profiles are UUID-named
TOML files under /etc/trusttunnel/profiles. Protected root-owned storage,
one-shot helpers, explicit key/type patch whitelist. Selecting moves
the old current profile into the saved set; it does not connect.
The selected profile has the special ID current, not a stable UUID.
Review this identity model before introducing shared routing assignments.
The service stop guard accepts systemctl Job= or Job=0 only with
inactive/failed; rejects unknown or busy state. External systemctl calls
are not serialized by the profile lock.

Polkit permits only the dedicated start/stop and exact save/list/read/
edit/select/delete actions for active local wheel users, as implemented
in packaging/polkit. The old rename helper is retained but no separate
GUI Rename button exists. Read snapshot excludes stored password, auth
key and certificate contents; presence metadata is returned. Do not
interpret this as per-app authorization or a complete security audit.
Non-wheel subjects follow existing policy.

The development system previously had a manual TrustTunnel 1.1.5
installation under /opt/trusttunnel_client and a local
/etc/systemd/system/trusttunnel.service. Do not assume these were removed.
A local override may still select another binary/config. The GUI's core
version footer is installed RPM metadata, not proof of the running
binary. Use systemctl show trusttunnel.service -p FragmentPath -p ExecStart
and rpm -q to diagnose without exposing config contents.

## Feature status

- Create and save manual/static tt:// profiles, list, select, delete,
  edit/rename within editor. Add must not overwrite current config.
- 0.2.2 prefilled saved endpoint/routing settings and corrected the
  stopped-service Job parsing. 0.2.3 aligned edit form with mobile and
  granted routine passwordless profile operations. 0.2.4 closes profile
  manager after successful selection. 0.2.5 aligns creation fields and
  passes local build checks.
- Server name, address(es), domain from certificate, username/password,
  routing selector and DNS; Advanced protocol, TLS fingerprint, SNI,
  conditional client random or auth key, PEM and IPv6.
- Existing password/key remain stored; blank secret replacement keeps
  existing values in Edit. Import tt:// is local static decode;
  subscription links are rejected. Explicit imported compatibility
  values are preserved; do not silently disable verification.
- Edit routing rules is reached through VPN profiles > Edit >
  Edit routing rules…. Currently per-connection rules only, not a
  library of reusable named routing profiles. Creation uses Default.
  General mode: VPN except exclusions. Selective mode: VPN only for
  listed exclusions. TUN included/excluded CIDRs are a separate layer.
  Default selection clears domain/IP exclusions, preserves TUN routes.
  No geo-IP database or automatic Russia preset; a suffix is not proof
  of geography. Existing split-route rules must not be silently reset.
- Live readiness remains unresolved: active systemd != connected VPN.
  Historical journal evidence is explicitly not current readiness.
  No raw log export, recurring external probe or privileged log reader.
- No signed public package repository, final distribution licensing,
  multi-user delegation or automatic rollback yet.

## Verification gaps and known limitations

The green build proves only code checks/tests and RPM generation.
No full clean Fedora desktop acceptance has been completed. Verify
passwordless actions and denial/cancellation, actual config preservation,
routing, DNS, IPv4/IPv6, kill switch and loss/recovery. Use disposable
test profiles, retain a protected backup of working config. PEM feature
stays but the maintainer deferred its desktop test. Previous manual
observations include a working tunnel and GUI idle CPU near 0%, PSS
about 20 MiB on an older release; remeasure, do not treat as a current
benchmark. No final design work until functionality is stable.

Other known limitations: separate external systemd start race;
TOML reserialization does not preserve comments; no automatic edit
backup/transaction recovery across shared configs; validation is
structural and not full upstream validation (including PEM). Review helper
input bounds and interrupted selection/mutation behavior before
expanding authorization. Existing historical ADR status labels may
lag actual implementation. See docs/acceptance-0.2.0.md through
docs/acceptance-0.2.5.md for evolution; newer code/status supersedes
older descriptions.

## CI and cost

Scoped GUI/core triggers, cancel obsolete builds, docs-only changes
do not trigger builds. Cargo download cache created in #50; actual
future time savings not yet measured. Strict fmt, Clippy, tests and RPM
checks remain. Cache only registry index/archive and git database;
not target or credentials. Artifacts retained seven days.
GitHub account billing was not modified or verified. Node 20 actions
deprecation warning is nonfatal; review compatible action versions
as a separate maintenance change. Use local checks first.
