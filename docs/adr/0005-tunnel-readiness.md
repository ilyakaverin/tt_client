# ADR 0005: Do not equate service state with tunnel readiness

Status: Investigation 2026-12-04; revised 2026-12-21, see
[Connected from core reports](#connected-from-core-reports-2026-12-21).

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

## Isolated Fedora evidence and integration requirements

The Fedora namespace test with client v1.3.0 and endpoint v1.3.1 observed
successful tunneled IPv4 and IPv6 traffic before stopping the test endpoint.
After the stop, the client process stayed alive, tunneled requests failed,
and the same invocation logged recovery attempts after its earlier
success message. This establishes that process lifetime and past success
are insufficient to maintain a Connected status.

The latest published Linux CLI reviewed is v1.3.0. The proposed Linux D-Bus
adapter was closed without merging in [upstream PR #94](https://github.com/TrustTunnel/TrustTunnelClient/pull/94).
Revisit when a supported upstream release exposes both the current state
on launch and state change events for the running instance. Verify loss,
recovery, instance replacement while the GUI is open, and GUI reopen during
each state. Clear previous readiness when the instance or state source
disappears. A route-aware on-demand probe can diagnose a specific path but
cannot establish that every route or DNS request is correctly tunneled.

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

## Connected from core reports (2026-12-21)

The maintainer decided that the main window must not mark a profile as
connected merely because the unit is active, and must derive the status
from indirect signs while the core has no state API. Decision:

- While the unit is active and the window is open, the GUI follows the
  journal of the current invocation with one `journalctl --follow`
  process. Matches use the trusted `_SYSTEMD_UNIT`,
  `_SYSTEMD_INVOCATION_ID` and main `_PID` fields, read from systemd
  D-Bus properties, and `--grep` keeps only the two state messages.
  There is no timer or polling; leaving the active state stops it.
- The selected profile is Connected (blue row) only after `Successfully
  connected to endpoint` in that invocation. `Waiting recovery` shows
  Reconnecting. No report yet shows Connecting. A journal the user
  cannot read, or a reader that ends, shows Connection not confirmed
  and never Connected. A new invocation starts from Connecting.
- A fatal loss stops the core, so systemd reports the unit stopped.

Known gaps with core 1.3.0: CONNECTING, RECOVERING and
WAITING_FOR_NETWORK are silent, so after a network loss Connected can
persist until the core logs recovery. The message is the core's own
claim, not a check of routes, DNS or egress. Journal access relies on
the distribution's read access for wheel and adm; no permission is
added. Replace this with a structured upstream state source when one
is released, keeping the integration requirements above.
