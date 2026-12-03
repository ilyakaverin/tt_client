# Idle CPU regression (2026-12-03)

On Fedora/Wayland the first GUI build measured 382 KiB executable, RSS
89332 KiB, PSS 20409 KiB, private memory 14704 KiB, and 11 threads.
After startup, five two-second CPU samples were 57.9, 58.4, 48.0, 44.9
and 45.4 percent of one CPU. No VPN service was installed.

Suspected feedback loop: ListUnitsByNames loads named units even if absent;
systemd garbage-collects unused unit objects, emitting UnitNew/UnitRemoved.
Our monitor responds with another query. Replace the loading query with
ListUnitsByPatterns, then ListUnitFilesByPatterns for unloaded units.
Neither query should load a unit. A unit file on disk is not proof of
valid configuration. Recheck on manager reload and unit-file changes.

Validation: repeat idle top sampling with the service absent, installed but
inactive, and running in a disposable test environment. Verify state
transitions and absence of repeated D-Bus requests in idle. Target near-zero
idle CPU; no periodic polling. Root cause and improvement remain hypotheses
until verified with runtime measurements.

References:
- https://www.freedesktop.org/software/systemd/man/latest/systemd.unit.html
- https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.systemd1.html
