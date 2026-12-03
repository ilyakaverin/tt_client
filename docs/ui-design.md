# Main window design

Status: agreed direction; detailed design deferred.

Use native GTK4 and lightweight GTK CSS, without Libadwaita or web runtime.
The main window is inspired by Notion's restrained monochrome style, not a
literal copy. White background, near-black text and a single black primary
button with white text. No decorative imagery, gradients or extra cards.

Main window:
- TrustTunnel title.
- One status label with a small status dot. Do not duplicate Connected /
  Disconnected with VPN is on / off.
- Exactly one primary action, Connect or Disconnect depending on verified
  connection state. Disable or otherwise explicitly handle transitional
  states; an error may offer Retry only when safe.
- Small installed core version label.
- Settings icon.

Provisional dimensions: 360 x 440 logical pixels, 24 px content padding,
44 px primary button height, 6 px corner radius. Use system fonts and
preserve keyboard navigation, focus indication and accessible labels.
Detailed settings, error presentation, themes and other screens remain
to be discussed. Do not claim Connected based solely on systemd ActiveState.

The initial main window is implemented in src/main.rs with GTK CSS embedded
at compile time from src/style.css. The settings icon is disabled until the
settings screen is agreed and implemented. Errors are only shown on demand
when an operation fails. The running service is shown as unverified, with a
neutral/amber indicator, until actual tunnel readiness is implemented.
No green Connected state is fabricated. Visual review, keyboard navigation,
theme interactions and HiDPI behavior still require a Fedora desktop test.
