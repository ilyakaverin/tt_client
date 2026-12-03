# ADR 0002: Passwordless routine VPN controls

Status: Accepted requirement; authorization design proposed (2026-12-03)

After one explicit administrator authorization, the authorized desktop user
should be able to start and stop the VPN without entering a system password
each time, including after GUI restart or reboot.

Proposed implementation: a dedicated systemd system service, with a narrowly
scoped Polkit rule for members of an administrator-managed group, in an active
local session. Permit only start and stop (and restart if later justified) of
the exact dedicated unit. Do not authorize arbitrary unit management,
daemon-reload, unit file changes, or arbitrary privileged commands.

The GUI must remain unprivileged. The executable, unit, privileged configuration,
and their parent directories must be protected against unauthorized modification.
Membership changes and initial authorization are administrative operations.
Do not automatically grant access to all local users. Group changes may require
a new login session.

No policy or privileged service is installed by this change. Validate that
authorized active local users can control only the intended unit and that
unauthorized users and other operations remain restricted. Secure config
provisioning remains unresolved. The permissions apply to the user, not
exclusively to this GUI.
