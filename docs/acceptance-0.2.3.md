# 0.2.3 mobile-aligned profile editing

Reference: TrustTunnelFlutterClient v1.3.0 server_details_form.dart;
TrustTunnelClient v1.3.0 config.cpp. The existing editor now displays
server name, address(es), certificate domain, username, password
replacement, routing selection, DNS, and Advanced: HTTP/2/QUIC/Auto,
TLS fingerprint, SNI, conditional TLS authentication, PEM import and
IPv6. Auto and multiple addresses retain Linux core compatibility.
Passwords and TLS authentication values are not returned by the read
helper; the stored authentication mode and certificate presence are
shown. New password can be revealed. Optional TLS fields preserve
existing values unless changed; clearing auth is explicit. PEM is
read by the unprivileged GUI from a chosen local file, capped at 64 KiB;
the helper accepts only inline certificate-shaped text, not paths.
PEM validation is structural, not cryptographic. Existing skip
verification and anti-DPI values are unchanged. New-profile creation
and deep-link form are unchanged in this step.

Routing is an independent modal editor using fresh stored settings.
The routing selector offers current rules or a default that clears
domain/IP exclusions and selects general mode, preserving TUN CIDRs.
Reusable named routing profiles are not implemented yet. Linux
specific options stay in Routing rules; no silent migration.
The editor saves only explicit differences; existing unedited TOML
values are retained, comments may change. No restart on save.
The previous independent systemd start race remains.

The Polkit rule now permits exact argument-bound read/edit/select/delete
actions as well as save/list for active local wheel members. This
delegates system-wide profile management to those users, including
processes they run; not a general root grant. Stored configs remain
root-owned 0600, directories 0700. The helper still validates IDs,
paths, types, patch size and stopped-service conditions. No raw config
or stored password/key export. Non-wheel behavior follows existing
admin authentication policy. This is not a full upstream core audit.
Check actual Polkit matching and non-wheel denial/cancellation on Fedora.

No new dependencies. Tests cover TLS field rejection, presence metadata
and preservation. CI and desktop tests remain required.
