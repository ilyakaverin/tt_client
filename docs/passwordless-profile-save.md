# Passwordless profile creation (0.1.7)

Saving a new profile is a routine desktop action for active local wheel
members. The fixed helper now requires the explicit save argument.
Polkit selects the save-profile action using exec.path and exec.argv1;
delete and select have their own argument-bound actions and continue to
require administrator authentication. There is no unqualified path
annotation for this helper. Extra or unexpected arguments are rejected.
No general pkexec grant or group membership change is made. The grant
applies to all eligible user processes, not only the GUI.
See https://polkit.pages.freedesktop.org/polkit/pkexec.1.html.

The helper validates and reserializes the new profile itself. Only known
endpoint fields with expected types and the editor's fixed routing/DNS
defaults are accepted by save; arbitrary TOML options are rejected.
The same default generator is shared with the editor. Existing manually
configured profiles are not rewritten on upgrade. Previous save behavior
(no-clobber first configuration, UUID for later profiles, root-owned
0600 files) remains unchanged. The endpoint itself is user-controlled,
including server, certificate, credentials and DNS; this is not a
sandbox for untrusted programs or a full audit of the upstream core.
Selecting and deleting profiles still require authentication.

The deep-link input is visible and stays in the form after decoding,
until the window closes or the user clears it. The VPN password and
authentication-key fields remain masked. Links can carry credentials:
do not include them in screenshots, logs or shared messages.

Tests cover rejection of unexpected configuration fields. Fedora
CI, actual pkexec argument-based action selection, active wheel
authorization, rejection for non-wheel callers without authentication,
and preservation of existing profiles require verification.
No additional Rust dependency or background process.
