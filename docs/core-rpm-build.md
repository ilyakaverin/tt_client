# First core RPM: reviewed upstream release

Selected stable TrustTunnelClient v1.3.0, published 2026-11-19.
This is the first packaging candidate, not a certified runtime-compatible release.

- Upstream: https://github.com/TrustTunnel/TrustTunnelClient/releases/tag/v1.3.0
- Asset: trusttunnel_client-v1.3.0-linux-x86_64.tar.gz
- SHA-256: 99e764bb2c080f7a60c441b51ad75fa7ec00e6c8a80afe36030af37201ba32f7
- Original archive size: 4258580 bytes
- Release metadata: https://api.github.com/repos/TrustTunnel/TrustTunnelClient/releases/tags/v1.3.0
- Publisher primary key: 28645AC9776EC4C00BCE2AFC0FE641E7235E2EC6
- Verification instructions: https://github.com/TrustTunnel/TrustTunnel/blob/master/VERIFY_RELEASES.md

The reviewed pin is explicit in core-rpm.yml. Pushes touching packaging
or this workflow on main build the RPM; pull requests only check the spec.
Manual workflow runs accept an explicitly reviewed version, asset and digest.
No automatic upstream update is selected. The workflow checks the release
metadata and archive digest, validates the archive layout, and verifies the
publisher's executable signature and architecture before packaging. It
does not execute the upstream VPN. A mismatch fails closed; inspect any
unexpected archive files before changing the allowlist.

The RPM owns the original executable and detached signature, plus license
and provenance. It does not ship credentials, configuration, systemd or
Polkit files, or start a service. The resulting CI artifact is experimental
and not a signed RPM repository. The verified upstream executable signature
does not constitute a signature over our RPM.

After a successful package build, inspect the RPM metadata and payload
before any local DNF installation. Verify that the actual packaged CLI
supports its documented options, then separately review and install the
dedicated unit and narrow Polkit policy. Do not run the VPN with an
unreviewed configuration. Runtime and service compatibility, SELinux,
routing/DNS cleanup and installed/active idle CPU remain untested.

Initial target: Fedora 44 x86_64. ARM packaging is not tested.
