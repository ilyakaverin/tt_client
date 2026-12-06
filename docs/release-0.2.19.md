tt_client is an independent GTK4 desktop GUI for the official TrustTunnel
core. This preview targets Fedora 44 x86_64 with GNOME on Wayland.

## Changes

- The white background of the app icon has rounded corners.
- The main window shows Connecting and Disconnecting during the
  corresponding service operations. VPN service running reports
  systemd activity. Tunnel readiness requires a separate core signal.
- Editing the selected profile explains why saving, including
  renaming, requires the VPN to be disconnected.

## Install

Extract the installation ZIP and run these commands in the extracted
folder. If core 1.3.0 is already installed, you can update using only
the separate GUI RPM.

```bash
sudo dnf install ./*.rpm
rpm -q trusttunnel-gui trusttunnel-core
```

Open **tt_client** from the application menu. Installation never enables
or starts the VPN service and preserves existing settings when upgrading.

The GUI is licensed under Apache-2.0. The RPM includes its license and
the bundled Rust dependency notices. The separate core RPM carries the
upstream license, binary signature and provenance. The preview RPMs
are unsigned. Compare the ZIP with the SHA-256 shown on this page, then
verify the checksum attestation with the GitHub CLI and the RPM digests.

```bash
gh attestation verify SHA256SUMS --repo ilyakaverin/tt_client
sha256sum --ignore-missing --check SHA256SUMS
```

Booted clean GNOME, full Polkit and SELinux acceptance, and simultaneous
VPN DNS behavior remain open. See [the project status](https://github.com/ilyakaverin/tt_client/blob/main/PROJECT_STATUS.md).
