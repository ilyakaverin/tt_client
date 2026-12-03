# ADR 0002: Passwordless routine VPN controls

Status: Accepted requirement; revised default policy for Fedora desktop
(2026-12-03). Runtime validation pending.

After one explicit administrator authorization, routine VPN start/stop
must not require a password, including after GUI restart or reboot.

Use a dedicated systemd system service and a narrowly scoped Polkit rule.
For the Fedora desktop default, allow users already in the wheel group
only in active local sessions, only for start/stop of trusttunnel.service.
Do not create a trusttunnel group or add an account to any group as an
installation side effect. No extra logout/login is needed for existing
wheel members. Do not grant access to all local users by default. An
administrator may later explicitly authorize a non-wheel user under a
separately designed multi-user policy; this is not implemented yet.

The VPN changes system-wide networking, so this permission is not limited
to an individual application's traffic or to calls from our GUI.
No grant for restart, arbitrary unit management, daemon-reload, unit file
changes or arbitrary privileged commands. Other requests fall through
to normal system policy. Existing broader rules are not overridden.

The GUI remains unprivileged. The effective service, executable, runtime
files, privileged configuration and their parent directories must be
root-owned and protected from unauthorized modification. Configuration
import must use a separately authorized, narrowly scoped privileged
mechanism, not a general-purpose shell or root GUI.

The release RPM must install the service and default policy automatically
without modifying group membership, enabling the service at boot, starting
it, or overwriting user configuration. Do not silently overwrite locally
administered policy or units. See ADR 0004 for the installation experience.
The current policy file is a development fixture, not yet installed by RPM.
Test authorization and actual VPN start/stop on Fedora before distribution.
