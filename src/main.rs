mod core_package;
mod systemd;

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Button, Label};

const APP_ID: &str = "io.github.ilyakaverin.TrustTunnelGui";

#[derive(Default)]
struct Controls {
    available: Cell<(bool, bool)>,
    pending: Cell<bool>,
}

impl Controls {
    fn apply(&self, start: &Button, stop: &Button) {
        let (can_start, can_stop) = self.available.get();
        start.set_sensitive(can_start && !self.pending.get());
        stop.set_sensitive(can_stop && !self.pending.get());
    }
}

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

    let core_status = Label::new(Some("Checking installed core package…"));
    core_status.set_wrap(true);

    let feedback = Label::new(None);
    feedback.set_wrap(true);

    let start = Button::with_label("Start service");
    let stop = Button::with_label("Stop service");
    let controls = Rc::new(Controls::default());
    controls.apply(&start, &stop);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_valign(gtk::Align::Center);
    content.set_margin_start(16);
    content.set_margin_end(16);
    content.append(&status);
    content.append(&core_status);
    content.append(&start);
    content.append(&stop);
    content.append(&feedback);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("TrustTunnel")
        .default_width(360)
        .default_height(480)
        .child(&content)
        .build();

    for (button, operation) in [
        (&start, systemd::Operation::Start),
        (&stop, systemd::Operation::Stop),
    ] {
        let controls = controls.clone();
        let weak_start = start.downgrade();
        let weak_stop = stop.downgrade();
        let weak_feedback = feedback.downgrade();
        button.connect_clicked(move |_| {
            let allowed = match operation {
                systemd::Operation::Start => controls.available.get().0,
                systemd::Operation::Stop => controls.available.get().1,
            };
            if !allowed || controls.pending.replace(true) {
                return;
            }
            let (Some(start), Some(stop), Some(feedback)) = (
                weak_start.upgrade(),
                weak_stop.upgrade(),
                weak_feedback.upgrade(),
            ) else {
                controls.pending.set(false);
                return;
            };
            controls.apply(&start, &stop);
            feedback.set_label("Requesting systemd operation…");

            let controls = controls.clone();
            let weak_start = weak_start.clone();
            let weak_stop = weak_stop.clone();
            let weak_feedback = weak_feedback.clone();
            gtk::glib::MainContext::default().spawn_local(async move {
                let result = systemd::request(operation).await;
                controls.pending.set(false);
                if let (Some(start), Some(stop), Some(feedback)) = (
                    weak_start.upgrade(),
                    weak_stop.upgrade(),
                    weak_feedback.upgrade(),
                ) {
                    controls.apply(&start, &stop);
                    match result {
                        Ok(()) => {
                            feedback.set_label("Service job accepted; awaiting state changes.")
                        }
                        Err(error) => {
                            feedback.set_label(&format!("Service request failed: {error}"))
                        }
                    }
                }
            });
        });
    }

    let weak_status = status.downgrade();
    let weak_start = start.downgrade();
    let weak_stop = stop.downgrade();
    let monitor = gtk::glib::MainContext::default().spawn_local(async move {
        systemd::monitor(move |result| {
            controls.available.set(systemd::available_controls(
                result.as_ref().ok().and_then(|v| v.as_deref()),
            ));
            if let (Some(start), Some(stop)) = (weak_start.upgrade(), weak_stop.upgrade()) {
                controls.apply(&start, &stop);
            }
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
