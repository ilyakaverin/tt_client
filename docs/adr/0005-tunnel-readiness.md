# ADR 0005: Do not equate service state with tunnel readiness

Status: Investigation / proposed design, 2026-12-04.

The existing systemd D-Bus monitor reports unit/job lifecycle only. Type=exec
does not mean the endpoint is connected. Keep RunningUnverified until a
reliable current-state signal is available. Never classify a successful
StartUnit job, TUN device existence or a public IP response alone as proof
of VPN readiness.

## Reviewed upstream v1.3.0

- https://github.com/TrustTunnel/TrustTunnelClient/blob/v1.3.0/trusttunnel/src/trusttunnel_client.cpp
  get_state_changed_callback: VPN_SS_CONNECTED emits "Successfully connected
  to endpoint" at info level; VPN_SS_WAITING_RECOVERY emits "Waiting
  recovery: to next=..." at info level; VPN_SS_DISCONNECTED stops the CLI
  and may log an error. CONNECTING, RECOVERING and WAITING_FOR_NETWORK
  produce no message in this callback. The Linux CLI has no documented
  machine-readable live state or systemd readiness notification in this
  reviewed entry point. The config can suppress info logging.
- https://github.com/TrustTunnel/TrustTunnelClient/blob/v1.3.0/trusttunnel/src/client.cpp
  vpn_handler forwards VPN_EVENT_STATE_CHANGED to the registered callback.

Consequently journal events are historical endpoint evidence only, not a
complete live state stream. Access may be denied for ordinary users; no
membership changes, privileged journal reader or broad permissions will
be introduced to solve this. Do not silently send network traffic to a
third-party IP service or treat a direct/split route as proof of failure.

## First evidence collection

Run scripts/endpoint-evidence.sh as the ordinary desktop user while the
VPN is connected. It queries only the current boot, unit invocation and
main PID, emits counts and last recognized event without displaying raw
logs, and discards the result if the service snapshot changes. A missing
event can mean restricted journal access, rotation, logging level, or no
matching message; it never proves disconnection. No daemon, polling, or
additional runtime dependency is introduced into the GUI. The script is
development-only, not part of the RPM.

Next: obtain real sanitized evidence on Fedora and compare connected,
waiting/recovering and stopped states. Prefer an upstream structured state
channel or an explicitly designed, route-aware on-demand probe with
clearly scoped claims. A persistent Connected status requires handling
loss/recovery, start/stop races and reopen without stale state. Keep the
signed upstream binary unchanged; do not switch to a custom core or add
a privileged bridge without a separate architecture decision. A network
probe cannot establish that every route or DNS request is correctly tunneled.

## Pending desktop acceptance

Before the next desktop test: remind the user to upgrade to 0.1.2 (if not
already installed), test an invalid .toml and unrelated valid TOML, verify
rejection before authentication, and then select a known working config
to verify that the existing file is not overwritten. The user explicitly
deferred these tests on 2026-12-04. Do not delete the working configuration.
First successful import on a clean Fedora VM and fresh resource measurements
also remain pending. CI #28 passed 24 tests, not these desktop acceptance
checks.

## GUI evidence experiment (0.1.3)

The Check connection button runs a one-shot, asynchronous read of systemd
ActiveState/MainPID/InvocationID, then queries the latest recognized journal
record for that invocation, boot and main PID. A fresh service snapshot
must match before the result is displayed. Each subprocess has a five-second
timeout. The result is explicitly historical and never changes the primary
service state or control action. Raw journal messages and process errors
are not displayed. No external network probe, journal permission changes,
new Rust dependencies, polling or privileged process is introduced.
The GUI adds a temporary diagnostic control, not a final visual design.
Unit tests cover snapshot and event parsing; real journal permissions and
matching on Fedora remain unverified. A matching log event is not proof of
live tunnel readiness. The final structured state source remains open.
