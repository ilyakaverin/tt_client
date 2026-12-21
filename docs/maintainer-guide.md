# tt_client maintainer guide

## Start here

- [AGENTS.md](../AGENTS.md) — mandatory development and safety constraints.
- [PROJECT_STATUS.md](../PROJECT_STATUS.md) — current versions, CI status,
  architecture, paths, features and verification gaps.
- [ROADMAP.md](../ROADMAP.md) — ordered next tasks.
- [Architecture decisions](adr/) — historical design reasoning;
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
cargo fmt
cargo fmt --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Run the development GUI as an ordinary user and use synthetic profiles
in isolated tests. See
[CI cost controls](ci-cost-controls.md) for scoped builds and cache.

## Release checks

Build and verify the GUI RPM and check the actual Fedora CI job before
publishing. To publish, either push the release tag, or open **Actions >
Publish tt_client release > Run workflow** and run it on `main`. The
manual run checks that `Cargo.toml` matches the workflow's tag, refuses
an existing tag, and GitHub creates the tag at the current `main`
commit when it publishes the release. Cloud agent sessions cannot push
tags, so they hand this step to the maintainer.

The first public prerelease bundles the independently built
GUI and core RPMs as separate downloads. The checksum file is attested
by GitHub. From the directory containing both release RPMs and
`SHA256SUMS`, verify the file and payloads:

```bash
gh attestation verify SHA256SUMS --repo ilyakaverin/tt_client
sha256sum --strict -c SHA256SUMS
rpm -q trusttunnel-gui trusttunnel-core
```

See the [current release and install instructions](../README.md#install).
Use `dnf reinstall` with the local RPM to install a corrected build of
the same version.

## Return to GUI 0.2.13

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

To update again, follow the [installation instructions](../README.md#install).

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
