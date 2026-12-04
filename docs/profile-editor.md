# Profile editor (0.1.4)

The gear opens a native modal profile editor. Manual fields and pasted
tt:// static deep-links use the same model. The official upstream codec
is pinned to a46f5d35646b18e00f131d16e2bc44f253be9273 (the tag used by
TrustTunnelClient v1.3.0). Subscription URLs are explicitly rejected.
The link is decoded locally, never passed as a process argument, fetched
over the network or logged. Credentials and links are masked. Optional
endpoint fields, certificate and TLS profile are retained on decode.
Users must review the profile before saving. The TOML picker is removed.
TOML remains an internal serialized format; the helper still validates it.

Save requires explicit administrator authentication. The helper uses a
root-generated UUID and creates a separate root-owned 0600 configuration
in /etc/trusttunnel/profiles (0700). On a clean installation the first
saved profile also provisions client.toml with no-clobber semantics.
Existing client.toml is never replaced. No service restart or automatic
connection occurs. The two files are independent copies. If first
connection setup fails after profile creation, the GUI reports partial
success. Directory sync failures may leave a file published despite an
error. Profile listing, selection, editing, deletion, backup, migration
of existing configuration and OS tt:// handler registration are not
implemented in this iteration. Paste a link into the editor instead.

New profiles deliberately use the upstream TUN wizard defaults: general
routing, kill switch enabled, system DNS enabled, standard LAN excluded
routes, no custom domain exclusions. Existing manual split routes are
not changed. Deep-links describe endpoints, not desktop routing policies.
The next profile-management stage must expose routing settings before
replacing existing configurations. No direct link import or network
probe is performed. Certificate verification is enabled by default;
if a link explicitly disables it, the UI warns and exposes the flag.

The temporary Check connection UI is removed after the successful
journal access experiment; the diagnostic script remains available.
Live readiness is still unverified. Tests cover generated configuration,
credentials escaping and static link decoding. Real Fedora GTK,
Polkit, profile persistence and first activation require testing.
See docs/config-import.md for historical helper security design.
