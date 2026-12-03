mod core_package;
mod state;
mod systemd;

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Button, Label};
use state::{Controls, ServiceState};

const APP_ID: &str = "io.github.ilyakaverin.TrustTunnelGui";

fn render(controls: Controls, status: &Label, button: &Button) {
    status.set_label(controls.service.label());
    button.set_label(controls.button_label());
    button.set_sensitive(controls.action().is_some());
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

    let status = Label::new(None);
    status.set_wrap(true);

    let core_status = Label::new(Some("Checking installed core package…"));
    core_status.set_wrap(true);

    let feedback = Label::new(None);
    feedback.set_wrap(true);
    feedback.set_visible(false);

    let button = Button::with_label("Connect");
    let controls = Rc::new(Cell::new(Controls::default()));
    render(controls.get(), &status, &button);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_valign(gtk::Align::Center);
    content.set_margin_start(24);
    content.set_margin_end(24);
    content.append(&status);
    content.append(&button);
    content.append(&core_status);
    content.append(&feedback);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("TrustTunnel")
        .default_width(360)
        .default_height(440)
        .child(&content)
        .build();

    {
        let controls = controls.clone();
        let weak_status = status.downgrade();
        let weak_feedback = feedback.downgrade();
        button.connect_clicked(move |button| {
            let mut current = controls.get();
            let Some(operation) = current.action() else {
                return;
            };
            let (Some(status), Some(feedback)) = (weak_status.upgrade(), weak_feedback.upgrade())
            else {
                return;
            };
            current.pending = Some(operation);
            controls.set(current);
            render(current, &status, button);
            feedback.set_visible(false);

            let controls = controls.clone();
            let weak_status = weak_status.clone();
            let weak_feedback = weak_feedback.clone();
            let weak_button = button.downgrade();
            gtk::glib::MainContext::default().spawn_local(async move {
                let result = systemd::request(operation).await;
                let observed = systemd::current_state().await;
                let mut current = controls.get();
                current.service = observed.unwrap_or(ServiceState::Unavailable);
                current.pending = None;
                controls.set(current);

                if let (Some(status), Some(button), Some(feedback)) = (
                    weak_status.upgrade(),
                    weak_button.upgrade(),
                    weak_feedback.upgrade(),
                ) {
                    render(current, &status, &button);
                    if let Err(error) = result {
                        feedback.set_label(&format!("Service request failed: {error}"));
                        feedback.set_visible(true);
                    }
                }
            });
        });
    }

    let weak_status = status.downgrade();
    let weak_button = button.downgrade();
    let monitor = gtk::glib::MainContext::default().spawn_local(async move {
        systemd::monitor(move |result| {
            let mut current = controls.get();
            current.service = result.unwrap_or(ServiceState::Unavailable);
            controls.set(current);
            if let (Some(status), Some(button)) = (weak_status.upgrade(), weak_button.upgrade()) {
                render(current, &status, &button);
            }
        })
        .await;
    });

    let weak_core_status = core_status.downgrade();
    let core_query = gtk::glib::MainContext::default().spawn_local(async move {
        let message = match core_package::installed_version().await {
            Ok(version) => format!("Core {version}"),
            Err(_) => "Core version unavailable".to_owned(),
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
