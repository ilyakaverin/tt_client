# tt_client

tt_client is an independent desktop app for connecting to a TrustTunnel
VPN server on **Fedora 44 x86_64** with **GNOME on Wayland**. You can import
a `tt://` link, switch between VPN profiles from the main window, and
choose which traffic goes through the VPN.

[Download tt_client 0.2.15](https://github.com/ilyakaverin/tt_client/releases/tag/v0.2.15)

## Install

Download both RPMs from the release page and run this command from the
folder where you saved them. Installation requires administrator access.

```bash
sudo dnf install ./trusttunnel-core-1.3.0-1.fc44.x86_64.rpm ./trusttunnel-gui-0.2.15-1.fc44.x86_64.rpm
```

If core **1.3.0** is already installed, install only the GUI RPM.
Open **tt_client** from the application menu.

The GUI is licensed under [Apache-2.0](LICENSE).
[Third-party notices](THIRD_PARTY_LICENSES) · [Maintainer guide](docs/maintainer-guide.md)
