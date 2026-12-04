mod config_bytes;
mod config_import;
mod core_package;
mod profile;
mod profile_dialog;
mod profile_edit;
mod profile_inventory;
mod profile_manager;
mod routing_dialog;
mod state;
mod systemd;

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Button, Label};
use state::{Controls, Operation, ServiceState};

const APP_ID: &str = "io.github.ilyakaverin.TrustTunnelGui";

fn render(controls: Controls, status: &Label, button: &Button, routes: &gtk::Box) {
    let (label, tone) = match controls.pending {
        _ if controls.routing_pending => ("Applying routing profile…", "tt-pending"),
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
    routes.set_sensitive(controls.can_change_routing());
    routes.set_tooltip_text(
        (controls.service == ServiceState::RunningUnverified)
            .then_some("Disconnect the VPN to change routing."),
    );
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
    status.set_justify(gtk::Justification::Left);
    status.set_xalign(0.0);
    status.set_hexpand(true);
    status.add_css_class("tt-status-label");

    let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    dot.set_size_request(8, 8);
    dot.set_valign(gtk::Align::Center);
    dot.add_css_class("tt-dot");

    let status_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    status_row.set_halign(gtk::Align::Fill);
    status_row.append(&dot);
    status_row.append(&status);

    let core_status = Label::new(Some(concat!(
        "GUI ",
        env!("CARGO_PKG_VERSION"),
        " · Checking core…"
    )));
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
    let routes = gtk::Box::new(gtk::Orientation::Vertical, 4);
    render(controls.get(), &status, &button, &routes);

    let center = gtk::Box::new(gtk::Orientation::Vertical, 24);
    center.set_vexpand(true);
    center.set_valign(gtk::Align::Center);
    let profile_name = Label::new(Some("Checking profile…"));
    profile_name.set_wrap(true);
    profile_name.set_xalign(0.0);
    profile_name.add_css_class("tt-profile-name");

    let profile_card = gtk::Box::new(gtk::Orientation::Vertical, 6);
    profile_card.add_css_class("tt-profile-card");
    profile_card.set_hexpand(true);
    profile_card.append(&profile_name);
    let routing_name = Label::new(None);
    routing_name.set_xalign(0.0);
    routing_name.set_wrap(true);
    routing_name.set_visible(false);
    profile_card.append(&routing_name);
    let route_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(132)
        .visible(false)
        .child(&routes)
        .build();
    profile_card.append(&route_scroll);
    profile_card.append(&status_row);
    center.append(&profile_card);
    center.append(&button);
    center.append(&feedback);

    let settings = Button::from_icon_name("emblem-system-symbolic");
    settings.add_css_class("tt-settings");
    settings.set_tooltip_text(Some("Manage VPN profiles"));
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

    let refresh = gtk::gio::SimpleAction::new("refresh-profiles", None);
    window.add_action(&refresh);
    let weak_refresh = refresh.downgrade();
    let weak_routes = routes.downgrade();
    let weak_route_scroll = route_scroll.downgrade();
    let routing_feedback = feedback.downgrade();
    let weak_window = window.downgrade();
    let weak_profile_name = profile_name.downgrade();
    let weak_routing_name = routing_name.downgrade();
    let inventory_revision = Rc::new(std::cell::Cell::new(0u64));
    let profile_controls = controls.clone();
    let profile_status = status.downgrade();
    let profile_button = button.downgrade();
    let changed: Rc<dyn Fn()> = Rc::new(move || {
        let weak_label = weak_profile_name.clone();
        let weak_routing = weak_routing_name.clone();
        let inventory_revision = inventory_revision.clone();
        let revision = inventory_revision.get() + 1;
        inventory_revision.set(revision);
        let controls = profile_controls.clone();
        let status = profile_status.clone();
        let button = profile_button.clone();
        let routes = weak_routes.clone();
        let route_scroll = weak_route_scroll.clone();
        let refresh = weak_refresh.clone();
        let feedback = routing_feedback.clone();
        gtk::glib::MainContext::default().spawn_local(async move {
            let result = profile_inventory::list().await;
            if revision != inventory_revision.get() {
                return;
            }
            let selected = result
                .as_ref()
                .ok()
                .and_then(|items| items.iter().find(|item| item.id == "current"));
            if let Some(label) = weak_routing.upgrade() {
                if let Some(item) = selected {
                    let name = item.routing_name.as_deref().unwrap_or("Unavailable");
                    label.set_label(&format!("Routing profile · {name}"));
                }
                label.set_visible(selected.is_some());
            }
            let mut current = controls.get();
            current.has_profile = result.as_ref().ok().map(|_| selected.is_some());
            controls.set(current);
            if let Some(label) = weak_label.upgrade() {
                let name = if result.is_ok() {
                    selected.map_or("No profile selected", |item| item.name.as_str())
                } else {
                    "Profile unavailable"
                };
                label.set_label(name);
            }
            if let (Some(status), Some(button), Some(routes), Some(scroll)) = (
                status.upgrade(),
                button.upgrade(),
                routes.upgrade(),
                route_scroll.upgrade(),
            ) {
                while let Some(child) = routes.first_child() {
                    routes.remove(&child);
                }
                if let Some(routing) = selected.and_then(|item| item.routing.as_ref()) {
                    let selected = routing.selected.clone();
                    let revision = routing.revision;
                    let controls = controls.clone();
                    let refresh = refresh.clone();
                    let status = status.downgrade();
                    let button = button.downgrade();
                    let weak_routes = routes.downgrade();
                    let activate = Rc::new(move |assignment: String| {
                        let mut current = controls.get();
                        if !current.can_change_routing() {
                            return;
                        }
                        current.routing_pending = true;
                        controls.set(current);
                        if let (Some(status), Some(button), Some(routes)) =
                            (status.upgrade(), button.upgrade(), weak_routes.upgrade())
                        {
                            render(current, &status, &button, &routes);
                        }
                        if let Some(feedback) = feedback.upgrade() {
                            feedback.set_visible(false);
                        }
                        let (selected, controls, refresh, feedback) = (
                            selected.clone(),
                            controls.clone(),
                            refresh.clone(),
                            feedback.clone(),
                        );
                        gtk::glib::MainContext::default().spawn_local(async move {
                            let result = config_import::assign_current_routing(
                                &assignment,
                                &selected,
                                revision,
                            )
                            .await;
                            let mut current = controls.get();
                            current.routing_pending = false;
                            controls.set(current);
                            if let (Err(error), Some(feedback)) = (result, feedback.upgrade()) {
                                feedback.set_label(error);
                                feedback.set_visible(true);
                            }
                            if let Some(refresh) = refresh.upgrade() {
                                refresh.activate(None);
                            }
                        });
                    });
                    for (id, name) in &routing.choices {
                        let active = id == &routing.assignment;
                        let row = gtk::ToggleButton::with_label(name);
                        row.set_active(active);
                        if let Some(text) = row.child().and_downcast::<Label>() {
                            text.set_wrap(true);
                        }
                        let assignment = if active { "default".into() } else { id.clone() };
                        let activate = activate.clone();
                        row.connect_toggled(move |row| {
                            if row.is_active() != active {
                                row.set_active(active);
                                activate(assignment.clone());
                            }
                        });
                        routes.append(&row);
                    }
                }
                scroll.set_visible(routes.first_child().is_some());
                render(current, &status, &button, &routes);
            }
        });
    });
    let refresh_profiles = changed.clone();
    refresh.connect_activate(move |_, _| refresh_profiles());
    changed();
    settings.connect_clicked(move |_| {
        if let Some(window) = weak_window.upgrade() {
            profile_manager::open(&window, changed.clone());
        }
    });

    {
        let controls = controls.clone();
        let weak_status = status.downgrade();
        let weak_feedback = feedback.downgrade();
        let weak_routes = routes.downgrade();
        button.connect_clicked(move |button| {
            let mut current = controls.get();
            let Some(operation) = current.action() else {
                return;
            };
            let (Some(status), Some(feedback), Some(routes)) = (
                weak_status.upgrade(),
                weak_feedback.upgrade(),
                weak_routes.upgrade(),
            ) else {
                return;
            };
            current.pending = Some(operation);
            controls.set(current);
            render(current, &status, button, &routes);
            feedback.set_visible(false);

            let controls = controls.clone();
            let weak_status = weak_status.clone();
            let weak_feedback = weak_feedback.clone();
            let weak_button = button.downgrade();
            let weak_routes = weak_routes.clone();
            gtk::glib::MainContext::default().spawn_local(async move {
                let result = systemd::request(operation).await;
                let observed = systemd::current_state().await;
                let mut current = controls.get();
                current.service = observed.unwrap_or(ServiceState::Unavailable);
                current.pending = None;
                controls.set(current);

                if let (Some(status), Some(button), Some(feedback), Some(routes)) = (
                    weak_status.upgrade(),
                    weak_button.upgrade(),
                    weak_feedback.upgrade(),
                    weak_routes.upgrade(),
                ) {
                    render(current, &status, &button, &routes);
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
    let weak_routes = routes.downgrade();
    let monitor = gtk::glib::MainContext::default().spawn_local(async move {
        systemd::monitor(move |result| {
            let mut current = controls.get();
            current.service = result.unwrap_or(ServiceState::Unavailable);
            controls.set(current);
            if let (Some(status), Some(button), Some(routes)) = (
                weak_status.upgrade(),
                weak_button.upgrade(),
                weak_routes.upgrade(),
            ) {
                render(current, &status, &button, &routes);
            }
        })
        .await;
    });

    let weak_core_status = core_status.downgrade();
    let core_query = gtk::glib::MainContext::default().spawn_local(async move {
        let message = match core_package::installed_version().await {
            Ok(version) => format!("GUI {} · Core {version}", env!("CARGO_PKG_VERSION")),
            Err(_) => format!("GUI {} · Core unavailable", env!("CARGO_PKG_VERSION")),
        };
        if let Some(label) = weak_core_status.upgrade() {
            label.set_label(&message);
            label.set_tooltip_text(Some(&message));
        }
    });

    let tasks = Cell::new(Some((core_query, monitor)));
    window.connect_close_request(move |_| {
        if let Some((core_query, monitor)) = tasks.take() {
            core_query.abort();
            monitor.abort();
        }
        gtk::glib::Propagation::Proceed
    });

    window.present();
}
