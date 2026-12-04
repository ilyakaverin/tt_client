# 0.2.5 creation form alignment

New VPN profile now follows the same mobile-oriented field order and
labels as Edit server. Static tt:// decoding stays local and the link
stays visible. Password is masked by default and can be revealed.
DNS accepts newline-separated entries as well as commas. The protocol
and fingerprint labels map to the existing core values. Authentication
type controls which field is shown; legacy links containing both values
display both and retain both unless the type changes. A subsequent
import refreshes visibility even if the selected type did not change.
The existing imported skip-verification and anti-DPI settings are
shown only when needed and not silently discarded. The default routing
label accurately reflects the generated fixed TUN configuration;
custom rules can still be edited after save. Named reusable routing
profiles remain a separate task.

Both editors use the same bounded local PEM file reader; no new
dependency or privileged arbitrary file read. The save helper,
configuration format and existing profiles are unchanged.
No need to reinstall the core. Test manual create, valid and invalid
tt:// links, repeated import, advanced fields, passwordless save,
and selecting the new profile. PEM testing is optional per user.
CI and Fedora desktop acceptance still required.
