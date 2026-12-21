tt_client is an independent GTK4 desktop GUI for the official TrustTunnel
core. This preview targets Fedora 44 x86_64 with GNOME on Wayland.

## Changes

- The main window shows only the VPN profile list. The heart is on the
  right of the selected profile: grey when disconnected, amber while
  connecting or reconnecting, white on a blue row when connected.
- A profile turns blue only after the core reports a successful
  connection for the current run, instead of as soon as the service
  starts. The app follows the core's messages in the system journal
  while the service runs. Problems such as a lost connection or an
  unreadable journal are shown under the list.
- The VPN profiles window no longer marks the selected profile.
- Password, Client Random and authentication key fields use GTK password
  entries. An eye icon in the field shows the value instead of the
  former Show password checkbox. In Edit, leaving the field blank still
  keeps the stored value.
- After a `tt://` link fills the form, the link field is cleared.
- The GUI clears its own copies of credentials when it no longer needs
  them. Copies held inside GTK, GLib and the TOML parser are not covered.
- Deleting the selected profile checks that the selection and the routing
  profiles have not changed since the list was shown.
- When another profile operation holds the lock, the action now fails
  immediately with Profile storage is busy instead of waiting.
- The 128-profile limit counts the saved profiles themselves. If more
  exist, the window shows the first 128 so you can delete the rest.
- Switching connections reads only the metadata it needs before
  refreshing the full list, and an outdated list refresh no longer
  replaces a newer one.
- The helper removes leftover temporary files from an interrupted edit.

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
