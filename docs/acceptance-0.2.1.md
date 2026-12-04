# 0.2.1 acceptance fixes

The original 0.2.0 CI run #42 stopped at rustfmt and did not publish
a GUI RPM. Apply the reported formatting changes before further testing.
The screenshot shows the older Select/Delete-only profile list; the
installed package and running executable have not been inspected.

The footer now shows the actual compiled GUI version (Cargo package
version) beside the installed core package version. This is not a
claim about the executable used by a manually overridden systemd unit.
Select checks fresh systemd state before invoking the helper. Inactive
or failed units proceed directly, without a confirmation dialog.
Running, starting, stopping or busy units get a close-only GTK window;
unknown states fail closed. The helper still checks service state again,
and selection retains its existing admin authentication. No automatic
stop or reconnect, no design overhaul, no additional dependencies.

All previously implemented Edit, Rename and Routing and DNS controls
remain. Test with the exact new GUI RPM after quitting the old GUI.
Local desktop acceptance remains pending.
