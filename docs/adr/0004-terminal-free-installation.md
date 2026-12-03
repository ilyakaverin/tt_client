# ADR 0004: Terminal-free desktop installation

Status: Accepted product requirement (2026-12-03); implementation pending.

A supported Fedora desktop user must be able to install the application
through a trusted graphical package manager, open it from the application
menu, import/configure a VPN connection in the GUI, and connect/disconnect
without opening a terminal. The normal installation flow targets an existing
Fedora administrator (wheel member). Initial package installation and
privileged configuration import may require explicit administrator
authentication; routine start/stop must not.

The GUI and official core are separately versioned RPMs. A supported signed
package source must supply compatible dependencies so installing the GUI
also installs the core. A local GUI RPM alone cannot satisfy this promise
until its core dependency is available through the configured package source
or a supported graphical installation bundle.

Packaging must install the dedicated service, narrow Polkit policy,
desktop entry and icon, and create protected configuration storage. No
automatic user-group changes, logout, reboot, VPN start or enable-at-boot.
Never silently replace an existing upstream installation or administrator
override. No credentials in RPMs. A GUI import flow must provision root-owned
configuration through an explicitly authorized restricted mechanism; no
root GUI, arbitrary shell execution, or user-writable root configuration.
A separately designed multi-user authorization flow remains pending.

Acceptance criteria on a clean Fedora 44 desktop:
- Install through a supported graphical package manager with ordinary
  administrator authorization, without terminal steps.
- Launch through GNOME/KDE application menu as the desktop user.
- Import a configuration without exposing credentials or overwriting
  existing configuration without consent.
- Start/stop via the single button without repeated password prompts or
  a new login session for an existing wheel member.
- Verify routes, DNS, actual tunnel readiness, shutdown and idle resources.
- Verify restricted authorization for non-wheel and remote/inactive sessions.
- Reopen the GUI and upgrade the core independently without losing config.

Current manual setup is development testing only. Package ownership,
signed repository/distribution, GUI import, multi-user behavior and end-to-end
acceptance remain to be implemented and verified.
