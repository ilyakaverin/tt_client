# 0.2.2 acceptance fixes

The stopped-service guard previously required Job=0; upstream systemctl
v260 src/systemctl/systemctl-show.c prints an empty value for a zero job
ID. Accept either Job= or Job=0 with inactive/failed state; reject
active/queued units and fail closed for missing or malformed properties.
Tests cover the observed output formats. The GUI precheck and privileged
recheck remain; independent systemd calls still have a race.

Edit reads a narrow authorized snapshot of persisted endpoint and routing
fields. The helper never exports the stored VPN password or client
authentication key. The password input is blank with a keep-existing
placeholder. The separate Rename button is removed; name is editable in
the same patch as other fields. The existing legacy rename helper is
retained for compatibility, not exposed by the GUI. Read and edit require
admin authentication; the new-profile save rule is unchanged. Only
explicitly changed values are patched; absent stored settings are not
invented. List changes require Replace. Saving current profile requires
stopping it. No new dependencies, no migration, no automatic reconnect.
CI and live Fedora acceptance remain necessary. An authenticated read is
intentional because profile settings may include private DNS endpoints.
