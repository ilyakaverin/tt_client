mod systemd;

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Label};

const APP_ID: &str = "io.github.ilyakaverin.TrustTunnelGui";

fn main() -> gtk::glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run()
}

fn build_ui(app: &Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }

    let status = Label::new(Some("Checking systemd service…"));
    status.set_wrap(true);
    status.set_margin_start(16);
    status.set_margin_end(16);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("TrustTunnel")
        .default_width(360)
        .default_height(480)
        .child(&status)
        .build();

    let weak_status = status.downgrade();
    gtk::glib::MainContext::default().spawn_local(async move {
        let message = match systemd::read_status().await {
            Ok(Some(state)) => format!("Service: {state}"),
            Ok(None) => "Service not reported by systemd".to_owned(),
            Err(_) => "Unable to read service state".to_owned(),
        };
        if let Some(status) = weak_status.upgrade() {
            status.set_label(&message);
        }
    });

    window.present();
}
