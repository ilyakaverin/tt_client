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

The proposed Polkit rule grants only start and stop of the exact unit to
members of the administrator-managed trusttunnel group in active local
sessions. Other requests are left to existing policy, not globally denied.
It grants permission to qualifying users/processes, not only this GUI.

Neither the rule nor the service is installed automatically. Before any
manual test, verify there is no conflict with a pre-existing service or
group of the same name, inspect the effective unit and all drop-ins, and
ensure executable, runtime files, configuration, unit and their parent
directories are root-owned and not writable by ordinary users. Verify
the core and its config in an isolated Fedora VM first. Do not grant
membership until the service is trusted. The proposed rule requires a
root-owned file in the system Polkit rules directory; membership changes
may require a fresh login. No automatic credential provisioning is included.

Test with a harmless dedicated test unit in a disposable VM before VPN
testing: authorized active local group member start/stop without a
password; non-member and inactive/remote sessions do not obtain this
grant; restart, enable, arbitrary other units and daemon-reload do not
obtain this grant. Verify authorization failures, concurrent requests,
failed service startup and external service changes. Remove the test
policy and group when no longer needed.

References:
- https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.systemd1.html
- https://www.freedesktop.org/software/polkit/docs/latest/polkit.8.html
