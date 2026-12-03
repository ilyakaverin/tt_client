# Experimental core RPM

This is a packaging recipe, not a published or validated RPM. The first
candidate is upstream v1.3.0; verify release availability, archive contents,
runtime dependencies, licensing notices and CLI behavior before building.
Only the main executable is currently packaged. If the official bundle
requires additional runtime files, extend the manifest after reviewing them.
Do not use this recipe for older releases needing a separate setup wizard.

## Build inputs

Obtain the exact stable Linux release for the target architecture from
https://github.com/TrustTunnel/TrustTunnelClient/releases .
Review the release archive and extract it as an unprivileged user into a
private directory (never unpack untrusted archives as root). Obtain the
matching license and any required third-party notices from the release/source.
Consult upstream's verification instructions:
https://github.com/TrustTunnel/TrustTunnelClient/blob/master/VERIFY_RELEASES.md

Independently confirm the documented AdGuard primary signing fingerprint
28645AC9776EC4C00BCE2AFC0FE641E7235E2EC6. Obtain the key through a trusted
channel and export the reviewed public key as trusttunnel-release-key.gpg.
Do not accept key rotation automatically.

For version 1.3.0 and x86_64, prepare this exact source layout:

    trusttunnel-core-1.3.0-x86_64/
      trusttunnel_client
      trusttunnel_client.sig
      LICENSE
      PROVENANCE

PROVENANCE must record the upstream tag, release asset URL, SHA-256 of the
original asset, target architecture and verification results. A locally
calculated archive digest is not publisher authentication. The spec checks
the executable signature and ELF architecture but does not prove that the
binary corresponds to the claimed release tag. Review that association before
packaging. Include any additional required license notices before distribution.

On Fedora, as an ordinary user:

    sudo dnf install rpm-build gnupg2 binutils
    mkdir -p ~/rpmbuild/SOURCES
    tar -czf ~/rpmbuild/SOURCES/trusttunnel-core-1.3.0-x86_64.tar.gz trusttunnel-core-1.3.0-x86_64
    cp trusttunnel-release-key.gpg ~/rpmbuild/SOURCES/
    rpmbuild -bb --define 'core_version 1.3.0' packaging/rpm/trusttunnel-core.spec

For aarch64 use an aarch64 Fedora build environment and matching source name.
For a new release update the version macro and provide reviewed matching
inputs; no GUI source changes should be necessary.

## Validation before use

Inspect package contents and dependency metadata with rpm -qpl and rpm -qpR.
Confirm the installed payload retains the upstream signature and verify
required runtime libraries, setup and network cleanup in a disposable Fedora
VM. This spec disables RPM post-processing to preserve upstream signed bytes;
review packaging implications before public distribution. No package signing,
repository publishing or automatic download is implemented.

The draft systemd unit is intentionally NOT installed by this RPM. No
privileged service activation or configuration changes occur. Before replacing
a core on a running system, explicitly stop the VPN in a controlled maintenance
window, confirm it has stopped, preserve the root-only configuration and
retain the previous trusted RPM. Do not enable unattended upgrades until
service coordination and rollback have been validated. The current recipe
does not enforce this transaction precondition.
