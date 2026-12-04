mod config_bytes;
mod config_import;
mod core_package;
mod endpoint_evidence;
mod state;
mod systemd;

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Button, Label};
use state::{Controls, Operation, ServiceState};

const APP_ID: &str = "io.github.ilyakaverin.TrustTunnelGui";

fn render(controls: Controls, status: &Label, button: &Button) {
    let (label, tone) = match controls.pending {
        Some(Operation::Start) => ("Starting service…", "tt-pending"),
        Some(Operation::Stop) => ("Stopping service…", "tt-pending"),
        None => {
            let tone = match controls.service {
                ServiceState::Starting
                | ServiceState::Stopping
                | ServiceState::Busy
                | ServiceState::RunningUnverified => "tt-pending",
                ServiceState::Failed | ServiceState::Unavailable => "tt-error",
                _ => "tt-neutral",
            };
            (controls.service.label(), tone)
        }
    };
    status.set_label(label);
    if let Some(row) = status.parent() {
        row.set_css_classes(&["tt-status", tone]);
    }
    button.set_label(controls.button_label());
    button.set_sensitive(controls.action().is_some());
}

fn main() -> gtk::glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| {
        if let Some(display) = gtk::gdk::Display::default() {
            let provider = gtk::CssProvider::new();
            provider.load_from_data(include_str!("style.css"));
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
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
    status.set_justify(gtk::Justification::Center);
    status.add_css_class("tt-status-label");

    let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    dot.set_size_request(8, 8);
    dot.set_valign(gtk::Align::Center);
    dot.add_css_class("tt-dot");

    let status_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    status_row.set_halign(gtk::Align::Center);
    status_row.append(&dot);
    status_row.append(&status);

    let core_status = Label::new(Some("Checking core…"));
    core_status.set_ellipsize(gtk::pango::EllipsizeMode::End);
    core_status.set_hexpand(true);
    core_status.set_xalign(0.0);
    core_status.add_css_class("tt-meta");

    let feedback = Label::new(None);
    feedback.set_wrap(true);
    feedback.set_visible(false);
    feedback.add_css_class("tt-feedback");

    let button = Button::with_label("Connect");
    button.add_css_class("tt-primary");
    button.set_size_request(-1, 44);
    let controls = Rc::new(Cell::new(Controls::default()));
    render(controls.get(), &status, &button);

    let center = gtk::Box::new(gtk::Orientation::Vertical, 24);
    center.set_vexpand(true);
    center.set_valign(gtk::Align::Center);
    center.append(&status_row);
    center.append(&button);
    center.append(&feedback);

    let check = Button::with_label("Check connection");
    check.set_halign(gtk::Align::Center);
    check.set_tooltip_text(Some(
        "Inspect the current core invocation (not a live health check)",
    ));
    center.append(&check);

    let settings = Button::from_icon_name("emblem-system-symbolic");
    settings.add_css_class("tt-settings");
    settings.set_tooltip_text(Some("Import configuration (first setup)"));
    settings.set_sensitive(std::path::Path::new(config_import::HELPER).is_file());

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.add_css_class("tt-footer");
    footer.append(&core_status);
    footer.append(&settings);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_margin_start(24);
    content.set_margin_end(24);
    content.set_margin_bottom(16);
    content.append(&center);
    content.append(&footer);

    let title = Label::new(Some("TrustTunnel"));
    title.add_css_class("tt-title");
    let header = gtk::HeaderBar::new();
    header.set_title_widget(Some(&title));

    let window = ApplicationWindow::builder()
        .application(app)
        .title("TrustTunnel")
        .default_width(360)
        .default_height(440)
        .child(&content)
        .build();
    window.add_css_class("tt-window");
    window.set_titlebar(Some(&header));

    let weak_window = window.downgrade();
    check.connect_clicked(move |check| {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        check.set_sensitive(false);
        let weak_check = check.downgrade();
        let weak_window = window.downgrade();
        gtk::glib::MainContext::default().spawn_local(async move {
            let message = endpoint_evidence::check().await;
            if let Some(window) = weak_window.upgrade() {
                gtk::AlertDialog::builder()
                    .message(message)
                    .modal(true)
                    .build()
                    .show(Some(&window));
            }
            if let Some(check) = weak_check.upgrade() {
                check.set_sensitive(true);
            }
        });
    });

    let weak_window = window.downgrade();
    settings.connect_clicked(move |settings| {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        settings.set_sensitive(false);
        let weak_settings = settings.downgrade();
        gtk::glib::MainContext::default().spawn_local(async move {
            config_import::choose_and_import(&window).await;
            if let Some(settings) = weak_settings.upgrade() {
                settings.set_sensitive(true);
            }
        });
    });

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
            label.set_tooltip_text(Some(&message));
        }
    });

    window.connect_close_request(move |_| {
        core_query.abort();
        monitor.abort();
        gtk::glib::Propagation::Proceed
    });

    window.present();
}
