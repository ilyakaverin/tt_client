# Core integration: first implementation step

The GUI queries the locally installed trusttunnel-core RPM once on window
activation using GIO Subprocess and an absolute rpm executable path. This
read-only operation needs no network access or privilege escalation.
It does not execute the core, parse its logs, or assume it is compatible.
Missing packages, query errors and ambiguous version results are reported as
unavailable. The displayed version is installed package metadata, not the
version of an already running process. Reopen the application to refresh it.

The packaging/systemd/trusttunnel.service file is a proposed unit only.
It is not installed or enabled by this project. It intentionally does not
restart automatically. It expects the stable package-managed paths from
ADR 0003, with the entire upstream runtime bundle and configuration managed
separately. Validate the foreground process behavior, privileges, SELinux,
shutdown and routing/DNS recovery on Fedora before installing or enabling
this unit. Do not reduce privileges or add sandbox restrictions by guesswork:
determine the actual required access first. No Polkit rule is installed yet.

Upstream release selection, artifact verification, RPM ownership and service
upgrade coordination remain unresolved. The current implementation does not
support detecting an upstream installation in /opt or elsewhere.

References:
- https://github.com/TrustTunnel/TrustTunnelClient/releases
- https://github.com/TrustTunnel/TrustTunnel
- https://rpm.org/docs/latest/man/rpm-queryformat.7.html
