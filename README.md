# tt_client

tt_client is an independent desktop app for connecting to a TrustTunnel
VPN server on **Fedora 44 x86_64** with **GNOME on Wayland**. You can import
a `tt://` link, switch between VPN profiles from the main window, and
choose which traffic goes through the VPN.

[Download tt_client 0.2.17 for Fedora (ZIP)](https://github.com/ilyakaverin/tt_client/releases/download/v0.2.17/tt_client-0.2.17-fedora44-x86_64.zip)

## Install

Extract the installation ZIP and run this command in the extracted
folder. Installation requires administrator access.

```bash
sudo dnf install ./*.rpm
```

If core **1.3.0** is already installed, you can update using just the
GUI RPM from the [release page](https://github.com/ilyakaverin/tt_client/releases/tag/v0.2.17).
Open **tt_client** from the application menu.

Installation never enables or starts the VPN service and keeps existing
configurations. It sets `/etc/trusttunnel` and `/etc/trusttunnel/profiles`
to root-only access (0700), which the profile tools require. A service
unit in `/etc/systemd/system` keeps precedence over the packaged one.

### Verify the download

The RPMs are not GPG-signed yet. The `SHA256SUMS` inside the ZIP only
detects corrupted extraction, so compare the ZIP itself with the SHA-256
shown next to it on the [release page](https://github.com/ilyakaverin/tt_client/releases/tag/v0.2.17):

```bash
sha256sum tt_client-0.2.17-fedora44-x86_64.zip
```

In the extracted folder, check both RPMs. With the GitHub CLI you can
also verify that `SHA256SUMS` was produced by this repository's release
workflow:

```bash
sha256sum -c SHA256SUMS
gh attestation verify SHA256SUMS --repo ilyakaverin/tt_client
```

The GUI is licensed under [Apache-2.0](LICENSE).
[Third-party notices](THIRD_PARTY_LICENSES) · [Maintainer guide](docs/maintainer-guide.md)
