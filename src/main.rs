use gtk::prelude::*;
use gtk::{Application, ApplicationWindow};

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

    let window = ApplicationWindow::builder()
        .application(app)
        .title("TrustTunnel")
        .default_width(360)
        .default_height(480)
        .build();

    window.present();
}
