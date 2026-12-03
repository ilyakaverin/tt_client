# Experimental GUI RPM (Fedora 44 x86_64)

Fedora CI builds a private-development RPM from its tested release executable.
The original tar.gz artifact remains available. The package name is
trusttunnel-gui, version 0.1.0, release 1.fc44. It requires the separate
trusttunnel-core >= 1.3.0 RPM and GTK4, rpm, systemd and Polkit. This is
a dependency floor, not certification of future core releases.

The package owns /usr/bin/trusttunnel-gui, an application desktop entry
and provisional SVG launcher icon, the vendor systemd unit under
/usr/lib/systemd/system and vendor Polkit rule under /usr/share/polkit-1/rules.d.
The configuration directory /etc/trusttunnel has mode 0700 and is owned
by root. No client.toml or secrets are included. No installation/upgrade
script starts, stops, restarts or enables the VPN. Fedora systemd file
triggers reload the manager. Final removal may stop/disable the packaged
service; a manual unit at /etc/systemd/system/trusttunnel.service is left
alone. Existing configuration is not deleted by a script.

Existing manual development installations under /etc remain untouched.
The manual unit takes precedence over the vendor unit. Polkit evaluates
both rules in lexical order (same basename: /etc first); do not assume
that a manual rule is automatically replaced or disables the vendor grant.
Review/remove duplicate manual files only with administrator consent.
Do not use this experimental build with unrelated same-name services
or policies. Clean installation, upgrade, removal and policy behavior
must be tested in a disposable Fedora desktop before public distribution.

On a machine with the verified core RPM already installed, download the
experimental-gui-rpm-x86_64 CI artifact, extract the ZIP and inspect the
RPM checksum from CI. Install the RPM using DNF or a supported graphical
package manager. Launch TrustTunnel from the app menu. The configuration
must already exist for the current development client to connect.

A fresh user still needs a trusted package source containing both RPMs
and a GUI configuration import mechanism. Neither is implemented yet.
The GUI RPM is unsigned and the repository has no declared distribution
license; LicenseRef-Not-Declared is a private development placeholder,
not an open-source license grant. The launcher icon is provisional.
No GUI Rust or CSS changes were made.

References:
- https://fedoraproject.org/wiki/Changes/systemd_file_triggers
- https://www.freedesktop.org/software/polkit/docs/latest/polkit.8.html
