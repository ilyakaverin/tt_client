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
                    let original_name = item.name.clone();
                    let edit_name = original_name.clone();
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
                                feedback.set_label(match result {
                                    Ok(()) => "Profile selected. Connect when ready.",
                                    Err(message) => message,
                                });
                                changed();
                                refresh(&list, &window, &feedback, changed);
                            });
                                    changed();
                                    refresh(&list, &window, &feedback, changed);
                                } else {
                                    list.set_sensitive(true);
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
                        let Some(window) = weak_window.upgrade() else {
                            return;
                        };
                        let weak_window = window.downgrade();
                        let weak_list = weak_list.clone();
                        let weak_feedback = weak_feedback.clone();
                        let changed = on_edited.clone();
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
                            &window,
                            edit_id.clone(),
                            &edit_name,
                            on_changed,
                        );
                    });
                    let rename = Button::with_label("Rename");
                    row.append(&rename);
                    let rename_id = item.id.clone();
                    let weak_window = window.downgrade();
                    let weak_list = list.downgrade();
                    let weak_feedback = feedback.downgrade();
                    let on_renamed = changed.clone();
                    rename.connect_clicked(move |_| {
                        let (Some(window), Some(list), Some(feedback)) = (
                            weak_window.upgrade(),
                            weak_list.upgrade(),
                            weak_feedback.upgrade(),
                        ) else {
                            return;
                        };
                        let id = rename_id.clone();
                        let changed = on_renamed.clone();
                        let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
                        content.set_margin_top(12);
                        content.set_margin_bottom(12);
                        content.set_margin_start(12);
                        content.set_margin_end(12);
                        let name = gtk::Entry::new();
                        name.set_placeholder_text(Some("New profile name"));
                        name.set_max_length(120);
                        name.set_text(&original_name);
                        content.append(&name);
                        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                        buttons.set_halign(gtk::Align::End);
                        let cancel = Button::with_label("Cancel");
                        let save = Button::with_label("Save");
                        buttons.append(&cancel);
                        buttons.append(&save);
                        content.append(&buttons);
                        let editor = Window::builder()
                            .title("Rename VPN profile")
                            .transient_for(&window)
                            .modal(true)
                            .destroy_with_parent(true)
                            .default_width(320)
                            .child(&content)
                            .build();
                        let weak_editor = editor.downgrade();
                        cancel.connect_clicked(move |_| {
                            if let Some(editor) = weak_editor.upgrade() {
                                editor.close();
                            }
                        });
                        let weak_editor = editor.downgrade();
                        let weak_name = name.downgrade();
                        save.connect_clicked(move |save| {
                            let (Some(editor), Some(name)) =
                                (weak_editor.upgrade(), weak_name.upgrade())
                            else {
                                return;
                            };
                            let new_name = name.text().trim().to_owned();
                            if new_name.is_empty() {
                                name.grab_focus();
                                return;
                            }
                            save.set_sensitive(false);
                            editor.close();
                            let id = id.clone();
                            let changed = changed.clone();
                            let window = window.clone();
                            let list = list.clone();
                            let feedback = feedback.clone();
                            list.set_sensitive(false);
                            gtk::glib::MainContext::default().spawn_local(async move {
                                let result = crate::config_import::rename(&id, &new_name).await;
                                feedback.set_label(match result {
                                    Ok(()) => "Profile renamed.",
                                    Err(message) => message,
                                });
                                changed();
                                refresh(&list, &window, &feedback, changed);
                            });
                        });
                        editor.present();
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
    add.connect_clicked(move |_| {
        let (Some(window), Some(list), Some(feedback)) = (
            weak_window.upgrade(),
            weak_list.upgrade(),
            weak_feedback.upgrade(),
        ) else {
            return;
        };
        let changed = on_saved.clone();
        let parent = window.clone();
        crate::profile_dialog::open(&window, move || {
            changed();
            refresh(&list, &parent, &feedback, changed.clone());
        });
    });
    refresh(&list, &window, &feedback, changed);
    window.present();
}
