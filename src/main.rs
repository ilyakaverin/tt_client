mod config_bytes;
mod config_import;
mod core_package;
mod profile;
mod profile_dialog;
mod profile_edit;
mod profile_inventory;
mod profile_manager;
mod routing_dialog;
mod secret;
mod state;
mod systemd;

use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Button, Label};
use state::{Operation, ServiceState};

const APP_NAME: &str = "tt_client";
const APP_ID: &str = "io.github.ilyakaverin.TrustTunnelGui";

struct ConnectionView {
    service: Cell<ServiceState>,
    pending: Cell<Option<&'static str>>,
    refresh_generation: Cell<u64>,
    name: Label,
    status: Label,
    profiles: gtk::Box,
    settings: Button,
    disconnect: Button,
    feedback: Label,
    inventory_feedback: Label,
}

impl ConnectionView {
    fn render(&self) {
        let service = self.service.get();
        let pending = self.pending.get();
        let tone = if pending.is_some() {
            "tt-pending"
        } else {
            match service {
                ServiceState::Starting | ServiceState::Stopping | ServiceState::Busy => {
                    "tt-pending"
                }
                ServiceState::RunningUnverified => "tt-active",
                ServiceState::Failed | ServiceState::Unavailable => "tt-error",
                _ => "tt-neutral",
            }
        };
        self.status
            .set_label(pending.unwrap_or_else(|| service.label()));
        self.status.set_tooltip_text(
            (pending.is_none() && service == ServiceState::RunningUnverified)
                .then_some("systemd reports that the VPN service is running."),
        );
        if let Some(row) = self.status.parent() {
            row.set_css_classes(&["tt-status", tone]);
        }
        self.profiles
            .set_sensitive(pending.is_none() && service.action().is_some());
        self.settings.set_sensitive(
            pending.is_none() && std::path::Path::new(config_import::HELPER).is_file(),
        );
        // Independent of the profile list, which can be unavailable while
        // an interrupted change waits for the service to stop.
        self.disconnect
            .set_visible(service == ServiceState::RunningUnverified);
        self.disconnect.set_sensitive(pending.is_none());
        let mut row = self.profiles.first_child();
        while let Some(widget) = row {
            if widget.has_css_class("tt-current-profile") {
                if service == ServiceState::RunningUnverified {
                    widget.add_css_class("suggested-action");
                    widget.set_tooltip_text(Some("Disconnect this profile"));
                } else {
                    widget.remove_css_class("suggested-action");
                    widget.set_tooltip_text(Some("Connect to this profile"));
                }
            }
            row = widget.next_sibling();
        }
    }

    async fn refresh(self: &Rc<Self>) {
        let revision = self.refresh_generation.get() + 1;
        self.refresh_generation.set(revision);
        let result = profile_inventory::list_with_status().await;
        if revision != self.refresh_generation.get() {
            return;
        }
        while let Some(child) = self.profiles.first_child() {
            self.profiles.remove(&child);
        }
        match result {
            Ok((mut items, truncated)) => {
                self.inventory_feedback
                    .set_label("Only the first 128 profiles are shown.");
                self.inventory_feedback.set_visible(truncated);
                let name = items
                    .iter()
                    .find(|item| item.id == "current")
                    .map_or("No profile selected", |item| item.name.as_str());
                self.name.set_label(name);
                items.sort_by(|first, second| {
                    (first.id != "current", &first.name)
                        .cmp(&(second.id != "current", &second.name))
                });
                for item in items {
                    let row = Button::with_label(&item.name);
                    if let Some(label) = row.child().and_downcast::<Label>() {
                        label.set_xalign(0.0);
                        label.set_wrap(true);
                    }
                    if item.id == "current" {
                        row.add_css_class("tt-current-profile");
                    } else {
                        row.set_tooltip_text(Some("Connect to this profile"));
                    }
                    let view = Rc::downgrade(self);
                    row.connect_clicked(move |_| {
                        if let Some(view) = view.upgrade() {
                            view.activate(&item);
                        }
                    });
                    self.profiles.append(&row);
                }
            }
            Err(error) => {
                self.name.set_label("Profiles unavailable");
                self.inventory_feedback.set_label(error);
                self.inventory_feedback.set_visible(true);
            }
        }
        self.render();
    }

    fn activate(self: &Rc<Self>, item: &profile_inventory::Item) {
        let Some(requested) = self.service.get().action() else {
            return;
        };
        if self.pending.get().is_some() {
            return;
        }
        let current = item.id == "current";
        self.pending.set(Some(
            if current && self.service.get() == ServiceState::RunningUnverified {
                ServiceState::Stopping.label()
            } else if current {
                ServiceState::Starting.label()
            } else {
                "Switching VPN profile…"
            },
        ));
        let id = item.id.clone();
        let selected = item.selected_connection.clone();
        self.run(async move { change_connection(&id, selected.as_deref(), requested).await });
    }

    fn disconnect(self: &Rc<Self>) {
        if self.pending.get().is_some() || self.service.get() != ServiceState::RunningUnverified {
            return;
        }
        self.pending.set(Some(ServiceState::Stopping.label()));
        self.run(disconnect());
    }

    fn run(
        self: &Rc<Self>,
        operation: impl std::future::Future<Output = Result<(), String>> + 'static,
    ) {
        self.feedback.set_visible(false);
        self.render();
        let view = self.clone();
        gtk::glib::MainContext::default().spawn_local(async move {
            let result = operation.await;
            view.service.set(
                systemd::current_state()
                    .await
                    .unwrap_or(ServiceState::Unavailable),
            );
            if let Err(error) = result {
                view.feedback.set_label(&error);
                view.feedback.set_visible(true);
            }
            view.refresh().await;
            view.pending.set(None);
            view.render();
        });
    }
}

async fn disconnect() -> Result<(), String> {
    let service = systemd::current_state()
        .await
        .map_err(|error| format!("Cannot check the VPN service: {error}"))?;
    if service.action() != Some(Operation::Stop) {
        return Err("The VPN service state changed.".into());
    }
    systemd::request(Operation::Stop)
        .await
        .map_err(|error| format!("Could not stop the VPN: {error}"))
}

async fn change_connection(
    id: &str,
    expected_current: Option<&str>,
    requested: Operation,
) -> Result<(), String> {
    let service = systemd::current_state()
        .await
        .map_err(|error| format!("Cannot check the VPN service: {error}"))?;
    let operation = service
        .action()
        .ok_or("VPN service is busy or unavailable.")?;
    if id == "current" {
        if operation != requested {
            return Err("The VPN service state changed. Choose a profile again.".into());
        }
        if let Some(expected) = expected_current {
            verify_selected(expected).await?;
        }
        return systemd::request(operation)
            .await
            .map_err(|error| format!("VPN request failed: {error}"));
    }
    profile_inventory::check("exists", id).await?;
    if operation == Operation::Stop {
        systemd::request(Operation::Stop)
            .await
            .map_err(|error| format!("Could not stop the current VPN: {error}"))?;
    }
    config_import::select(id)
        .await
        .map_err(|error| format!("Could not select the VPN profile: {error}"))?;
    verify_selected(id).await?;
    systemd::request(Operation::Start)
        .await
        .map_err(|error| format!("Profile selected. Could not start the VPN: {error}"))
}

async fn verify_selected(expected: &str) -> Result<(), &'static str> {
    profile_inventory::check("selected", expected).await
}

fn main() -> gtk::glib::ExitCode {
    gtk::glib::set_application_name(APP_NAME);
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

    let heart = Label::new(Some("♥"));
    heart.set_valign(gtk::Align::Center);
    heart.add_css_class("tt-heart");

    let status_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    status_row.set_halign(gtk::Align::Fill);
    status_row.append(&heart);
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

    let center = gtk::Box::new(gtk::Orientation::Vertical, 12);
    center.set_vexpand(true);
    let profile_name = Label::new(Some("Checking profile…"));
    profile_name.set_wrap(true);
    profile_name.set_xalign(0.0);
    profile_name.add_css_class("tt-profile-name");

    let profile_card = gtk::Box::new(gtk::Orientation::Vertical, 6);
    profile_card.add_css_class("tt-profile-card");
    profile_card.append(&profile_name);
    profile_card.append(&status_row);
    center.append(&profile_card);

    let profiles_label = Label::new(Some("VPN profiles"));
    profiles_label.set_xalign(0.0);
    center.append(&profiles_label);
    let profiles = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&profiles)
        .build();
    center.append(&scroll);
    center.append(&feedback);
    let inventory_feedback = Label::new(None);
    inventory_feedback.set_wrap(true);
    inventory_feedback.set_visible(false);
    inventory_feedback.add_css_class("tt-feedback");
    center.append(&inventory_feedback);

    let settings = Button::from_icon_name("emblem-system-symbolic");
    settings.add_css_class("tt-settings");
    settings.set_tooltip_text(Some("Manage VPN profiles"));
    settings.set_sensitive(std::path::Path::new(config_import::HELPER).is_file());

    let disconnect = Button::from_icon_name("system-shutdown-symbolic");
    disconnect.add_css_class("tt-settings");
    disconnect.set_tooltip_text(Some("Disconnect VPN"));
    disconnect.update_property(&[gtk::accessible::Property::Label("Disconnect VPN")]);
    disconnect.set_visible(false);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.add_css_class("tt-footer");
    footer.append(&core_status);
    footer.append(&disconnect);
    footer.append(&settings);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_margin_start(24);
    content.set_margin_end(24);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.append(&center);
    content.append(&footer);

    let title = Label::new(Some(APP_NAME));
    title.add_css_class("tt-title");
    let header = gtk::HeaderBar::new();
    header.set_title_widget(Some(&title));

    let window = ApplicationWindow::builder()
        .application(app)
        .title(APP_NAME)
        .icon_name(APP_ID)
        .default_width(360)
        .default_height(440)
        .child(&content)
        .build();
    window.add_css_class("tt-window");
    window.set_titlebar(Some(&header));

    let view = Rc::new(ConnectionView {
        service: Cell::new(ServiceState::Unknown),
        pending: Cell::new(None),
        refresh_generation: Cell::new(0),
        name: profile_name,
        status,
        profiles,
        settings: settings.clone(),
        disconnect: disconnect.clone(),
        feedback,
        inventory_feedback,
    });
    view.render();
    let weak_view = Rc::downgrade(&view);
    disconnect.connect_clicked(move |_| {
        if let Some(view) = weak_view.upgrade() {
            view.disconnect();
        }
    });
    let changed: Rc<dyn Fn()> = {
        let view = Rc::downgrade(&view);
        Rc::new(move || {
            if let Some(view) = view.upgrade() {
                gtk::glib::MainContext::default().spawn_local(async move {
                    view.refresh().await;
                });
            }
        })
    };
    changed();
    let weak_window = window.downgrade();
    settings.connect_clicked(move |_| {
        if let Some(window) = weak_window.upgrade() {
            profile_manager::open(&window, changed.clone());
        }
    });

    let monitor_view = Rc::downgrade(&view);
    let monitor = gtk::glib::MainContext::default().spawn_local(async move {
        systemd::monitor(move |result| {
            if let Some(view) = monitor_view.upgrade() {
                view.service
                    .set(result.unwrap_or(ServiceState::Unavailable));
                view.render();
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
        if view.pending.get().is_some() {
            return gtk::glib::Propagation::Stop;
        }
        if let Some((core_query, monitor)) = tasks.take() {
            core_query.abort();
            monitor.abort();
        }
        gtk::glib::Propagation::Proceed
    });

    window.present();
}
