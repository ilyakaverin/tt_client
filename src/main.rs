mod config_bytes;
mod config_import;
mod core_events;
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

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Button, Label};
use state::{Connection, CoreReport, Operation, ServiceState};

const APP_NAME: &str = "tt_client";
const APP_ID: &str = "io.github.ilyakaverin.TrustTunnelGui";
const TONES: [&str; 4] = ["tt-neutral", "tt-pending", "tt-connected", "tt-error"];

struct ConnectionView {
    service: Cell<ServiceState>,
    core: Cell<CoreReport>,
    follower: RefCell<Option<(systemd::Invocation, core_events::Follower)>>,
    core_generation: Cell<u64>,
    pending: Cell<Option<&'static str>>,
    refresh_generation: Cell<u64>,
    profiles: gtk::Box,
    note: Label,
    settings: Button,
    disconnect: Button,
    feedback: Label,
    inventory_feedback: Label,
}

impl ConnectionView {
    fn render(&self) {
        let service = self.service.get();
        let pending = self.pending.get();
        let connection = Connection::new(service, self.core.get());
        let (status, tone) = match pending {
            Some(label) => (label, "tt-pending"),
            None => (
                connection.label(),
                match connection {
                    Connection::Connected => "tt-connected",
                    Connection::Checking | Connection::Disconnected => "tt-neutral",
                    Connection::Missing | Connection::Unavailable | Connection::Failed => {
                        "tt-error"
                    }
                    _ => "tt-pending",
                },
            ),
        };
        let note = pending.is_none().then(|| connection.note()).flatten();
        self.note.set_label(note.unwrap_or_default());
        self.note.set_visible(note.is_some());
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
        let action = if service == ServiceState::RunningUnverified {
            "Click to disconnect"
        } else {
            "Click to connect"
        };
        let mut row = self.profiles.first_child();
        while let Some(widget) = row {
            if widget.has_css_class("tt-current-profile") {
                for class in TONES {
                    widget.remove_css_class(class);
                }
                widget.add_css_class(tone);
                // Blue only for a connection the core reported for this run.
                if pending.is_none() && connection == Connection::Connected {
                    widget.add_css_class("suggested-action");
                } else {
                    widget.remove_css_class("suggested-action");
                }
                widget.set_tooltip_text(Some(&format!("{status}\n{action}")));
                widget.update_property(&[gtk::accessible::Property::Description(status)]);
            }
            row = widget.next_sibling();
        }
    }

    /// Follow the core's reports while the service runs; forget them otherwise.
    fn track_core(self: &Rc<Self>) {
        let generation = self.core_generation.get() + 1;
        self.core_generation.set(generation);
        if self.service.get() != ServiceState::RunningUnverified {
            self.follower.take();
            self.core.set(CoreReport::Pending);
            return;
        }
        if !core_events::journal_readable() {
            self.follower.take();
            self.core.set(CoreReport::Unreadable);
            return;
        }
        let view = Rc::downgrade(self);
        gtk::glib::MainContext::default().spawn_local(async move {
            let invocation = systemd::invocation().await;
            let Some(view) = view.upgrade() else {
                return;
            };
            // A newer service state superseded this read.
            if view.core_generation.get() != generation {
                return;
            }
            view.follow(invocation);
            view.render();
        });
    }

    fn follow(self: &Rc<Self>, invocation: Result<Option<systemd::Invocation>, gtk::glib::Error>) {
        let Ok(Some(invocation)) = invocation else {
            self.follower.take();
            self.core.set(CoreReport::Unreadable);
            return;
        };
        if matches!(&*self.follower.borrow(), Some((current, _)) if *current == invocation) {
            return;
        }
        // Reports from an earlier run never carry over to this one.
        self.follower.take();
        self.core.set(CoreReport::Pending);
        let on_report = {
            let view = Rc::downgrade(self);
            move |report| {
                if let Some(view) = view.upgrade() {
                    view.core.set(report);
                    view.render();
                }
            }
        };
        let on_end = {
            let view = Rc::downgrade(self);
            move || {
                if let Some(view) = view.upgrade() {
                    view.core.set(CoreReport::Unreadable);
                    view.render();
                }
            }
        };
        match core_events::follow(&invocation, on_report, on_end) {
            Ok(follower) => {
                self.follower.replace(Some((invocation, follower)));
            }
            Err(_) => self.core.set(CoreReport::Unreadable),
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
                items.sort_by(|first, second| {
                    (first.id != "current", &first.name)
                        .cmp(&(second.id != "current", &second.name))
                });
                for item in items {
                    let label = Label::new(Some(&item.name));
                    label.set_xalign(0.0);
                    label.set_wrap(true);
                    label.set_hexpand(true);
                    let content = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                    content.append(&label);
                    let row = Button::new();
                    row.set_child(Some(&content));
                    row.update_property(&[gtk::accessible::Property::Label(&item.name)]);
                    if item.id == "current" {
                        // Decorative: the status is the row's description.
                        let heart = Label::new(Some("♥"));
                        heart.set_valign(gtk::Align::Center);
                        heart.add_css_class("tt-heart");
                        heart.update_state(&[gtk::accessible::State::Hidden(true)]);
                        content.append(&heart);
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
            view.track_core();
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
    let note = Label::new(None);
    note.set_wrap(true);
    note.set_xalign(0.0);
    note.set_visible(false);
    note.add_css_class("tt-meta");
    center.append(&note);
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
        core: Cell::new(CoreReport::Pending),
        follower: RefCell::new(None),
        core_generation: Cell::new(0),
        pending: Cell::new(None),
        refresh_generation: Cell::new(0),
        profiles,
        note,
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
                view.track_core();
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
        // Stop the journal reader with the window.
        view.follower.take();
        gtk::glib::Propagation::Proceed
    });

    window.present();
}
