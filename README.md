# TrustTunnel GUI

Independent native GTK4/Rust desktop client for the official TrustTunnel
VPN core, targeting Fedora 44 x86_64 (GNOME/Wayland). Development preview,
not a finished or fully tested distribution.

## Start here

- [AGENTS.md](AGENTS.md) — mandatory development and safety constraints.
- [PROJECT_STATUS.md](PROJECT_STATUS.md) — current versions, CI status,
  architecture, paths, features and verification gaps.
- [ROADMAP.md](ROADMAP.md) — ordered next tasks.
- [Architecture decisions](docs/adr/) — historical design reasoning;
  current implementation status is in PROJECT_STATUS.md.
- [GitHub Actions](https://github.com/ilyakaverin/tt_client/actions) —
  strict checks and experimental RPM artifacts.

The GUI uses systemd D-Bus for lifecycle controls, a separate verified
official core RPM, protected TOML profiles and narrowly scoped Polkit
helpers. Manual/static tt:// import, profile management, TLS/DNS fields
and per-connection routing editor are implemented. Shared named routing
profiles and reliable live tunnel readiness remain pending.

## Development on Fedora

With the user's approval, install the toolchain/development packages
if missing (use the workflow as the canonical build dependency list):

```bash
sudo dnf install git gcc gtk4-devel pkgconf-pkg-config rust cargo rustfmt clippy
rustc --version
cargo --version
pkg-config --modversion gtk4
# Generate once if absent; review and commit Cargo.lock.
test -f Cargo.lock || cargo generate-lockfile
cargo fmt --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Run cargo fmt before checks when editing Rust. Do not launch development
GUI as root or let tests mutate real VPN configuration. See
[CI cost controls](docs/ci-cost-controls.md) for scoped builds and cache.

## Install a successful experimental RPM

Download the current green GUI artifact from Actions, unzip it, and
ensure the compatible core RPM is installed. For 0.2.5, use the
[Fedora build #53 RPM artifact](https://github.com/ilyakaverin/tt_client/actions/runs/47338004909/artifacts/15842409360).

```bash
pkill -x trusttunnel-gui || true
sudo dnf install ./trusttunnel-gui-0.2.5-1.fc44.x86_64.rpm
rpm -q trusttunnel-gui trusttunnel-core
/usr/bin/trusttunnel-gui
```

For an existing 0.2.5 install, use `sudo dnf reinstall ./trusttunnel-gui-0.2.5-1.fc44.x86_64.rpm`.
Do not install a failed or pending version. These are private development
packages, not a signed public repository. Keep old working packages and
protected config backups; do not share credentials. Installing GUI does
not start or enable VPN. Core updates are independent.

## Resource measurements

On the running release GUI, use the ordinary desktop account:

```bash
pid=$(pgrep -x trusttunnel-gui | head -n 1)
grep -E '^(Rss|Pss|Private_Clean|Private_Dirty):' /proc/"$pid"/smaps_rollup
top -p "$pid"
```

Record idle stopped/running results, actual versions and test conditions.
A successful CI build or active systemd unit is not evidence of a live
VPN or correct split routing.
