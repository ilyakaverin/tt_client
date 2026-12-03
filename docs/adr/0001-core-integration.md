# ADR 0001: TrustTunnel core integration

Status: Proposed (2026-12-03)

## Context

The Fedora desktop application uses Rust and GTK4. Minimize idle CPU, memory, additional dependencies, and privileged code. The official TrustTunnel CLI is a C++ application that consumes TOML settings and supports TUN and SOCKS listeners. Linux TUN setup requires elevated network permissions. Upstream also exposes a C API, including Linux tunnel wrappers.

## Proposed decision

Use the upstream CLI as a separate process managed by a dedicated systemd system unit. The GUI remains unprivileged and uses asynchronous GIO D-Bus calls to systemd; Polkit authorization must be limited to the specific unit and approved operations. Prefer existing platform facilities over another daemon or Rust runtime.

Do not link the C++ core or introduce FFI bindings at this stage. Do not implement a custom daemon unless validated requirements make it necessary.

## Security boundaries

- The privileged executable, unit, configuration and their parent directories must be root-owned and not writable by unprivileged users.
- Use fixed absolute executable and config paths; never pass arbitrary commands or user-controlled paths to a privileged process.
- Do not grant unrestricted systemd unit management, passwordless sudo, or run the GUI as root.
- Configuration provisioning is a separate unresolved design problem. No secrets on command lines, in logs, or in Git. Restrict credential-bearing files to authorized readers.
- The initial experiment uses an administrator-provisioned config, not automatic privileged writes.
- Preserve upstream TLS certificate verification.

## Alternatives

- Direct C API/FFI: richer typed state and callbacks, but native build/ABI/lifetime complexity and a separate privilege boundary are still needed.
- Custom daemon wrapping CLI: enables a narrow IPC contract and config management, at the cost of another process and maintenance.
- systemd CLI subprocesses: useful for manual investigation, but prefer GIO D-Bus for asynchronous operations and event subscriptions.

## Validation required before implementation

1. Select and verify an upstream release and its Linux executable dependencies. Do not silently download or execute latest builds.
2. Inspect actual CLI exit codes, termination behavior, state/log output, and cleanup of TUN, routes and DNS. Validate on Fedora, including interrupted startup and abnormal exit.
3. Distinguish unit active state from actual tunnel readiness; do not claim connection success solely from systemd state.
4. Verify narrowly scoped Polkit authorization, including denied/cancelled requests and other local users; do not install a permissive policy.
5. Decide secure configuration provisioning and persistence separately. Determine runtime ownership, whether VPN survives GUI exit, and packaging paths.
6. Measure release GUI resource usage and confirm no unnecessary polling or new dependencies.

This ADR is a proposal, not an implemented VPN or approved security policy. Feature scope remains deferred.

## Sources

- https://github.com/TrustTunnel/TrustTunnelClient
- https://github.com/TrustTunnel/TrustTunnelClient/blob/master/trusttunnel/README.md
- https://github.com/TrustTunnel/TrustTunnelClient/blob/master/CHANGELOG.md
- https://github.com/TrustTunnel/TrustTunnelClient/releases
