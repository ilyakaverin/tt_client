# tt_client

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
helpers. Manual/static tt:// import, profile management, TLS/DNS fields,
per-connection routing settings and shared named Routing profiles are
implemented. Reliable live tunnel readiness remains pending.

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

## Install on Fedora 44 x86_64

The verified development build is GUI **0.2.14** with core **1.3.0**.
Download and unpack the needed ZIP artifacts into the same directory.
[GUI RPM](https://github.com/ilyakaverin/tt_client/actions/runs/47424521213/artifacts/15890228073)
· [Core RPM](https://github.com/ilyakaverin/tt_client/actions/runs/47334205375/artifacts/15840346671).

### First installation

Install both packages together so DNF can resolve the GUI dependency on
the core. Launch **tt_client** from the application menu as your desktop
user.

```bash
sudo dnf install ./trusttunnel-core-1.3.0-1.fc44.x86_64.rpm ./trusttunnel-gui-0.2.14-1.fc44.x86_64.rpm
rpm -q trusttunnel-gui trusttunnel-core
/usr/bin/trusttunnel-gui
```

### Update the GUI

If the compatible core is already installed, update only the GUI.

```bash
pkill -x trusttunnel-gui || true
sudo dnf install ./trusttunnel-gui-0.2.14-1.fc44.x86_64.rpm
rpm -q trusttunnel-gui trusttunnel-core
/usr/bin/trusttunnel-gui
```

Use `sudo dnf reinstall ./trusttunnel-gui-0.2.14-1.fc44.x86_64.rpm`
to install a corrected RPM of the same version. Installation leaves
starting and enabling the VPN to the user. The CI RPMs are unsigned
development packages. Keep an older working GUI RPM if you need the
option to return to that version.

### Return to GUI 0.2.13

Use the [previous GUI RPM](https://github.com/ilyakaverin/tt_client/actions/runs/47421434128/artifacts/15889865555).
The tested rollback is from GUI 0.2.14 to 0.2.13 with core 1.3.0.
Close the GUI first. After the transaction, reopen it and check the
selected VPN and its routing rules.

```bash
pkill -x trusttunnel-gui || true
sudo dnf downgrade ./trusttunnel-gui-0.2.13-1.fc44.x86_64.rpm
rpm -q trusttunnel-gui trusttunnel-core
/usr/bin/trusttunnel-gui
```

To return to 0.2.14, follow the GUI update steps above with that RPM.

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

## License

The original tt_client code is licensed under [Apache-2.0](LICENSE).
See [third-party license notices](THIRD_PARTY_LICENSES) for bundled Rust
dependencies. The app is an independent GUI for TrustTunnel. The separate
core RPM preserves upstream licensing and executable provenance.
