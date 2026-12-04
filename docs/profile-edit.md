# Partial endpoint editing (0.1.9)

Edit in the profile manager opens a native GTK4 window. The initial
editable fields are hostname, addresses, username, password and
upstream protocol. Blank fields and Keep existing are omitted from
the patch. Existing credentials are not read back into the GUI; a
new password is masked. This is a partial update editor, not a full
prefilled endpoint editor. TLS, certificates, DNS and routing values
remain unchanged. Changing the server may require separate TLS
changes; this is disclosed in the editor.

The argument-bound edit action requires administrator authentication.
The helper accepts only a bounded TOML patch with the five allowed
fields and expected types. It validates the original and resulting
client configuration, preserves all other TOML values, and reuses
the fixed-path atomic publication used by rename. No raw config is
returned. Editing the selected profile requires an inactive or failed
service with no queued job; this is checked twice, but independent
systemd callers can still race with publication. No automatic restart
is performed. Comments/formatting may change; there is no automatic
backup for this operation. The previous file remains until atomic
publication; a later sync error may report failure despite publication.
The GUI refreshes inventory on attempted save.

Tests cover unchanged values, invalid patch keys/types, escaped
credentials. Existing credentials and advanced config are preserved
but the validator is structural, not a connectivity or complete
semantic check. Live authorization and desktop interaction remain
pending. No new Rust dependency or background polling.
