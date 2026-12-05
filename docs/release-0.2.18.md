tt_client is an independent GTK4 desktop GUI for the official TrustTunnel
core. This preview targets Fedora 44 x86_64 with GNOME on Wayland.

## Changes

- While the VPN service is running, a power button next to the settings
  button disconnects it. It also works when the profile list cannot be
  read, for example while an interrupted change waits for the VPN to stop.
- Routing rules accept Unicode domains such as `*.рф`. They are saved in
  the form the core expects (`*.xn--p1ai`) and shown in Unicode again
  when you edit them.
- The README explains how to verify the download and the root-only
  access the installation sets on the configuration directories.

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
