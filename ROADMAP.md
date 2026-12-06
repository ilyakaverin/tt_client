# Roadmap

Work in small releases, functionality before design. These are proposed
implementation stages, not completed features or promised dates.
Read AGENTS.md and PROJECT_STATUS.md first.

## P0 — restore green 0.2.5 and establish a local baseline

- [x] Fix E0034 in profile_dialog.rs (see PROJECT_STATUS.md); ensure
  correct widget-vs-password visibility semantics and auth value
  preservation even with Advanced collapsed.
- [x] Generate/review/commit Cargo.lock, use --locked for reproducible
  checks. Avoid unrelated dependency upgrades.
- [x] Run fmt, check, Clippy, tests and release build locally on Fedora
  or an equivalent environment. Then confirm GUI CI and RPM artifact;
  no unnecessary Core build.
- [ ] Test creation manually and with valid/invalid tt://, successive
  link loads, credentials masked, DNS list, auth type, select after
  save, and no overwrite of current profile. Keep PEM available,
  defer its desktop test unless needed.
- [ ] Check passwordless select/edit/save/delete on active local wheel,
  refusal while the current VPN runs, cancellation, and close on
  successful Select. Check actual installed package and effective
  systemd unit. Use disposable test profile, not working config.

## P1 — reusable named Routing profiles

User-approved direction: mirror the official mobile application's
routing-profile concept; allow creating named rulesets and assigning
them to multiple VPN connections. The 0.2.6 implementation follows
the versioned upstream sources below:

- https://github.com/TrustTunnel/TrustTunnelFlutterClient/tree/v1.3.0/lib/feature/routing
- https://github.com/TrustTunnel/TrustTunnelFlutterClient/blob/v1.3.0/lib/data/model/routing_profile.dart
- https://github.com/TrustTunnel/TrustTunnelFlutterClient/blob/v1.3.0/lib/data/model/routing_profile_data.dart
- https://github.com/TrustTunnel/TrustTunnelClient/blob/v1.3.0/trusttunnel/README.md
- https://github.com/TrustTunnel/TrustTunnelClient/blob/v1.3.0/trusttunnel/src/config.cpp

Design the data model and migration before adding helpers or GUI.

1. Model a named ruleset with a stable UUID, name, default mode, and
   separate VPN and bypass lists, following mobile v1.3.0. TrustTunnel
   CLI v1.3.0 consumes one effective list. Default VPN maps to
   `general` with the bypass list in `exclusions`. Default bypass
   maps to `selective` with the VPN list in `exclusions`. Retain the
   inactive list when the mode changes and show which list applies.
   Verify domain/wildcard matching against the core before normalizing
   new input. Leave existing rule strings and per-connection TUN CIDRs,
   DNS and kill-switch options intact.
2. Define a versioned root-protected metadata store for rulesets and
   connection assignments outside upstream TOML. Reuse saved connection
   UUIDs and persist the selected UUID separately from the `current`
   alias. On Select, keep both connection IDs when preserving the old
   config and publishing the new one. Keep existing per-connection rules
   as Custom until explicitly assigned. Default is immutable (`general`,
   empty `exclusions`). Require explicit reassignment before deleting a
   ruleset that is still referenced.
3. Materialize only `vpn_mode` and `exclusions` through the existing
   validated helper path. Apply changes to an inactive assignment when
   selecting that connection. Require a stopped service to change the
   selected connection's effective rules, including edits to a shared
   ruleset it uses. Keep one profile lock and define recovery for
   interruptions between writing metadata and publishing `client.toml`.
   Stage protected files, fsync and atomically publish each file, and
   use a durable transaction record to reconcile partial publication
   before allowing another mutation. Reject stale edits and ambiguous
   recovery. Document the independent external systemd start race.
4. Add a native GTK ruleset manager and the same selector to Add and
   Edit once storage and helper tests pass. Use narrowly scoped actions,
   keep the GUI unprivileged, and exercise assignment, switching,
   recovery and upgrade on disposable Fedora fixtures.

Implementation and acceptance:
- [x] Named ruleset create, list, rename, edit, assign, delete with
  predictable handling of referenced rulesets. Define Default behavior.
- [x] Same selector in Add and Edit. Test persistence and profile
  switching with disposable local fixtures.
- [ ] Verify persistence across a real Fedora RPM upgrade and GNOME
  session restart, including Polkit authorization and SELinux.
- [ ] General/selective domain/IP semantics verified against upstream;
  TUN routing/DNS/kill-switch Linux-specific options preserved and
  clearly separated. Decide whether the mobile two-list model can
  map to the core without loss; do not claim unsupported semantics.
- [ ] Safe migration of old per-connection rules and unknown keys;
  no credential exports, root GUI or new broad Polkit permissions.
- [x] Tests for missing/duplicate IDs, association stability, deletion
  references, stopped guard, malformed input, concurrent changes
  (stale revision) and interrupted writes, using disposable fixtures.

The maintainer's desired split tunneling is Russian destinations
direct, others via VPN. Treat the reusable ruleset as the first step.
The built-in .ru/.рф template was removed in 0.2.11. Previously saved
rulesets remain in the catalog. Broader coverage by IP or service needs separate
design, verification, an update policy and user consent.

## P2 — desktop networking and reliability acceptance

- [x] Exercise loss and replacement of the systemd manager on a private
  D-Bus, including late startup, a delayed old reply, and close/reopen.
- [x] Exercise GTK lifecycle on an isolated systemd D-Bus fixture and
  collect release GUI idle measurements. Check the scoped Polkit rule
  and reproduce a service start between edit staging and publication.
  See [P2 local verification](PROJECT_STATUS.md#p2-local-verification).

### Fedora desktop acceptance order

1. [x] **Record the baseline.** On the existing Fedora PC, collect the
   installed GUI/core RPM versions, SELinux mode, effective unit path,
   and service state. Start with the read-only commands in
   [Resume P2](PROJECT_STATUS.md#resume-p2) while the VPN is active.
2. [x] **Verify the RPM upgrade on the existing Fedora PC.** Confirmed
   the selected VPN and routing assignment survived the 0.2.13 upgrade
   and Add profile can reopen after cancellation. The local unit path
   remained in use. CI RPMs also installed into an empty Fedora 44 DNF
   root and the installed GUI launched as an unprivileged user with a
   private GTK display. A booted clean GNOME session remains to be tested.
3. [ ] **Verify controls and authorization.** Use a disposable VPN
   profile for start/stop, fast repeated clicks, close/reopen, failure
   and retry. Check save/edit/select/delete, cancellation, and refusal
   to edit or switch the selected profile while its service is running.
   Exercise Polkit with permitted and disallowed subjects and check
   SELinux with enforcing mode enabled. Review external systemd races
   and interrupted writes using the observed behavior.
4. [ ] **Verify actual traffic.** Use an isolated Fedora environment or
   agree on an interruption window before changing the live tunnel.
   Use two controlled egress targets and known baseline IP addresses.
   Check General and Selective modes, IPv4/IPv6, DNS resolution and
   leaks, LAN exclusions, invalid CIDR rejection, kill switch during
   controlled failure, and recovery of routes and DNS on stop. Follow
   [Fedora acceptance](docs/acceptance-0.2.0.md) with the current UI and
   policy. Follow [ADR 0005](docs/adr/0005-tunnel-readiness.md) for
   endpoint evidence and retain `RunningUnverified` until live readiness
   can be established. Isolated Fedora namespaces verified IPv4/IPv6
   CIDR routes in both modes, LAN bypass, malformed CIDR rejection,
   synthetic DNS, kill-switch behavior on endpoint failure and direct
   access after stop. HTTPS wildcard matching passed on port 443.
   In the HTTP 8080 test the wildcard missed when Host included the
   port. Private systemd-resolved confirmed installation and cleanup
   of TUN DNS. It also reproduced parallel direct and tunneled DNS
   requests with competing catch-all routing domains. Removing only the
   competing catch-all stopped duplicate general queries in the fixture
   and kept specific split-DNS routes. Combined VPN DNS is deferred
   to the follow-up below. See [P2 isolated traffic verification](PROJECT_STATUS.md#p2-isolated-fedora-traffic-verification).
5. [ ] **Measure and record.** On Fedora GNOME/Wayland, measure idle CPU,
   RSS/PSS, and thread count for the release GUI with the service stopped
   and running. Record package versions, conditions, passed checks,
   defects, and blocked checks in [PROJECT_STATUS.md](PROJECT_STATUS.md).

## P3 — packaging and polish

- [x] Document the verified Fedora packages, first installation and
  GUI-only updates.
- [x] Verify a local RPM downgrade from GUI 0.2.14 to 0.2.13 and update
  back in an isolated Fedora root with the same core.
- [x] Choose Apache-2.0 for the original GUI and include upstream and
  dependency license notices with the public prerelease packages.
- [x] Publish the first GitHub prerelease with GUI, separate core and
  verified checksums. RPM signing and a DNF repository remain separate.
- [ ] Validate graphical installation and independent core updates.
  Keep installation free of automatic VPN starts.
- [x] Review GUI CI action versions, cache evidence and artifact
  retention. The GUI workflow uses Node 24 actions. Documented the
  seven-day retention and the limits of the cache timing evidence.
  Migrate the core workflow with its next planned build.
- [ ] Only then review visual polish, accessibility and usability
  with maintainer-approved design. No new GUI framework.

## Deferred TODOs

- [ ] Check wildcard rules such as `*.xn--p1ai` with
  `exclusions_tcp_early_ack_enabled` disabled, the core 1.3.0 default.
  The isolated fixture verified wildcard matching only with early ACK
  enabled, and upstream says early ACK makes wildcard exclusions work
  reliably. New profiles do not set it and rulesets do not change it.
  If matching fails, warn in the ruleset editor or Edit when the active
  list contains a wildcard.

- [ ] Verify TrustTunnel and WireGuard coexistence when both advertise
  the same systemd-resolved catch-all domain (`~.`). Decide whether
  upstream can support an explicit DNS ownership policy. Cover
  split-DNS preservation and restoration across stop and failure.
  Preserve other VPN links and their administrator-managed DNS
  settings. This does not block single-TrustTunnel desktop acceptance.
