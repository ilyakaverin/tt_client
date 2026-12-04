//! Update selected endpoint fields; blank fields keep their stored values.
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Button, Entry, Label, Window};
use toml::{Table, Value};

fn field(content: &gtk::Box, title: &str, secret: bool) -> Entry {
    let label = Label::new(Some(title));
    label.set_xalign(0.0);
    content.append(&label);
    let entry = Entry::new();
    entry.set_visibility(!secret);
    if secret {
        entry.set_input_purpose(gtk::InputPurpose::Password);
    }
    entry.set_placeholder_text(Some("Keep existing value"));
    entry.set_max_length(2048);
    content.append(&entry);
    entry
}

pub fn open(parent: &Window, id: String, name: &str, on_changed: Rc<dyn Fn()>) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(16);
    content.set_margin_end(16);
    let notice = Label::new(Some(
        "Leave fields blank to keep their current values. Disconnect before editing the selected profile.",
    ));
    notice.set_wrap(true);
    notice.set_xalign(0.0);
    content.append(&notice);
    let hostname = field(&content, "New server hostname", false);
    let addresses = field(
        &content,
        "New addresses (host:port, comma separated)",
        false,
    );
    let username = field(&content, "New username", false);
    let password = field(&content, "New password", true);
    let protocol_label = Label::new(Some("Protocol"));
    protocol_label.set_xalign(0.0);
    content.append(&protocol_label);
    let protocol = gtk::DropDown::from_strings(&["Keep existing", "http2", "http3", "auto"]);
    content.append(&protocol);
    let warning = Label::new(Some(
        "TLS certificate and SNI, DNS and routing remain unchanged. Changing the server may require matching TLS settings.",
    ));
    warning.set_wrap(true);
    warning.set_xalign(0.0);
    content.append(&warning);
    let feedback = Label::new(None);
    feedback.set_wrap(true);
    feedback.set_xalign(0.0);
    content.append(&feedback);
    let save = Button::with_label("Save changes");
    content.append(&save);
    let window = Window::builder()
        .title(format!("Edit connection — {name}"))
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .default_width(460)
        .child(&content)
        .build();

    let weak_window = window.downgrade();
    let weak_content = content.downgrade();
    save.connect_clicked(move |_| {
        let mut patch = Table::new();
        for (key, value) in [
            ("hostname", hostname.text().trim().to_owned()),
            ("username", username.text().to_string()),
            ("password", password.text().to_string()),
        ] {
            if !value.is_empty() {
                patch.insert(key.into(), Value::String(value));
            }
        }
        let addresses: Vec<Value> = addresses
            .text()
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(|part| Value::String(part.to_owned()))
            .collect();
        if !addresses.is_empty() {
            patch.insert("addresses".into(), Value::Array(addresses));
        }
        if let Some(value) =
            ["http2", "http3", "auto"].get(protocol.selected().wrapping_sub(1) as usize)
        {
            patch.insert("upstream_protocol".into(), Value::String((*value).into()));
        }
        if patch.is_empty() {
            feedback.set_label("Enter at least one change.");
            return;
        }
        let Ok(text) = toml::to_string(&patch) else {
            feedback.set_label("Cannot generate profile changes.");
            return;
        };
        if text.len() > 16 * 1024 {
            feedback.set_label("Profile changes are too large.");
            return;
        }
        let (Some(window), Some(content)) = (weak_window.upgrade(), weak_content.upgrade()) else {
            return;
        };
        content.set_sensitive(false);
        let id = id.clone();
        let on_changed = on_changed.clone();
        let feedback = feedback.clone();
        gtk::glib::MainContext::default().spawn_local(async move {
            let result = crate::config_import::edit(&id, &text).await;
            on_changed();
            match result {
                Ok(()) => window.close(),
                Err(message) => {
                    feedback.set_label(message);
                    content.set_sensitive(true);
                }
            }
        });
    });
    window.present();
}
