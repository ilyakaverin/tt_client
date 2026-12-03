# Project instructions

- Target Fedora with native GTK4 using Rust and gtk-rs. No WebView, Tauri, Electron, or additional GUI frameworks.
- Prioritize low idle CPU, low memory consumption, and minimal additional dependencies. Justify new dependencies; prefer std and GTK/GLib/GIO where practical.
- Keep the UI unprivileged. Do not run the GUI as root or modify host networking without explicit design approval.
- The official TrustTunnel client is the intended VPN core; integration design and features are not decided yet. Do not implement speculative functionality.
- Keep changes small and focused. Check formatting, compilation and linting (`cargo fmt --check`, `cargo check`, `cargo clippy --all-targets -- -D warnings`) when tooling is available. Report any checks that cannot be run.
- Commit Cargo.lock after dependency resolution. Never commit VPN credentials, configuration secrets, or generated build output.
