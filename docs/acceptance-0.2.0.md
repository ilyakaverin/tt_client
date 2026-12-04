# 0.2.0 — routing and DNS

Source: official TrustTunnelClient v1.3.0 trusttunnel/README.md and
trusttunnel/src/config.cpp. General routes all except exclusions;
selective routes only exclusions. The exclusions array has opposite
meaning in the two modes. TUN included/excluded CIDRs are separate
from core domain/IP matching. No geo-IP dataset or ru preset is
included; a domain suffix is not proof of Russian hosting.

Edit > Routing and DNS offers partial changes to vpn_mode, exclusions,
listener.tun.included_routes/excluded_routes/change_system_dns,
endpoint.dns_upstreams, killswitch_enabled, and
exclusions_tcp_early_ack_enabled. Unchanged fields are omitted; enabling
Replace overwrites a whole list, including deliberate empty lists.
Empty included_routes is rejected in this desktop editor because the
core uses it to disable route management. Other list fields can clear.
The GUI warns about direct traffic, kill switch and LAN exclusions.
No automatic route changes or restarts. Current profile editing is
restricted to stopped service, with existing administrator authorization.
The helper accepts only the explicit patch keys/types and validates
CIDR prefix lengths, token shape and existing TUN listener. It does
not fully validate upstream domain syntax, DNS URLs or route semantics.
The GUI does not yet prefill stored list values. No automatic backup
for edits, existing independent systemd start race remains.
No new dependencies or periodic polling.

## Consolidated Fedora acceptance (deferred until 0.2.0)

Use a separate test profile and retain the working config; don't delete
the working profile. Back up the private config through normal admin
tools before exercising mutation operations. No credentials in screenshots.
- Upgrade GUI RPM with official core installed; launch from GNOME.
- Check disconnect/connect without password and profile label.
- Create a profile manually and via a static tt://; verify visible link,
  masked password, invalid link and incomplete form rejected. Check save
  without system password for active local wheel. No arbitrary TOML picker.
- Verify selected config is not overwritten by adding another profile.
- Switch to another profile while stopped, switch back; verify DNS and
  routes retained. Attempt selection while running; expect refusal.
- Rename and edit one endpoint field; verify unchanged values, masked
  new password, cancellation, and rejection while selected service runs.
- Routing: use general with an explicit test exclusion, then selective
  with a known test target. Confirm actual egress using controlled
  destination(s), not service status alone; restore the original mode.
- Verify CIDR route inclusion/exclusion, invalid prefix rejection,
  replace vs keep and clear; do not remove LAN exclusions accidentally.
- Verify endpoint DNS and system DNS, IPv4/IPv6, DNS leaks and kill
  switch during loss/recovery. Use controlled failure conditions.
- Confirm deletion confirmation and selected-running refusal, then delete
  only the test profile. Restart GUI and check persistence.
- Measure idle CPU/RAM with service stopped and running. Use the existing
  diagnostic script if needed; actual live readiness remains unresolved.
- Record observed failures and expected/actual behavior. CI is not a
  substitute for desktop Polkit, SELinux, network or recovery testing.
