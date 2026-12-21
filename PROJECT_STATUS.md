# Project status — Codex handoff

Snapshot: 2026-12-21. Repository ilyakaverin/tt_client, branch main.
This document records source and CI status, not a claim of full
desktop acceptance. Recheck main and current GitHub Actions on entry.

## GUI 0.2.20 published, desktop checks pending

GUI 0.2.20 releases two changes merged after 0.2.19 and the main
window changes below. Release notes:
[docs/release-0.2.20.md](docs/release-0.2.20.md).

- Profile management ([PR #1](https://github.com/ilyakaverin/tt_client/pull/1)):
  deleting the selected profile checks its UUID and the routing catalog
  revision. The 128-profile limit counts actual saved profiles, and an
  over-limit inventory remains available for cleanup. Busy locks return
  immediately. Connection switches use targeted metadata checks before
  refreshing the full inventory. External configuration changes that
  bypass the profile lock can still race with GUI operations.
- Credential leak hardening ([PR #2](https://github.com/ilyakaverin/tt_client/pull/2)):
  password, Client Random and auth key fields use GtkPasswordEntry
  (locked secure memory; a peek icon replaces the Show password
  checkbox). A loaded `tt://` link is cleared from its visible field.
  The GUI wipes its own credential copies (Profile, patch tables, helper
  stdin) on drop; GTK, GLib and toml-internal copies are not covered.
  The helper removes orphaned `.update-<pid>` staging files under the
  exclusive lock. The profile manager ignores superseded list refreshes.

[Fedora CI](https://github.com/ilyakaverin/tt_client/actions/runs/48406737112)
passed on main at 6eeb7fa with version 0.2.19; its artifacts expired
after seven days. With the version bump at fb48ac7,
[Fedora CI](https://github.com/ilyakaverin/tt_client/actions/runs/50852376025)
passed on main with Fedora rustc 1.100.1: formatting, strict Clippy,
55 tests, release build and the GUI RPM. That build predates the main
window changes and is not the release build. The release build is
[Fedora CI](https://github.com/ilyakaverin/tt_client/actions/runs/50858611290)
at 7c8444f: 59 tests and the GUI RPM. The cloud session's git proxy
refuses tag writes, so the release workflow also runs from **Run
workflow** on main. The maintainer ran it:
[release run](https://github.com/ilyakaverin/tt_client/actions/runs/50861804376)
passed and published the [public prerelease](https://github.com/ilyakaverin/tt_client/releases/tag/v0.2.20).
GitHub created the lightweight tag `v0.2.20` at 9ff47ec, whose build
inputs match 7c8444f. The downloaded ZIP matched its published SHA-256
(`f3867c6baa75c2c08b77d6b81e5d0ae0021a357de23c70c56a87a3dafa45337b`),
and both RPMs passed `SHA256SUMS`: the GUI RPM matches the CI build and
the core RPM matches its pinned digest. The attestation was not verified
from the cloud session, which cannot reach the Sigstore hosts.
On 2026-12-21, Ubuntu 24.04 with Rust 1.97.0
and GTK 4.14.5 passed formatting, the locked all-target check, strict
Clippy, all 55 tests (including the GUI binary tests) and the locked
release build. A trial RPM with substituted systemd macros passed the
spec `%check` and the file list. Fedora mirrors were unreachable from
that session, so the Fedora toolchain build and RPM are left to CI.
Pending desktop checks: the peek icon, Edit
placeholders that keep stored secrets, link clearing, deleting the
selected profile, the busy message and switching time on Fedora, and
the connection status below.

## Main window and connection status (in 0.2.20)

The maintainer asked on 2026-12-21 to remove the status card, show the
heart in the selected profile row, drop "(Selected)" from the profile
manager, and keep the row blue only for an actual connection derived
from indirect signs. The maintainer approved the screenshots; the
decision is recorded in [ADR 0005](docs/adr/0005-tunnel-readiness.md#connected-from-core-reports-2026-12-21).

- While the unit is active and the window is open, the GUI runs one
  `journalctl --follow` for the current invocation (`_SYSTEMD_UNIT`,
  `_SYSTEMD_INVOCATION_ID` and the main `_PID`, all set by journald),
  filtered by `--grep` to the core 1.3.0 messages `Successfully
  connected to endpoint` and `Waiting recovery: to next=`. No polling.
  InvocationID and MainPID come from systemd D-Bus properties.
- The row is blue only after the connected message of the current run.
  Recovery shows Reconnecting; an unreadable journal or an ended reader
  shows Connection not confirmed; leaving the active state clears it.
- Core 1.3.0 does not log CONNECTING, RECOVERING or WAITING_FOR_NETWORK,
  so after a network loss the row can stay blue until the core logs
  recovery. The message is the core's claim, not a route or DNS check.
- Verified in Ubuntu with GTK Broadway, a private D-Bus systemd stub,
  stub journalctl and synthetic profiles: all states rendered as
  expected. Fedora journal access for wheel, the real core messages and
  the reader's resource cost on the desktop remain to be checked.

## Resume P2

Continue with [Fedora desktop acceptance](ROADMAP.md#fedora-desktop-acceptance-order),
step 3 (controls and authorization). The available desktop is the
maintainer's local Fedora PC. A read-only check on 2026-12-06 found
GUI 0.2.17-1.fc44 (not yet 0.2.18) and core 1.3.0-1.fc44, SELinux
Enforcing, the user in wheel, and the loaded unit active and running
at `/etc/systemd/system/trusttunnel.service`. Earlier, the maintainer
confirmed the post-upgrade check for selected connection, routing
assignment and reopening Add profile after closing it without saving.
A clean RPM install passed in an isolated Fedora root. `gh` is not
installed on this PC, so check Actions through the web UI or ask the
maintainer before installing tools.

Step 3 interrupts the live tunnel. It was proposed on 2026-12-06 but
not started: wait for the maintainer to agree on an interruption window.
The agreed sequence, run by the maintainer (sudo and GUI clicks):

1. Install GUI 0.2.20 from the public ZIP with `dnf install`, without
   reinstalling core, then confirm the selected VPN and ruleset survived.
2. With a disposable profile containing synthetic data: start/stop,
   the new power button, fast repeated clicks, close/reopen, a failing
   start and retry, switching back to the working profile.
3. Save/edit/select/delete and cancellation without password prompts;
   refusal to edit or switch the selected profile while it runs.
4. Add a `*.рф` rule and confirm it reopens as Unicode.
5. Afterwards collect `sudo ausearch -m avc -ts recent` for review.
   Test Polkit for a non-wheel subject only in a VM, not on the live PC.
6. Agent-side read-only: sample idle CPU, RSS/PSS and threads of the
   GUI with the service stopped (closes part of step 5).

If no interruption window is available, the non-live alternative is
the P3 CI review (action warnings, Cargo cache, artifact retention).
The following read-only checks refresh the baseline:

```bash
rpm -q trusttunnel-gui trusttunnel-core
getenforce
systemctl show trusttunnel.service -p FragmentPath -p LoadState -p ActiveState
```

The maintainer deferred the custom VM run. Keep booted GNOME and
full Polkit/SELinux acceptance open while progressing package
documentation. The README now covers a fresh two-RPM install and a
GUI-only update using the verified artifacts.

## Current versions and build status

- GUI 0.2.20 is the current [public prerelease](https://github.com/ilyakaverin/tt_client/releases/tag/v0.2.20); see
  [GUI 0.2.20 published, desktop checks pending](#gui-0220-published-desktop-checks-pending).
- GUI 0.2.19 rounds the white icon tile while preserving the original
  heart. The selected profile editor explains the stopped-service
  requirement for renaming. Main window states now say Connecting,
  Disconnecting and Disconnected; an active unit says VPN service
  running. The installed local unit reports Type=exec and NotifyAccess=none.
  No current tunnel-ready signal is exposed by the reviewed CLI.
  Local formatting, locked check, strict Clippy, 51 tests, release build
  and RPM validation passed. [Fedora CI](https://github.com/ilyakaverin/tt_client/actions/runs/47633871127)
  passed. The [public prerelease](https://github.com/ilyakaverin/tt_client/releases/tag/v0.2.19)
  ZIP passed checksum verification. The maintainer reported no issues
  in an informal desktop check; RPM queries confirmed GUI 0.2.19 and
  core 1.3.0 installed. The detailed P2 scenarios remain open.
- GUI 0.2.18 adds a power icon next to the
  settings button while the service is running. It stops the service
  even when the profile list is unavailable, for example while an
  interrupted change waits for the service to stop. Routing rules accept
  Unicode domains such as `*.рф` and store them as punycode
  (`*.xn--p1ai`); stored punycode is shown as Unicode for editing. The
  helper still accepts ASCII rules only. The packaged unit comment now
  describes the installed unit, and the README explains download
  verification and the 0700 configuration directories. Fedora 44
  container checks: formatting, locked all-target check, strict Clippy,
  51 tests and release build passed. [Fedora CI](https://github.com/ilyakaverin/tt_client/actions/runs/47504426363)
  passed at f17dd3e. The [public prerelease](https://github.com/ilyakaverin/tt_client/releases/tag/v0.2.18)
  reuses that build because the release commit changed no build inputs.
  The downloaded ZIP matched the release assets and SHA256SUMS, and the
  core RPM matched its pinned digest. Desktop checks of the disconnect
  button and Unicode rules are pending.
- GUI 0.2.17 simplifies the VPN profiles window. Connections are chosen
  in the main window; saved profiles use labeled pencil and trash
  icon buttons for management. Deletion retains its confirmation.
  Fedora checks, 50 tests, an isolated GTK check and the public package
  checksum verification passed. The [public prerelease](https://github.com/ilyakaverin/tt_client/releases/tag/v0.2.17)
  provides a single installation ZIP with separate GUI and core RPMs.
- GUI 0.2.16 uses `packaging/desktop/pic.jpg` as the source for its
  installed PNG icon. The heart stays visible and pulses for the active
  unit. The internal unverified state still represents systemd lifecycle
  only. Local Fedora checks, 50 tests, RPM validation, and an isolated
  GTK status check passed. The [public prerelease](https://github.com/ilyakaverin/tt_client/releases/tag/v0.2.16)
  passed [Fedora CI](https://github.com/ilyakaverin/tt_client/actions/runs/47498013368).
  The public RPMs matched the release checksums.
- GUI 0.2.15 renames the main window and launcher to tt_client.
  The [public prerelease](https://github.com/ilyakaverin/tt_client/releases/tag/v0.2.15)
  includes both Fedora 44 x86_64 RPMs and attested checksums.
  The [Fedora build](https://github.com/ilyakaverin/tt_client/actions/runs/47450967539)
  and [release job](https://github.com/ilyakaverin/tt_client/actions/runs/47451936479)
  succeeded. Both publicly downloaded RPMs matched SHA256SUMS.
  The project uses Apache-2.0 and the GUI RPM includes the license and
  bundled Rust notices. The public prerelease workflow uses a successful
  same-commit Fedora GUI build and the independently verified core 1.3.0
  RPM. It attests release checksums. RPM signing and a DNF repository are
  separate distribution work.
- GUI 0.2.14 shows the selected VPN and service state above a clickable
  list of VPN profiles. Clicking another profile runs stop, guarded
  selection and start in sequence. Clicking the running profile stops
  the service. Routing ruleset management is in VPN profiles settings.
  Local formatting, locked check, strict Clippy, 50 tests, release build
  and RPM checks passed. An isolated GTK fixture with stubbed systemd
  and profile helper verified start, switch order and stop.
  The maintainer reported the new screen worked on the desktop.
  The Fedora 44 PC had GUI 0.2.14-1.fc44 and core 1.3.0-1.fc44,
  SELinux Enforcing, an active Wayland session and the active local
  systemd unit. An idle 12-second GUI sample with the unit active
  recorded zero CPU ticks, 92,700 KiB RSS, 24,821 KiB PSS and 11 threads.
  The stopped-state GNOME sample is pending. See the isolated traffic
  checks below.
  A failed step stops the sequence. A failed start after selection leaves
  the requested profile selected for retry. An external systemd start or
  configuration change can still race with GUI operations.
- GUI 0.2.13 restores Add profile after the routing catalog request.
  [Fedora CI](https://github.com/ilyakaverin/tt_client/actions/runs/47421434128)
  passed and published the [GUI RPM](https://github.com/ilyakaverin/tt_client/actions/runs/47421434128/artifacts/15889865555).
  Isolated GTK testing covered reopening after closing the form without
  saving and retrying after a catalog read failure. Fedora formatting,
  locked checks, strict Clippy, 51 tests, release build and local RPM
  checks passed.
- GUI 0.2.12 adds saved routing rulesets as toggle buttons in the main
  window. While the unit is stopped, clicking an inactive ruleset
  assigns it immediately; clicking the active ruleset applies Default
  (General with no domain/IP exclusions). The catalog is preserved.
  Current assignment and ruleset names are read under the shared
  inventory lock. Writes use the existing revision, selected-profile
  identity and stopped-service guards. Local Fedora formatting, locked
  checks, strict Clippy, 51 tests, release build and RPM checks passed.
  Isolated GTK and helper fixtures covered switching, returning to
  Default and refusal while running. Live desktop verification is pending.
- GUI 0.2.11 removes the built-in .ru/.рф template from the ruleset
  editor. Previously saved rulesets remain available. The routing forms
  explain which destinations use the tunnel and which bypass it, and the
  ruleset editor marks the list inactive in the current mode. Local
  Fedora formatting, locked check, strict Clippy, 51 tests, release
  build and RPM checks passed. An isolated GTK test verified template
  removal and the captions in both modes. Desktop acceptance is pending.
- GUI 0.2.10 opens Routing profiles at the assigned named ruleset and
  shows the selected VPN's current assignment. Use for selected VPN
  assigns a saved ruleset through the existing guarded edit operation.
  Save ruleset edits the catalog. Fedora 44 formatting, locked
  all-target check, strict Clippy, 51 tests, release build and local RPM
  checks passed. Isolated GTK and helper fixtures verified preselection,
  the assignment request, refusal while running and the inventory change
  from Custom to the assigned name. Live desktop verification is pending.
- GUI 0.2.9, [807419a](https://github.com/ilyakaverin/tt_client/commit/807419a),
  passed [Fedora CI](https://github.com/ilyakaverin/tt_client/actions/runs/47368682245).
  The [GUI RPM artifact](https://github.com/ilyakaverin/tt_client/actions/runs/47368682245/artifacts/15856544930)
  is available. The main window for 0.2.9 shows the selected connection's routing profile
  in the main window and offers an editable .ru/.рф bypass template in
  Routing profiles. Save the template before assigning it in Add or Edit.
  It uses General mode with `*.ru` and `*.xn--p1ai`, with no IP geolocation.
  Inventory reads the routing name under the existing shared profile lock.
  Local Fedora 44 formatting, locked all-target check, strict Clippy,
  all 51 tests, release build and RPM checks passed. A synthetic inventory
  fixture verified Custom, Default and named assignment metadata.
  A private GTK Broadway test verified preset field values and the
  main-window label with synthetic inventory data.
  Fedora desktop acceptance remains pending. Check label refresh after
  switching, reassigning and renaming, and direct egress for both wildcard
  rules.
- Previous GUI release: 0.2.8, [25c0979](https://github.com/ilyakaverin/tt_client/commit/25c0979).
  The GUI follows systemd's current D-Bus owner. Loss of the owner disables
  service controls. A replacement owner receives a fresh subscription and
  status read. Closing the window releases its monitor.
  Local formatting, all-target check, strict Clippy, all 51 tests and
  release build passed.
- Previous green GUI: 0.2.8, [Fedora build #56](https://github.com/ilyakaverin/tt_client/actions/runs/47349362374).
  Formatting, strict Clippy, tests, release build and RPM checks passed.
  Actions published the [GUI RPM artifact](https://github.com/ilyakaverin/tt_client/actions/runs/47349362374/artifacts/15849806592).
  The Actions API confirmed the upload. Cloud artifact download returned HTTP 403.
- GUI 0.2.7, [86e111b](https://github.com/ilyakaverin/tt_client/commit/86e111b).
  Selected-profile edits and renames recheck the service after syncing
  the staged file, immediately before replacing `client.toml`.
  Local formatting, all-target check, strict Clippy, all 51 tests and
  release build passed.
- Previous green GUI: 0.2.7, [Fedora build #55](https://github.com/ilyakaverin/tt_client/actions/runs/47344115668).
  Formatting, strict Clippy, tests, release build and RPM checks passed.
  Actions published the [GUI RPM artifact](https://github.com/ilyakaverin/tt_client/actions/runs/47344115668/artifacts/15847366780).
  The Actions API confirmed the upload. Cloud artifact download returned HTTP 403.
- GUI 0.2.6, [cadf1e8](https://github.com/ilyakaverin/tt_client/commit/cadf1e8).
  Adds named Routing profiles and assignments in
  Add/Edit, backed by a root-protected catalog and recoverable writes.
  Local format, all-target check, strict Clippy, all 50 tests, release
  build and GTK smoke checks passed on the Debian development machine.
  The built helpers also passed a create, assign, select, edit and detach
  smoke test in an isolated Fedora 44 container with a stubbed systemctl.
- Previous green GUI: 0.2.6, [Fedora build #54](https://github.com/ilyakaverin/tt_client/actions/runs/47341913547).
  Formatting, strict Clippy, tests, release build and RPM checks passed.
  Actions published the [GUI RPM artifact](https://github.com/ilyakaverin/tt_client/actions/runs/47341913547/artifacts/15846791340)
  for Fedora 44 x86_64, with seven-day retention. The Actions API
  confirmed the upload. The cloud machine received HTTP 403 on download.
- Previous green GUI: [0.2.5, Fedora build #53](https://github.com/ilyakaverin/tt_client/actions/runs/47338004909).
- Local Debian 13 x86_64 checks passed with Rust 1.94.0 and GTK 4.18.6:
  formatting, locked all-target check and strict Clippy, 43 tests,
  and the locked release build. The release GUI opened under Xvfb.
  A separate GTK form check with synthetic data covered manual input,
  masked fields, both TLS modes, a collapsed Advanced section, DNS,
  and successive static links with and without both authentication values.
- Official core 1.3.0-1.fc44.x86_64, [Core RPM #19](https://github.com/ilyakaverin/tt_client/actions/runs/47334205375)
  successful. Independent update; do not rebuild for GUI changes.

## Implemented architecture and files

| Area | Source |
|---|---|
| Native GUI, version footer and controls | src/main.rs, src/state.rs, src/core_package.rs |
| Asynchronous unit lifecycle via systemd D-Bus | src/systemd.rs |
| On-demand historical endpoint evidence | src/endpoint_evidence.rs, scripts/endpoint-evidence.sh |
| Profile management and inventory | src/profile_manager.rs, src/profile_inventory.rs |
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
The editor still uses the alias `current`. The routing catalog stores
the selected connection's stable UUID and keeps it when Select moves
the old configuration into the saved set. Existing profiles start as
Custom. Their embedded rules are kept on upgrade and on selection.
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
- Edit connection routing settings remains available via **VPN profiles >
  Edit**. Named rulesets manage domain/IP exclusions and mode. Use Custom
  to manage those fields per connection. Geo-IP data and a Russia preset
  remain separate design work.
- The main screen reports `VPN service running` while the unit is active.
  In the isolated Fedora endpoint failure test, the core process stayed
  alive while tunneled IPv4 and IPv6 traffic stopped. Live `Connected`
  is deferred until the official Linux core exposes current state and
  state change events. See [ADR 0005](docs/adr/0005-tunnel-readiness.md).
- No signed public package repository, final distribution licensing,
  multi-user delegation or automatic rollback yet.

## Routing profiles in 0.2.6

- Open **VPN profiles > Routing profiles…** to create, rename, edit or
  delete a ruleset. Assign it from **Routing profile** in Add or Edit.
  Reassign connections before deleting a referenced ruleset.
- Default uses General with no domain/IP exclusions. With VPN as the
  default route, the Direct list is applied. With Direct as the default
  route, the Through VPN list is applied. Both lists are stored.
  IP, CIDR, hostname, wildcard and port values use the CLI's documented
  syntax. TUN CIDRs, DNS and kill-switch settings remain per connection.
- The root helper stores the catalog at `/etc/trusttunnel/.routing.toml`
  (0600), with fixed `routing-read` and `routing-edit` Polkit actions.
  The helper projects the active rule list only when applying a selected
  configuration. It requires a stopped service for changes to that
  configuration. Assignment and ruleset edits check the catalog revision.
- The existing profile lock serializes readers and writers. Pending
  transactions keep bounded before/after images in a root-only directory
  (0700, files 0600). Opening **Routing profiles…** can resume a pending
  transaction with the authorized helper. Disconnect first if recovery
  still needs to publish `client.toml`. A missing image or unexpectedly
  changed file stops recovery and requires administrator inspection.
  External systemd starts and administrator file edits are outside this lock.

## P2 local verification

- In 0.2.8, the private D-Bus/Xvfb fixture verified initial launch
  while the manager is absent, manager replacement with a different
  unique owner, rejection of a delayed reply from the old manager, and
  close/reopen with one subscription. The fixture also reproduced the
  manager's `AlreadySubscribed` reply for the same client connection.
  Full replacement of the system bus daemon still needs verification.
- In the same Debian 13 and Xvfb release idle sample, 0.2.8 recorded
  zero CPU ticks and zero status reads over 12 seconds per state.
  Inactive: RSS 67,240 KiB, PSS 55,529 KiB, 20 threads.
  Active: RSS 67,076 KiB, PSS 55,325 KiB, 16 threads.
- On a private D-Bus fixture with GTK under Xvfb, the window handled
  start, stop, repeated clicks, a failed job, retry and close/reopen.
  An active service presented `Service running · VPN unverified`.
- In a disposable Fedora 44 container with a stubbed systemctl, the
  0.2.7 release helper refused both edit and rename when the service
  became active after staging. The selected config's checksum stayed
  the same and the staged file was removed. Editing a saved profile
  succeeded while the selected service was active. The independent systemd
  start race between the last check and rename is still possible.
- 160 synthetic action/subject combinations matched the Polkit rule
  and nine unique executable/argument bindings matched the XML policy.
- Debian 13, Xvfb, Cairo renderer, release 0.2.7, 12 seconds per state
  with a private D-Bus service fixture and `/proc` counters. Both samples
  recorded zero CPU ticks and zero status queries after settling.

  | Simulated unit state | RSS (KiB) | PSS (KiB) | Threads |
  |---|---:|---:|---:|
  | Inactive | 67,300 | 55,589 | 19 |
  | Active | 67,140 | 55,411 | 16 |

  Repeat resource measurements on Fedora GNOME/Wayland with the real
  service. The fixture measures the GUI in isolation from the VPN core.

## P2 clean Fedora RPM installation

The GUI 0.2.14 and core 1.3.0 CI RPMs installed together into an empty
Fedora 44 DNF installroot in a private mount namespace. RPM verification
passed for both packages. The unit was disabled, the configuration
directories had mode 0700 and there was no client configuration.
The transaction reported catalog and mount warnings from systemd
scriptlets in the nonbooted root. It completed successfully. The two
private CI RPMs are unsigned.

The installed GTK application started as UID 1000 with a private
Broadway display and session bus. The installed helpers passed first
save, additional save, refusal to select while the service was marked
active, selection, reading a snapshot without the password, editing and
deletion on synthetic data. The helper run used a stub systemctl.
GNOME application-menu launch, real active-seat Polkit authorization,
and SELinux behavior under a booted clean Fedora desktop remain open.

### GUI rollback in the isolated Fedora root

DNF downgraded GUI 0.2.14 to 0.2.13 from the successful CI RPM, then
updated it back to 0.2.14. Before and after both transactions, file
hashes, permissions and owners matched for the selected and saved VPN
profiles, the shared routing catalog and assignments, the synthetic
local unit and its drop-in. Core remained at 1.3.0, the VPN unit remained
disabled, and both GUI versions could list the profiles. No booted
desktop or working VPN participated in the rollback.

## P2 isolated Fedora traffic verification

On 2026-12-05, the installed Fedora 44 core 1.3.0 and upstream
TrustTunnel endpoint 1.3.1 ran in separate unprivileged user/network
namespaces linked by a private veth pair. The endpoint archive matched
the published SHA-256 and its binary signature matched the pinned
upstream fingerprint. The topology used synthetic peers, credentials
and a certificate trusted only by the test client. The working service
and host routing were outside the fixture.

- HTTP peers reported the source address on IPv4 and IPv6. In General,
  listed CIDRs bypassed the tunnel and unlisted destinations used it.
  In Selective, listed CIDRs used the tunnel and unlisted destinations
  bypassed it. An explicit LAN exclusion bypassed the tunnel in both.
- The private UDP DNS resolver saw the General query from the endpoint,
  and saw the baseline and post-stop queries directly from the client.
  After a deliberate endpoint stop with kill switch enabled, the two
  tunnel-bound HTTP probes and the synthetic DNS query did not reach
  their destinations while the client remained running.
- Stopping the client removed the TUN device and restored direct HTTP
  to all peers. A malformed IPv4 prefix caused a nonzero core exit
  and left no TUN interface.
- With TCP early ACK enabled, an HTTPS host on port 443 matched the
  wildcard in both modes. Two General-mode HTTP requests to the same
  destination on port 8080 differed only in the Host header. The normal
  header with `:8080` went through the tunnel. The portless header
  bypassed it. Core logs show the extracted domain with and without the
  port respectively. The observation is limited to this core version
  and fixture.
- A separate run hid the host's `/run` and used a private D-Bus and
  systemd-resolved. With system DNS changes enabled, core set DNS
  servers and routing domain `~.` on the TUN link. Stopping removed
  that DNS link and queries returned to the original interface.
- With the original interface marked DNS default-route and the TUN as
  the only `~.` link, the controlled DNS query reached the resolver
  only through the tunnel. With both interfaces set to `~.`, the
  resolver observed the same synthetic query both directly and through
  the tunnel while the VPN was up. The active host had two interfaces
  announcing `~.` during a read-only check. No DNS packet-path test
  was run on the host.
- In the private resolver, setting `DefaultRoute=no` on the original
  link left the duplicate DNS requests in place when its explicit
  `~.` remained. Removing only its `~.` left the public test query on
  the TUN path and preserved the original link's DNS server, search
  suffix and more specific routing domain. A query for that specific
  domain still used the original link. The fixture restored the exact
  domain list after stopping the client. The host's links were not
  modified. Combined VPN DNS is a [deferred TODO](ROADMAP.md#deferred-todos)
  outside single-TrustTunnel desktop acceptance.
- Controlled failures on a disposable desktop and full
  Polkit/SELinux acceptance remain open.

## Verification gaps and known limitations

The green build proves only code checks/tests and RPM generation.
No full clean Fedora desktop acceptance has been completed. Verify
passwordless actions and denial/cancellation, actual config preservation,
routing, DNS, IPv4/IPv6, kill switch and loss/recovery. Use disposable
test profiles, retain a protected backup of working config. The cloud
checkout has no Fedora GNOME lab with a TUN device and controlled
TrustTunnel endpoint for these checks. PEM feature
stays but the maintainer deferred its desktop test. Previous manual
observations include a working tunnel and GUI idle CPU near 0%, PSS
about 20 MiB on an older release; remeasure, do not treat as a current
benchmark. No final design work until functionality is stable.

Other known limitations: separate external systemd start race;
TOML reserialization does not preserve comments; no automatic edit
backup history after a completed edit; validation is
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
The GUI CI workflow moved to Node 24 actions. The
[Fedora verification run](https://github.com/ilyakaverin/tt_client/actions/runs/47631405462)
passed, restored the download cache and published both build artifacts
without the Node 20 warning. The release workflow checkout was also
updated for the next tag. The core workflow was left for its next
planned build. See [CI cost controls](docs/ci-cost-controls.md).
GitHub account billing was not modified or verified.
