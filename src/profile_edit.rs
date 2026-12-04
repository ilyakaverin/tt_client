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

fn choice(content: &gtk::Box, title: &str, values: &[&str]) -> gtk::DropDown {
    let label = Label::new(Some(title));
    label.set_wrap(true);
    label.set_xalign(0.0);
    content.append(&label);
    let choice = gtk::DropDown::from_strings(values);
    content.append(&choice);
    choice
}

struct ListField {
    replace: gtk::CheckButton,
    input: gtk::TextView,
}

impl ListField {
    fn new(content: &gtk::Box, title: &str) -> Self {
        let replace = gtk::CheckButton::with_label(title);
        content.append(&replace);
        let input = gtk::TextView::new();
        input.set_wrap_mode(gtk::WrapMode::WordChar);
        input.set_sensitive(false);
        let weak_input = input.downgrade();
        replace.connect_toggled(move |button| {
            if let Some(input) = weak_input.upgrade() {
                input.set_sensitive(button.is_active());
            }
        });
        let scroll = gtk::ScrolledWindow::builder()
            .min_content_height(70)
            .child(&input)
            .build();
        content.append(&scroll);
        Self { replace, input }
    }

    fn add(&self, patch: &mut Table, key: &str) {
        if !self.replace.is_active() {
            return;
        }
        let buffer = self.input.buffer();
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        let values = text
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|part| !part.is_empty())
            .map(|part| Value::String(part.into()))
            .collect();
        patch.insert(key.into(), Value::Array(values));
    }
}

fn add_bool(patch: &mut Table, key: &str, choice: &gtk::DropDown) {
    match choice.selected() {
        1 => {
            patch.insert(key.into(), Value::Boolean(true));
        }
        2 => {
            patch.insert(key.into(), Value::Boolean(false));
        }
        _ => {}
    }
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
        "TLS certificate and SNI remain unchanged. Changing the server may require matching TLS settings.",
    ));
    warning.set_wrap(true);
    warning.set_xalign(0.0);
    content.append(&warning);
    let routing = gtk::Expander::new(Some("Routing and DNS"));
    let settings = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let mode = choice(
        &settings,
        "VPN mode",
        &[
            "Keep existing",
            "General: VPN except listed",
            "Selective: only listed via VPN",
        ],
    );
    let help = Label::new(Some(
        "Lists: enable Replace to overwrite the entire list. Empty clears it. Use commas or new lines. Keep LAN exclusions unless intentionally changing them.",
    ));
    help.set_wrap(true);
    help.set_xalign(0.0);
    settings.append(&help);
    let exclusions = ListField::new(&settings, "Replace domain/IP exclusions");
    let included = ListField::new(&settings, "Replace included TUN routes (CIDR, nonempty)");
    let excluded = ListField::new(&settings, "Replace excluded TUN routes (CIDR)");
    let dns = ListField::new(&settings, "Replace endpoint DNS upstreams");
    let choices = ["Keep existing", "Enabled", "Disabled"];
    let kill = choice(&settings, "Kill switch", &choices);
    let system_dns = choice(&settings, "Change system DNS (TUN)", &choices);
    let early_ack = choice(&settings, "Domain matching: TCP early ACK", &choices);
    let warning = Label::new(Some(
        "Routing and DNS changes affect privacy. Selective mode sends unlisted traffic directly; disabling kill switch may expose traffic on failure. Empty DNS uses core defaults. TUN options require a TUN profile.",
    ));
    warning.set_wrap(true);
    warning.set_xalign(0.0);
    settings.append(&warning);
    routing.set_child(Some(&settings));
    content.append(&routing);
    let feedback = Label::new(None);
    feedback.set_wrap(true);
    feedback.set_xalign(0.0);
    content.append(&feedback);
    let save = Button::with_label("Save changes");
    content.append(&save);
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&content)
        .build();
    let window = Window::builder()
        .title(format!("Edit connection — {name}"))
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .default_width(460)
        .default_height(650)
        .child(&scroll)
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
        match mode.selected() {
            1 => {
                patch.insert("vpn_mode".into(), Value::String("general".into()));
            }
            2 => {
                patch.insert("vpn_mode".into(), Value::String("selective".into()));
            }
            _ => {}
        }
        exclusions.add(&mut patch, "exclusions");
        included.add(&mut patch, "included_routes");
        excluded.add(&mut patch, "excluded_routes");
        dns.add(&mut patch, "dns_upstreams");
        add_bool(&mut patch, "killswitch_enabled", &kill);
        add_bool(&mut patch, "change_system_dns", &system_dns);
        add_bool(&mut patch, "exclusions_tcp_early_ack_enabled", &early_ack);
        if patch
            .get("included_routes")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
        {
            feedback.set_label("Included TUN routes must not be empty.");
            return;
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
