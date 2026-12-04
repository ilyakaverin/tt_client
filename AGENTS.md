# Project instructions

- Target Fedora with native GTK4 using Rust and gtk-rs. No WebView, Tauri, Electron, or additional GUI frameworks.
- Prioritize low idle CPU, low memory consumption, and minimal additional dependencies. Justify new dependencies; prefer std and GTK/GLib/GIO where practical.
- Keep the UI unprivileged. Do not run the GUI as root or modify host networking without explicit design approval.
- Use the official TrustTunnel client as a separately upgradable RPM core. Follow the accepted ADRs and do not implement speculative functionality.
- End-user installation, configuration and routine VPN controls must be possible without a terminal or manual group/session changes. Keep administrator authorization for privileged installation/configuration; routine start/stop follows ADR 0002.
- Keep changes small and focused. Check formatting, compilation and linting (`cargo fmt --check`, `cargo check`, `cargo clippy --all-targets -- -D warnings`) when tooling is available. Report any checks that cannot be run.
- Commit Cargo.lock after dependency resolution. Never commit VPN credentials, configuration secrets, or generated build output.

- In every new-version handoff, provide the current RPM artifact or CI link, exact install and launch commands, and the installed-version check. Distinguish a pending or failed CI run from a downloadable successful build.
