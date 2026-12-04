# Profile rename (0.1.8)

The profile manager provides Rename for both current and saved profiles.
The existing mutation helper receives only a profile ID and a bounded
name on stdin; no existing credentials are returned to GTK. The separate
argument-bound rename action retains administrator authentication, unlike
new profile creation, because it rewrites existing system configuration.
The helper validates the fixed path, file owner and permissions and
changes endpoint.name only. Publication uses an atomic replacement and
0600 permissions under the existing mutation lock. No VPN stop, start,
or restart is triggered. The core's endpoint name is display metadata,
not a routing parameter. TOML values outside that field are preserved,
but comments and formatting may change on serialization. The test
compares the resulting parsed document to the original with only the
name changed. Full endpoint editing and split routing remain future work.

No new dependencies. CI and live GTK/Polkit tests are pending.
A sync error after publication can report failure despite a changed
name; the GUI refreshes the list after every attempted rename.
