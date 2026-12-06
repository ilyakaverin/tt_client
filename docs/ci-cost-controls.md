# CI cost controls

Fedora build and Core RPM now have separate path filters. Changes to
application sources, GUI packaging, the Cargo manifest/lockfile, Rust
configuration or the GUI workflow trigger the GUI build. Core spec or
core workflow changes trigger Core RPM. Documentation-only changes do
not trigger builds. Both workflows retain manual dispatch. Core manual
runs with explicit version/asset/digest inputs are kept independent.

Concurrency cancels superseded runs for the same workflow and ref
(except distinct manual core runs). The GUI still checks formatting,
Clippy with warnings as errors, all tests, release build, RPM checks
and publishes the same seven-day artifacts. Formatting runs before
dependency resolution/cache work.

Cargo downloads use actions/cache with a manifest/lockfile hash and
Fedora/architecture namespace. Only registry index/archive and git
database paths are cached. No entire Cargo home, credentials, target/
or compiled privileged binaries are cached. On cache misses Cargo
can download dependencies normally; this first optimized run warms
the cache. Build products are deliberately excluded to limit storage,
avoid cross-toolchain native build reuse and retain fresh compilation.
Cargo.lock is committed. Build, lint and test use `--locked`.

The Fedora CI jobs for 0.2.16, 0.2.17 and 0.2.18 restored about 7 MB
of Cargo downloads. Their log spans were 3m22s, 3m05s and 3m35s.
There was no comparable cold run, so these runs cannot quantify the
time saved. The 0.2.18 artifacts show a seven-day expiry, while public
release assets are separate from CI artifacts.

The GUI build and public release workflow now use Node 24 versions
of their GitHub actions. The core workflow still uses its existing
versions and can be migrated with the next planned core build.
Update action and dependency versions in focused reviewed changes.
Keep the Cargo lockfile and the bundled license notices aligned.

The GitHub repository settings and billing limits are not changed.
Check actual runner time and cache size before further tuning.
Existing historical artifacts/runs are not deleted. A workflow change
itself triggers its corresponding build once.
