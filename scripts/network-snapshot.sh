#!/usr/bin/env bash
# Read-only Linux network snapshot. Run as the regular desktop user.
set -euo pipefail
umask 077

if [[ $# -ne 1 ]]; then
    printf 'Usage: bash %s OUTPUT_DIRECTORY\n' "$0" >&2
    exit 2
fi

# Refuse to overwrite previous evidence.
out=$1
mkdir -m 700 -- "$out"

capture() {
    local name=$1
    shift
    if command -v "$1" >/dev/null 2>&1; then
        if "$@" >"$out/$name.txt" 2>"$out/$name.stderr"; then
            printf '%s: ok\n' "$name"
        else
            printf '%s: unavailable or failed; inspect stderr locally\n' "$name" >&2
        fi
    else
        printf '%s: command not installed\n' "$name" >&2
    fi
}

capture os cat /etc/os-release
capture links ip -o link show
capture addresses ip -o address show
capture routes-v4 ip -4 route show table all
capture routes-v6 ip -6 route show table all
capture rules-v4 ip -4 rule show
capture rules-v6 ip -6 rule show
capture dns resolvectl status
capture resolv-conf-target readlink -f /etc/resolv.conf
capture resolv-conf cat /etc/resolv.conf

printf 'Snapshot saved locally in %s. It may contain private network information.\n' "$out"
