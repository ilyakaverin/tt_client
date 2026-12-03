# TrustTunnel GUI

An independent native desktop client project for TrustTunnel on Fedora, using Rust and GTK4. Currently a minimal application scaffold only; VPN functionality is not implemented.

## Development on Fedora

Install a current stable Rust toolchain and GTK development packages:

```sh
sudo dnf install gcc gtk4-devel pkgconf-pkg-config git
rustc --version
cargo --version
cargo run
```

## Release build and baseline measurements

```sh
cargo build --release
ls -lh target/release/trusttunnel-gui
ldd target/release/trusttunnel-gui
./target/release/trusttunnel-gui &
pid=$!
# Run after the window appears:
grep -E '^(Rss|Pss|Private_Clean|Private_Dirty):' /proc/$pid/smaps_rollup
top -p "$pid"
```

The initial scaffold has not yet been built on Fedora. Generate and commit `Cargo.lock` on the first successful dependency resolution. Keep the lockfile under version control.
