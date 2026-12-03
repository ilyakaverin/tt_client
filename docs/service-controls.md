# Service controls and authorization

The development UI exposes one primary Connect/Disconnect/Retry button.
A pure Rust state model maps load/active state and queued job metadata to
available actions. Unknown or transitional states disable the action.
The running service is explicitly labeled as VPN unverified. The Rust layer
sends StartUnit/StopUnit for the fixed trusttunnel.service name, with job
mode fail and no interactive authorization flag. The button follows observed
unit state and remains disabled until a matching JobRemoved signal or
an error/timeout, followed by a fresh unit state query. The subscription is
installed before submitting StartUnit/StopUnit. Only a matching job path
with result done is a successful job. The one-shot 60-second timeout
does not cancel the systemd job; the fresh state may still be transitional.
No automatic retry or periodic polling is used. An error or timeout
does not prove that no job ran. Successful job completion is not proof of
tunnel readiness. Closing the window does not cancel a submitted systemd
job or stop the VPN. Actual D-Bus signal ordering and timeout recovery
still require integration tests on Fedora. The shared system bus monitor
must remain subscribed; automatic reconnection is not implemented.

The revised default Fedora Polkit rule grants only start and stop of the exact
unit to existing wheel members in active local sessions. Other requests
fall through to normal system policy. It grants permission to qualifying
users/processes, not only this GUI. No custom group, automatic membership
change or fresh login is required for existing wheel members.

Neither rule nor service is installed automatically yet. Before a manual
test, inspect the effective unit and drop-ins and ensure executable, runtime
files, configuration, unit and parent directories are root-owned and not
writable by ordinary users. Do not overwrite unrelated administrator rules.
No automatic credential provisioning is included.

Test on a disposable Fedora desktop: an active local wheel member receives
the grant for start/stop only; non-wheel, inactive and remote subjects do
not receive this grant. Other units, restart, enable and daemon-reload must
not receive it. Existing system policy may still authorize an administrator
separately. Verify authorization failures, concurrent requests, service
startup failures, external changes, shutdown cleanup and idle CPU.
The policy fixture has not yet been validated against a live Polkit authority.
See ADR 0004 for terminal-free installation acceptance criteria.

References:
- https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.systemd1.html
- https://www.freedesktop.org/software/polkit/docs/latest/polkit.8.html
