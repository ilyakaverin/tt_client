#!/usr/bin/env bash
# Read-only, sanitized evidence for the current TrustTunnel service invocation.
# Run as the desktop user; do not change journal permissions.
set -euo pipefail
export LC_ALL=C

unit=trusttunnel.service

snapshot() {
    systemctl show "$unit" --property=ActiveState --property=MainPID --property=InvocationID
}

before=$(snapshot)
state=$(sed -n 's/^ActiveState=//p' <<<"$before")
pid=$(sed -n 's/^MainPID=//p' <<<"$before")
invocation=$(sed -n 's/^InvocationID=//p' <<<"$before")
printf 'Service state: %s\n' "$state"
if [[ "$state" != active || ! "$pid" =~ ^[1-9][0-9]*$ || ! "$invocation" =~ ^[0-9a-f]{32}$ || "$invocation" == 00000000000000000000000000000000 ]]; then
    printf 'Endpoint evidence: unavailable (no active invocation)\n'
    exit 0
fi

# Limit to this service, boot, invocation and main process. Never print raw
# records: upstream logs can include credentials, addresses and domains.
if ! evidence=$(journalctl --boot --unit="$unit" --no-pager --quiet --output=cat \
    "_SYSTEMD_INVOCATION_ID=$invocation" "_PID=$pid" 2>/dev/null |
    awk '
        /Successfully connected to endpoint[[:space:]]*$/ { event="connected event"; connected++ }
        /Waiting recovery: to next=/ { event="recovery event"; recovery++ }
        END {
            printf "Last recognized event: %s\n", event ? event : "none observed"
            printf "Connected events: %d\nRecovery events: %d\n", connected, recovery
        }
    '); then
    printf 'Endpoint evidence: journal unavailable\n'
    exit 0
fi

if [[ "$(snapshot)" != "$before" ]]; then
    printf 'Endpoint evidence: service changed during read; retry\n'
    exit 0
fi
printf '%s\n' "$evidence"
printf 'Current tunnel readiness: unverified (historical events are not a live health check)\n'
