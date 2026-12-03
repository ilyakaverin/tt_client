# systemd monitor

The GUI performs read-only calls on the system bus. It explicitly calls
systemd Manager.Subscribe, listens for UnitNew and UnitRemoved for
trusttunnel.service and PropertiesChanged on its canonical unit object
path, and refreshes the service state when a matching signal arrives.
Only one status request is in flight at a time; bursts are coalesced.
There is no timer-based polling. Closing the window aborts the monitor
and drops local signal subscriptions. An outstanding status call can
finish but only holds a weak reference to the UI.

The system bus connection is shared by GIO. The normal application
lifecycle exits when its last window closes. Systemd releases its
subscription when that bus client disconnects. Reconnection after loss
of the bus or a change of systemd's bus owner is not implemented yet.

The label reports service state, not VPN connectivity. No start/stop
calls, service installation, privileges, or network changes are included.

## Manual verification (Fedora)

With an independently installed and configured test unit, open the GUI,
change the unit state from another terminal and confirm that its state
updates without reopening the application. Only use an isolated test
machine or an approved VPN test environment for network-changing tests.
Also verify that an absent unit and denied or unavailable D-Bus access
do not crash the GUI. Check that no periodic status calls occur when
the unit is idle.

References:
- https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.systemd1.html
- https://gtk-rs.org/gtk-rs-core/stable/0.22/docs/gio/struct.DBusConnection.html
