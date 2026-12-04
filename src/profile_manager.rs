//! Profile manager, including the pre-existing selected configuration.
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{ApplicationWindow, Button, Label, Window};

type Changed = Rc<dyn Fn()>;

fn selection_notice(parent: &Window, message: &str) {
    let label = Label::new(Some(message));
    label.set_wrap(true);
    label.set_margin_top(20);
    label.set_margin_bottom(20);
    label.set_margin_start(20);
    label.set_margin_end(20);
    let notice = Window::builder()
        .title("Cannot select profile")
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .default_width(320)
        .child(&label)
        .build();
    notice.present();
}

fn refresh(list: &gtk::Box, window: &Window, feedback: &Label, changed: Changed) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    list.set_sensitive(false);
    let list = list.clone();
    let weak_window = window.downgrade();
    let feedback = feedback.clone();
    gtk::glib::MainContext::default().spawn_local(async move {
        let result = crate::profile_inventory::list().await;
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        list.set_sensitive(true);
        match result {
            Ok(items) if items.is_empty() => {
                list.append(&Label::new(Some("No VPN profiles. Add one to get started.")));
            }
            Ok(items) => {
                for item in items {
                    let current = item.id == "current";
                    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                    let edit_name = item.name.clone();
                    let title = if current {
                        format!("{} (Selected)", item.name)
                    } else {
                        item.name
                    };
                    let label = Label::new(Some(&title));
                    label.set_wrap(true);
                    label.set_xalign(0.0);
                    label.set_hexpand(true);
                    row.append(&label);
                    if !current {
                        let select = Button::with_label("Select");
                        row.append(&select);
                        let id = item.id.clone();
                        let weak_window = window.downgrade();
                        let weak_list = list.downgrade();
                        let weak_feedback = feedback.downgrade();
                        let changed = changed.clone();
                        select.connect_clicked(move |_| {
                            let (Some(window), Some(list), Some(feedback)) = (
                                weak_window.upgrade(),
                                weak_list.upgrade(),
                                weak_feedback.upgrade(),
                            ) else {
                                return;
                            };
                            let id = id.clone();
                            let changed = changed.clone();
                            list.set_sensitive(false);
                            gtk::glib::MainContext::default().spawn_local(async move {
                                use crate::state::ServiceState;
                                match crate::systemd::current_state().await {
                                    Ok(ServiceState::Inactive | ServiceState::Failed) => {}
                                    Ok(
                                        ServiceState::Starting
                                        | ServiceState::RunningUnverified
                                        | ServiceState::Stopping
                                        | ServiceState::Busy,
                                    ) => {
                                        list.set_sensitive(true);
                                        selection_notice(
                                            &window,
                                            "Disconnect the VPN before selecting another profile.",
                                        );
                                        return;
                                    }
                                    _ => {
                                        list.set_sensitive(true);
                                        selection_notice(
                                            &window,
                                            "Cannot verify that the VPN is stopped.",
                                        );
                                        return;
                                    }
                                }
                                let result = crate::config_import::select(&id).await;
                                changed();
                                match result {
                                    Ok(()) => window.close(),
                                    Err(message) => {
                                        feedback.set_label(message);
                                        refresh(&list, &window, &feedback, changed);
                                    }
                                }
                            });
                        });
                    }
                    let edit = Button::with_label("Edit");
                    row.append(&edit);
                    let edit_id = item.id.clone();
                    let weak_window = window.downgrade();
                    let weak_list = list.downgrade();
                    let weak_feedback = feedback.downgrade();
                    let on_edited = changed.clone();
                    edit.connect_clicked(move |_| {
                        let (Some(window), Some(list), Some(feedback)) = (
                            weak_window.upgrade(),
                            weak_list.upgrade(),
                            weak_feedback.upgrade(),
                        ) else {
                            return;
                        };
                        let id = edit_id.clone();
                        let name = edit_name.clone();
                        let changed = on_edited.clone();
                        list.set_sensitive(false);
                        let weak_window = window.downgrade();
                        let weak_list = list.downgrade();
                        let weak_feedback = feedback.downgrade();
                        gtk::glib::MainContext::default().spawn_local(async move {
                            let result = async {
                                let snapshot = crate::config_import::read(&id).await?;
                                let catalog = crate::config_import::routing_catalog().await?;
                                if snapshot.get("routing_revision").and_then(toml::Value::as_integer)
                                    != Some(catalog.revision())
                                {
                                    return Err("Routing profiles changed. Open the profile again.");
                                }
                                Ok((snapshot, catalog))
                            }.await;
                            let (Some(window), Some(list), Some(feedback)) = (
                                weak_window.upgrade(),
                                weak_list.upgrade(),
                                weak_feedback.upgrade(),
                            ) else {
                                return;
                            };
                            list.set_sensitive(true);
                            match result {
                                Ok((snapshot, catalog)) => {
                                    let weak_window = window.downgrade();
                                    let weak_list = list.downgrade();
                                    let weak_feedback = feedback.downgrade();
                                    let on_changed: Changed = Rc::new(move || {
                                        changed();
                                        if let (Some(window), Some(list), Some(feedback)) = (
                                            weak_window.upgrade(),
                                            weak_list.upgrade(),
                                            weak_feedback.upgrade(),
                                        ) {
                                            refresh(&list, &window, &feedback, changed.clone());
                                        }
                                    });
                                    crate::profile_edit::open(
                                        &window, id, &name, snapshot, catalog, on_changed,
                                    );
                                }
                                Err(message) => feedback.set_label(message),
                            }
                        });
                    });
                    let remove = Button::with_label("Delete");
                    row.append(&remove);
                    list.append(&row);

                    let weak_window = window.downgrade();
                    let weak_list = list.downgrade();
                    let weak_feedback = feedback.downgrade();
                    let changed = changed.clone();
                    remove.connect_clicked(move |_| {
                        let (Some(window), Some(list), Some(feedback)) = (
                            weak_window.upgrade(),
                            weak_list.upgrade(),
                            weak_feedback.upgrade(),
                        ) else {
                            return;
                        };
                        let id = item.id.clone();
                        let changed = changed.clone();
                        list.set_sensitive(false);
                        gtk::glib::MainContext::default().spawn_local(async move {
                            let detail = if id == "current" {
                                "Disconnect the VPN first. Deleting this profile removes the selected configuration."
                            } else {
                                "This permanently removes the saved profile."
                            };
                            let dialog = gtk::AlertDialog::builder()
                                .message("Delete VPN profile?")
                                .detail(detail)
                                .buttons(["Cancel", "Delete"])
                                .cancel_button(0)
                                .default_button(0)
                                .modal(true)
                                .build();
                            if matches!(dialog.choose_future(Some(&window)).await, Ok(1)) {
                                let result = crate::config_import::delete(&id).await;
                                feedback.set_label(match result {
                                    Ok(()) => "Profile deleted.",
                                    Err(message) => message,
                                });
                                changed();
                                refresh(&list, &window, &feedback, changed);
                            } else {
                                list.set_sensitive(true);
                            }
                        });
                    });
                }
            }
            Err(message) => feedback.set_label(message),
        }
    });
}

pub fn open(parent: &ApplicationWindow, changed: Changed) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(16);
    content.set_margin_end(16);
    let list = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let scroll = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .child(&list)
        .build();
    content.append(&scroll);
    let feedback = Label::new(None);
    feedback.set_wrap(true);
    content.append(&feedback);
    let add = Button::with_label("Add profile");
    content.append(&add);
    let routing = Button::with_label("Routing profiles…");
    content.append(&routing);
    let window = Window::builder()
        .title("VPN profiles")
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .default_width(460)
        .default_height(400)
        .child(&content)
        .build();
    let weak_window = window.downgrade();
    let weak_list = list.downgrade();
    let weak_feedback = feedback.downgrade();
    let on_saved = changed.clone();
    add.connect_clicked(move |button| {
        let (Some(window), Some(list), Some(feedback)) = (
            weak_window.upgrade(),
            weak_list.upgrade(),
            weak_feedback.upgrade(),
        ) else {
            return;
        };
        let changed = on_saved.clone();
        let parent = window.clone();
        let button = button.clone();
        button.set_sensitive(false);
        gtk::glib::MainContext::default().spawn_local(async move {
            let result = crate::config_import::routing_catalog().await;
            button.set_sensitive(true);
            match result {
                Ok(catalog) => crate::profile_dialog::open(&window, catalog, move || {
                    changed();
                    refresh(&list, &parent, &feedback, changed.clone());
                }),
                Err(error) => feedback.set_label(error),
            }
        });
    });
    let weak_window = window.downgrade();
    let weak_feedback = feedback.downgrade();
    let weak_list = list.downgrade();
    let on_routing_closed = changed.clone();
    routing.connect_clicked(move |button| {
        let (Some(window), Some(feedback)) = (weak_window.upgrade(), weak_feedback.upgrade())
        else {
            return;
        };
        let button = button.clone();
        let weak_list = weak_list.clone();
        let changed = on_routing_closed.clone();
        button.set_sensitive(false);
        gtk::glib::MainContext::default().spawn_local(async move {
            let result = crate::config_import::routing_catalog().await;
            match result {
                Ok(catalog) => {
                    changed();
                    let has_current = crate::profile_inventory::list()
                        .await
                        .is_ok_and(|items| items.iter().any(|item| item.id == "current"));
                    let dialog = crate::routing_dialog::open(&window, catalog, has_current);
                    let weak_window = window.downgrade();
                    let weak_feedback = feedback.downgrade();
                    dialog.connect_close_request(move |_| {
                        changed();
                        if let (Some(list), Some(window), Some(feedback)) = (
                            weak_list.upgrade(),
                            weak_window.upgrade(),
                            weak_feedback.upgrade(),
                        ) {
                            feedback.set_label("");
                            refresh(&list, &window, &feedback, changed.clone());
                        }
                        gtk::glib::Propagation::Proceed
                    });
                }
                Err(error) => feedback.set_label(error),
            }
            button.set_sensitive(true);
        });
    });
    refresh(&list, &window, &feedback, changed);
    window.present();
}
