# ADR 0003: Independently upgradable TrustTunnel core

Status: Proposed implementation; independent core upgrades are a requirement (2026-12-03)

## Context

Upstream TrustTunnelClient publishes prebuilt Linux release packages. Its installer normally replaces the files in the installation directory and advises stopping the client first. CLI options, configuration fields, and supporting files can change between releases. The GTK4 application must not be rebuilt for each compatible core release.

## Proposed packaging

- Distribute two independently versioned RPMs: trusttunnel-gui and trusttunnel-core.
- Package an explicitly selected upstream release and matching architecture, including any required supporting files. Do not embed the executable in the GUI binary or fetch an unpinned latest release during application startup.
- Use a stable root-owned executable path (proposed /usr/libexec/trusttunnel/trusttunnel_client), a stable dedicated systemd unit, and separately managed root-owned configuration under /etc/trusttunnel/. Do not overwrite an existing upstream installation.
- The core package owns the privileged runtime files; configuration and credentials must survive upgrades and must not be included in distributable packages.
- Provide a signed RPM repository when distribution is ready. Verify upstream artifact provenance and integrity before packaging; use publisher-provided signatures or trusted published digests where available. Record the source release, exact artifact, digest and architecture. Do not imply that a locally calculated checksum authenticates upstream.
- Use DNF for package transactions; do not implement a privileged self-updater or run remote installer scripts from the GUI.

## Upgrade experience

Routine VPN start/stop remains passwordless for authorized users per ADR 0002. Installing or replacing privileged software requires separate administrator authorization.

Target: a normal DNF upgrade of trusttunnel-core, without rebuilding or reinstalling the GUI. A future optional GUI action may delegate to a trusted system package manager after explicit user consent; no arbitrary root command execution or write permission for the desktop user.

Download and validate before interrupting the tunnel. Coordinate package activation with the service: stop the old process gracefully before replacing its files; do not start a previously stopped service. For a previously running service, restart only after explicit consent to interruption and after compatibility and configuration checks. Account for a possible direct-traffic exposure during downtime; do not claim seamless or leak-free upgrades until validated. Do not silently stop the VPN during a background update. The precise RPM transaction/service coordination remains to be designed and tested.

## Compatibility and rollback

- Track installed package version and tested CLI/config compatibility separately from GUI version. Maintain a compatibility matrix based on validated releases; fail clearly for unsupported versions.
- Test new versions against the supported Fedora release and architecture: startup, TLS, config handling, graceful shutdown, routing/DNS cleanup and actual tunnel readiness. An active systemd unit is not sufficient evidence.
- Stable releases by default; prereleases only by deliberate opt-in.
- Preserve previous signed core RPMs and secure configuration backups before incompatible migrations. Use DNF downgrade or installation of the retained previous RPM for rollback, coordinating service state and restoring the matching configuration if needed. DNF does not automatically roll back a failed VPN connection; define and test the recovery workflow before claiming automatic rollback.
- Never expose credentials in logs or backups readable by unauthorized users.

## Scope

This decision does not implement packaging, a release monitor, an update UI, a Polkit rule, or an automatic rollback mechanism. Exact paths, package ownership and service transaction behavior are provisional. No upstream core version has been selected for the initial release yet.

## References

- https://github.com/TrustTunnel/TrustTunnelClient/releases
- https://github.com/TrustTunnel/TrustTunnelClient/blob/master/CHANGELOG.md
- https://github.com/TrustTunnel/TrustTunnel#updating-the-client
