mod core_package;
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

    let core_status = Label::new(Some("Checking installed core package…"));
    core_status.set_wrap(true);
    core_status.set_margin_start(16);
    core_status.set_margin_end(16);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_valign(gtk::Align::Center);
    content.append(&status);
    content.append(&core_status);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("TrustTunnel")
        .default_width(360)
        .default_height(480)
        .child(&content)
        .build();

    let weak_status = status.downgrade();
    let monitor = gtk::glib::MainContext::default().spawn_local(async move {
        systemd::monitor(move |result| {
            let message = match result {
                Ok(Some(state)) => format!("Service: {state}"),
                Ok(None) => "Service not reported by systemd".to_owned(),
                Err(_) => "Unable to monitor service state".to_owned(),
            };
            if let Some(status) = weak_status.upgrade() {
                status.set_label(&message);
            }
        })
        .await;
    });

    let weak_core_status = core_status.downgrade();
    let core_query = gtk::glib::MainContext::default().spawn_local(async move {
        let message = match core_package::installed_version().await {
            Ok(version) => format!("Installed core RPM: {version}"),
            Err(_) => "Core RPM version unavailable".to_owned(),
        };
        if let Some(label) = weak_core_status.upgrade() {
            label.set_label(&message);
        }
    });

    window.connect_close_request(move |_| {
        core_query.abort();
        monitor.abort();
        gtk::glib::Propagation::Proceed
    });

    window.present();
}
