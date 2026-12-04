# Roadmap

Work in small releases, functionality before design. These are proposed
implementation stages, not completed features or promised dates.
Read AGENTS.md and PROJECT_STATUS.md first.

## P0 — restore green 0.2.5 and establish a local baseline

- [ ] Fix E0034 in profile_dialog.rs (see PROJECT_STATUS.md); ensure
  correct widget-vs-password visibility semantics and auth value
  preservation even with Advanced collapsed.
- [ ] Generate/review/commit Cargo.lock, use --locked for reproducible
  checks. Avoid unrelated dependency upgrades.
- [ ] Run fmt, check, Clippy, tests and release build locally on Fedora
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
them to multiple VPN connections. The current dropdown is not a
complete implementation. Before code, read versioned upstream sources:

- https://github.com/TrustTunnel/TrustTunnelFlutterClient/tree/v1.3.0/lib/feature/routing
- https://github.com/TrustTunnel/TrustTunnelFlutterClient/blob/v1.3.0/lib/data/model/routing_profile.dart
- https://github.com/TrustTunnel/TrustTunnelFlutterClient/blob/v1.3.0/lib/data/model/routing_profile_data.dart
- https://github.com/TrustTunnel/TrustTunnelClient/blob/v1.3.0/trusttunnel/README.md
- https://github.com/TrustTunnel/TrustTunnelClient/blob/v1.3.0/trusttunnel/src/config.cpp

Design the data model and migration before adding helpers or GUI.
Decide how stable association survives the special current ID and
selection moving files. Preserve independent legacy rules as custom
profiles or an explicit legacy state, never silently replace them.
Do not add arbitrary application metadata to upstream TOML without
checking compatibility. Prefer a small root-protected store and
narrow helper operations over new daemon/dependency. Define transaction,
locking, interruption and recovery semantics, and scope changes to
the selected running connection; never hot-edit or reconnect silently.

Suggested acceptance:
- [ ] Named ruleset create, list, rename, edit, assign, delete with
  predictable handling of referenced rulesets. Define Default behavior.
- [ ] Same selector in Add and Edit; changes persist after GUI restart,
  profile switching and RPM upgrades.
- [ ] General/selective domain/IP semantics verified against upstream;
  TUN routing/DNS/kill-switch Linux-specific options preserved and
  clearly separated. Decide whether the mobile two-list model can
  map to the core without loss; do not claim unsupported semantics.
- [ ] Safe migration of old per-connection rules and unknown keys;
  no credential exports, root GUI or new broad Polkit permissions.
- [ ] Tests for missing/duplicate IDs, association stability, deletion
  references, stopped guard, malformed input, concurrent changes
  and interrupted writes. No testing against live working configs.

The maintainer's desired split tunneling is Russian destinations
direct, others via VPN. Treat the reusable ruleset as the first step.
A curated domain/IP list or geo-data source needs separate design,
verification, update policy and user consent; no invented ru preset.

## P2 — desktop networking and reliability acceptance

- [ ] Follow docs/acceptance-0.2.0.md, with newer UI and policy changes.
  Use two controlled egress targets and known baseline IPs. Verify
  both routing modes, IPv4/IPv6, DNS resolution/leaks, LAN exemptions,
  invalid route rejection, kill-switch behavior and graceful recovery.
- [ ] Verify normal start/stop, fast repeated clicks, GUI close/reopen,
  failure and recovery. Resolve external systemd race/transaction
  recovery where practical without a new persistent daemon.
- [ ] Validate narrow helper boundaries and real Polkit/SELinux behavior
  on clean Fedora and existing install. Test RPM upgrade and preserve
  local overrides and root-protected config.
- [ ] Measure idle CPU, RSS/PSS and threads of release GUI (stopped
  and running); investigate any regression. No polling or silent
  third-party connectivity probes.
- [ ] Investigate reliable live endpoint state per ADR 0005; keep
  RunningUnverified until evidence supports stronger status.

## P3 — packaging and polish (after functional acceptance)

- [ ] Signed distribution/package source, licensing review, clean
  graphical installation, compatible independent core updates and
  tested explicit recovery/rollback. No auto-start or surprise
  interruption.
- [ ] Review CI action version warnings, actual Cargo cache savings,
  artifact retention and dependency update policy. No billing changes
  without approval.
- [ ] Only then review visual polish, accessibility and usability
  with maintainer-approved design. No new GUI framework.
