# Agent instructions — TrustTunnel GUI

Read PROJECT_STATUS.md and ROADMAP.md before making changes. Consult README.md,
docs/maintainer-guide.md, docs/adr, the relevant acceptance notes and the
actual source. Older ADRs and
acceptance notes describe historical stages; their implementation-status labels
are not authoritative today. Verify current main, installed versions and CI.
Communicate with the maintainer in Russian.

## Product and architecture

- Target Fedora 44, GNOME, Wayland, x86_64. Native Rust (edition 2024),
  gtk-rs and GTK4. No Electron, Tauri, WebView, Libadwaita, Tokio or
  additional GUI framework. Prefer std and GTK/GLib/GIO.
- Functionality and reliability first; no unsolicited redesign. Minimize
  idle CPU, PSS/RSS, new dependencies and background work. Justify any
  dependency, daemon, polling loop or architectural change before adding it.
- Keep GUI unprivileged. Use asynchronous GIO systemd D-Bus calls and
  event subscriptions; no continuous status polling. Service active is
  not proof of a connected VPN. Follow ADR 0005.
- Official upstream core remains separate, verified, independently
  upgradable through trusttunnel-core RPM; no bundled custom VPN core,
  FFI, automatic download of latest binaries or self-updater.
- Installation uses RPM/DNF with administrator authorization. Normal
  supported desktop use must not need a terminal, a new group or session.
  Existing active local wheel users can start/stop the dedicated unit
  and list/save/read/edit/select/delete profiles without repeated prompts.
- Preserve existing configurations, credentials, routes and local
  administrator overrides. Do not silently enable/start/restart VPN,
  alter network settings or modify the host's real configs in tests.
- Server form fields/order should follow official mobile client
  TrustTunnelFlutterClient v1.3.0 (check upstream when making changes).
  Retain supported Linux differences such as auto and multiple addresses.
  Keep visible tt:// import and masked password. PEM support stays,
  but desktop PEM testing is not a priority. Routing rules belong in a
  separate editor; named reusable routing profiles are the next feature.
- Connect or switch a VPN only from an explicit profile click in the main
  window. Keep profile management distinct from connecting. Editing or
  selecting the active configuration must enforce stopped service
  constraints in the privileged helper.

## Privilege and data boundaries

- Fixed absolute paths; root-owned directories 0700 and profiles 0600.
  Do not grant broad sudo, systemd management, raw root file reads,
  shell execution or journal access. Preserve the exact action/argument
  bound Polkit allowlist for active local wheel; other subjects follow
  existing policy. No group membership or global policy changes.
- Privileged helpers must validate IDs, ownership, file type, paths,
  bounded input and allowed keys/types before atomic writes. Use the
  existing lock and stopped checks; do not weaken them. Explicitly
  document remaining races and interrupted-operation recovery.
- No stored password/auth-key export in passwordless snapshot; do not
  expose real credentials, private DNS data or tt:// links in logs,
  commits, screenshots or test fixtures. Use synthetic test data.
- Keep TLS verification enabled by default. Preserve existing explicit
  compatibility options from links without silently weakening security.
  No privileged arbitrary certificate paths.
- Do not remove a user's working config, override unit, or old manual
  installation. Ask before privileged live-host changes; use disposable
  fixtures/VM for destructive or network-disruptive tests.

## Development and release discipline

- Small focused changes. Inspect callers, types, existing tests and
  upstream versioned sources; do not guess APIs or edit by unreliable
  text replacements. Avoid claiming completion from a commit alone.
- Resolve and commit Cargo.lock (currently missing); use --locked once
  it exists. Before committing code run cargo fmt, cargo fmt --check,
  cargo check --locked --all-targets, cargo clippy --locked --all-targets
  -- -D warnings, cargo test --locked. For a release also build release
  and validate RPM. Report any checks not run and why.
- On Fedora, use the same compiler and dependencies as
  .github/workflows/fedora.yml. Keep strict formatting/lint/test checks;
  do not weaken or skip them just to pass CI. Check the actual GitHub
  Actions job conclusion and artifacts, not merely workflow creation.
- For user-visible releases increment Cargo.toml and GUI RPM spec
  version together with the workflow's version assertion. CI-only
  corrections do not require a new GUI version. Do not rebuild core
  for GUI-only changes. Retain scoped triggers, cancellation and
  download-only Cargo cache. Do not change billing or delete artifacts
  without approval.
- Prefer local checks before push to conserve Actions minutes. Do not
  install tools system-wide or run sudo automatically. If necessary,
  explain prerequisites and ask for the administrator's explicit action.
- Commit code/docs to the requested repo/branch in logical changes,
  respecting existing user changes. Update PROJECT_STATUS.md for material
  changes and record remaining acceptance gaps. Never commit secrets
  or generated build output.
- Each new-version handoff MUST include actual artifact or CI link,
  exact commands to close/install/check version/start, and distinguish
  pending/failed CI from downloadable successful RPM. Use the actual
  version in the filename. Example (replace X.Y.Z):
  ```bash
  pkill -x trusttunnel-gui || true
  sudo dnf install ./trusttunnel-gui-X.Y.Z-1.fc44.x86_64.rpm
  rpm -q trusttunnel-gui trusttunnel-core
  /usr/bin/trusttunnel-gui
  ```
  If already installed and a corrected same-version RPM is required,
  use dnf reinstall instead. Do not reinstall core unnecessarily.
- Report blockers, limitations, decisions made without explicit user
  guidance, and what desktop tests remain. CI success is not proof of
  Polkit, SELinux, actual egress, DNS cleanup, or tunnel readiness.
