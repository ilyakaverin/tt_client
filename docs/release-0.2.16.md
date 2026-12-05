tt_client is an independent GTK4 desktop GUI for the official TrustTunnel
core. This preview targets Fedora 44 x86_64 with GNOME on Wayland.
The application has a new heart icon. The heart beside the main-window
status pulses while systemd reports that the VPN service is active.
It stays visible and still when the service is stopped. The status
tracks the service lifecycle.

## Install

Download both RPMs for a first installation. If core 1.3.0 is already
installed, download and install only the GUI RPM.

```bash
sudo dnf install ./trusttunnel-core-1.3.0-1.fc44.x86_64.rpm ./trusttunnel-gui-0.2.16-1.fc44.x86_64.rpm
rpm -q trusttunnel-gui trusttunnel-core
```

Open **tt_client** from the application menu. Installation leaves the
VPN service disabled on a fresh install and preserves existing settings
when upgrading.

The GUI is licensed under Apache-2.0. The RPM includes its license and
the bundled Rust dependency notices. The separate core RPM carries the
upstream license, binary signature and provenance. The preview RPMs
are unsigned. To check downloads, verify the release checksum
attestation with the GitHub CLI and then check the RPM digests.

```bash
gh attestation verify SHA256SUMS --repo ilyakaverin/tt_client
sha256sum --ignore-missing --check SHA256SUMS
```

Clean installation was verified in a Fedora 44 installroot. Booted clean
GNOME, full Polkit and SELinux acceptance, and simultaneous VPN DNS
behavior remain open. See [the project status](https://github.com/ilyakaverin/tt_client/blob/main/PROJECT_STATUS.md).
