//! Profile editor aligned with the mobile connection form.
use std::cell::RefCell;
use std::io::Read;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Button, Entry, Label, PasswordEntry, Window};
use toml::{Table, Value};

fn field(content: &gtk::Box, title: &str) -> Entry {
    let label = Label::new(Some(title));
    label.set_xalign(0.0);
    content.append(&label);
    let entry = Entry::new();
    content.append(&entry);
    entry
}

// GtkPasswordEntry keeps its text in locked secure memory, unlike Entry.
fn secret_field(content: &gtk::Box, title: &str, placeholder: &str) -> PasswordEntry {
    let label = Label::new(Some(title));
    label.set_xalign(0.0);
    content.append(&label);
    let entry = PasswordEntry::new();
    entry.set_show_peek_icon(true);
    entry.set_property("placeholder-text", placeholder);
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

    fn fill(&self, snapshot: &Table, key: &str) {
        if let Some(items) = snapshot.get(key).and_then(Value::as_array) {
            let values: Vec<_> = items
                .iter()
                .filter_map(Value::as_str)
                .map(trusttunnel_gui::routing::destination_for_display)
                .collect();
            self.input.buffer().set_text(&values.join("\n"));
        }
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
            .map(|part| {
                let ascii = trusttunnel_gui::routing::destination_to_ascii(part);
                Value::String(ascii.unwrap_or_else(|| part.into()))
            })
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

fn fill_choice(field: &gtk::DropDown, snapshot: &Table, key: &str, options: &[&str]) {
    if let Some(value) = snapshot.get(key).and_then(Value::as_str)
        && let Some(index) = options.iter().position(|option| *option == value)
    {
        field.set_selected(index as u32 + 1);
    }
}

fn fill_bool(field: &gtk::DropDown, snapshot: &Table, key: &str) {
    if let Some(value) = snapshot.get(key).and_then(Value::as_bool) {
        field.set_selected(if value { 1 } else { 2 });
    }
}

fn string(snapshot: &Table, key: &str) -> String {
    snapshot
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn flag(snapshot: &Table, key: &str) -> bool {
    snapshot.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn list_text(snapshot: &Table, key: &str, separator: &str) -> String {
    snapshot
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(separator)
        })
        .unwrap_or_default()
}

fn list_value(text: &str) -> Value {
    Value::Array(
        text.split(|c: char| c == ',' || c.is_whitespace())
            .filter(|part| !part.is_empty())
            .map(|part| Value::String(part.into()))
            .collect(),
    )
}

fn form() -> gtk::Box {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(16);
    content.set_margin_end(16);
    content
}

fn window(parent: &Window, content: &gtk::Box, title: &str) -> Window {
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(content)
        .build();
    Window::builder()
        .title(title)
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .default_width(460)
        .default_height(650)
        .child(&scroll)
        .build()
}

fn message(content: &gtk::Box, text: &str) -> Label {
    let label = Label::new(Some(text));
    label.set_wrap(true);
    label.set_xalign(0.0);
    content.append(&label);
    label
}

fn add_choice(patch: &mut Table, key: &str, field: &gtk::DropDown, values: &[&str]) {
    if let Some(value) = values.get(field.selected().wrapping_sub(1) as usize) {
        patch.insert(key.into(), Value::String((*value).into()));
    }
}

pub(crate) fn load_certificate(path: &std::path::Path) -> std::io::Result<String> {
    let metadata = std::fs::metadata(path)?;
    if !metadata.is_file() || metadata.len() > 64 * 1024 {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let mut text = String::new();
    std::fs::File::open(path)?
        .take(64 * 1024 + 1)
        .read_to_string(&mut text)?;
    if text.len() > 64 * 1024 || !text.trim_start().starts_with("-----BEGIN CERTIFICATE-----") {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    Ok(text)
}

pub fn open(
    parent: &Window,
    id: String,
    name: &str,
    snapshot: Table,
    catalog: trusttunnel_gui::routing::Catalog,
    on_changed: Rc<dyn Fn()>,
) {
    let content = form();
    let profile_name = field(&content, "Server name");
    if id == "current" {
        message(
            &content,
            "Disconnect the VPN before saving changes to the selected profile, including its name.",
        );
    }
    let addresses = field(&content, "Address");
    let hostname = field(&content, "Domain name from server certificate");
    let username = field(&content, "Username");
    let password = secret_field(
        &content,
        "Password",
        "Stored password — leave blank to keep",
    );
    let connection = if id == "current" {
        catalog.selected()
    } else {
        Some(id.as_str())
    };
    let assignment = connection.map_or(&trusttunnel_gui::routing::Assignment::Custom, |id| {
        catalog.assignment(id)
    });
    let managed_routing = !matches!(assignment, trusttunnel_gui::routing::Assignment::Custom);
    let (routing_profile, routing_ids) =
        crate::routing_dialog::selector(&content, &catalog, assignment, true);
    let original_routing = routing_profile.selected();
    let routing_button = Button::with_label("Edit connection routing settings…");
    content.append(&routing_button);
    message(&content, "DNS server addresses, one per line");
    let dns = gtk::TextView::new();
    dns.set_wrap_mode(gtk::WrapMode::WordChar);
    let dns_scroll = gtk::ScrolledWindow::builder()
        .min_content_height(70)
        .child(&dns)
        .build();
    content.append(&dns_scroll);

    let advanced = gtk::Expander::new(Some("Advanced"));
    let extra = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let protocol = choice(
        &extra,
        "Protocol",
        &["Keep existing", "HTTP/2", "QUIC", "Auto"],
    );
    let tls_values = [
        "chrome",
        "chrome_canary",
        "safari",
        "firefox",
        "okhttp",
        "openssl",
        "boringssl",
    ];
    let tls = choice(
        &extra,
        "TLS fingerprint",
        &[
            "Keep existing",
            "Chrome",
            "Chrome Canary",
            "Safari",
            "Firefox",
            "OkHttp",
            "OpenSSL",
            "BoringSSL",
        ],
    );
    let sni = field(&extra, "Custom SNI");
    let auth = choice(
        &extra,
        "TLS authentication type",
        &["Client Random", "Client Random auth key"],
    );
    let random = secret_field(
        &extra,
        "Client Random, hex sequence",
        "Leave blank to keep stored value",
    );
    let auth_key = secret_field(
        &extra,
        "Client Random auth key, hex sequence",
        "Leave blank to keep stored value",
    );
    let random_label = random.prev_sibling();
    let key_label = auth_key.prev_sibling();
    let stored_auth = u32::from(flag(&snapshot, "has_client_random_auth_key"));
    auth.set_selected(stored_auth);
    let clear_auth = gtk::CheckButton::with_label("Clear stored TLS authentication value");
    extra.append(&clear_auth);
    let weak_random = random.downgrade();
    let weak_key = auth_key.downgrade();
    let weak_random_label = random_label.as_ref().map(|label| label.downgrade());
    let weak_key_label = key_label.as_ref().map(|label| label.downgrade());
    let update_auth = move |selection: u32| {
        if let Some(random) = weak_random.upgrade() {
            random.set_visible(selection == 0);
        }
        if let Some(key) = weak_key.upgrade() {
            key.set_visible(selection == 1);
        }
        if let Some(label) = weak_random_label.as_ref().and_then(|label| label.upgrade()) {
            label.set_visible(selection == 0);
        }
        if let Some(label) = weak_key_label.as_ref().and_then(|label| label.upgrade()) {
            label.set_visible(selection == 1);
        }
    };
    update_auth(stored_auth);
    auth.connect_selected_notify(move |field| update_auth(field.selected()));

    let certificate = Rc::new(RefCell::new(None::<String>));
    message(&extra, "Self-signed certificate, PEM file");
    let certificate_status = message(
        &extra,
        if flag(&snapshot, "has_certificate") {
            "Stored certificate"
        } else {
            "No certificate imported"
        },
    );
    let import = Button::with_label("Import PEM…");
    let remove = Button::with_label("Remove certificate");
    extra.append(&import);
    extra.append(&remove);
    let ipv6 = gtk::CheckButton::with_label("Allow IPv6 connections via the server");
    let stored_ipv6 = snapshot
        .get("has_ipv6")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    ipv6.set_active(stored_ipv6);
    extra.append(&ipv6);
    advanced.set_child(Some(&extra));
    content.append(&advanced);
    let feedback = message(&content, "");
    let save = Button::with_label("Save changes");
    content.append(&save);
    let dialog = window(parent, &content, &format!("Edit server — {name}"));

    let stored_name = string(&snapshot, "name");
    let display_name = if stored_name.is_empty() {
        name
    } else {
        &stored_name
    };
    profile_name.set_text(display_name);
    let display_name = display_name.to_owned();
    hostname.set_text(&string(&snapshot, "hostname"));
    addresses.set_text(&list_text(&snapshot, "addresses", ", "));
    username.set_text(&string(&snapshot, "username"));
    dns.buffer()
        .set_text(&list_text(&snapshot, "dns_upstreams", "\n"));
    sni.set_text(&string(&snapshot, "custom_sni"));
    fill_choice(
        &protocol,
        &snapshot,
        "upstream_protocol",
        &["http2", "http3", "auto"],
    );
    fill_choice(&tls, &snapshot, "tls_profile", &tls_values);
    if string(&snapshot, "tls_profile").is_empty() {
        tls.set_selected(1);
    }

    {
        let weak_dialog = dialog.downgrade();
        let certificate = certificate.clone();
        let status = certificate_status.clone();
        import.connect_clicked(move |_| {
            let Some(dialog) = weak_dialog.upgrade() else {
                return;
            };
            let certificate = certificate.clone();
            let status = status.clone();
            gtk::glib::MainContext::default().spawn_local(async move {
                let picker = gtk::FileDialog::builder()
                    .title("Import PEM certificate")
                    .build();
                if let Ok(file) = picker.open_future(Some(&dialog)).await {
                    match file.path().as_deref().map(load_certificate) {
                        Some(Ok(text)) => {
                            *certificate.borrow_mut() = Some(text);
                            status.set_label("New certificate selected");
                        }
                        _ => status.set_label("Choose a local PEM certificate under 64 KiB."),
                    }
                }
            });
        });
    }
    {
        let certificate = certificate.clone();
        remove.connect_clicked(move |_| {
            *certificate.borrow_mut() = Some(String::new());
            certificate_status.set_label("Certificate will be removed on save");
        });
    }
    {
        let weak_dialog = dialog.downgrade();
        let id = id.clone();
        let on_changed = on_changed.clone();
        let initial_revision = snapshot.get("routing_revision").cloned();
        routing_button.connect_clicked(move |_| {
            let Some(dialog) = weak_dialog.upgrade() else {
                return;
            };
            let id = id.clone();
            let on_changed = on_changed.clone();
            let initial_revision = initial_revision.clone();
            gtk::glib::MainContext::default().spawn_local(async move {
                let result = crate::config_import::read(&id).await.and_then(|snapshot| {
                    if snapshot.get("routing_revision") == initial_revision.as_ref() {
                        Ok(snapshot)
                    } else {
                        Err("Routing profiles changed. Reopen this form and try again.")
                    }
                });
                match result {
                    Ok(snapshot) => {
                        open_routing(&dialog, id, snapshot, on_changed, managed_routing)
                    }
                    Err(message) => gtk::AlertDialog::builder()
                        .message(message)
                        .modal(true)
                        .build()
                        .show(Some(&dialog)),
                }
            });
        });
    }

    let weak_dialog = dialog.downgrade();
    let weak_content = content.downgrade();
    save.connect_clicked(move |_| {
        let mut patch = Table::new();
        let new_name = profile_name.text().trim().to_owned();
        if new_name != display_name {
            patch.insert("name".into(), Value::String(new_name));
        }
        for (key, value) in [
            ("hostname", hostname.text().to_string()),
            ("username", username.text().to_string()),
        ] {
            patch.insert(key.into(), Value::String(value));
        }
        if !password.text().is_empty() {
            patch.insert(
                "password".into(),
                Value::String(password.text().to_string()),
            );
        }
        if addresses.text().as_str() != list_text(&snapshot, "addresses", ", ") {
            patch.insert("addresses".into(), list_value(&addresses.text()));
        }
        let buffer = dns.buffer();
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        if text.as_str() != list_text(&snapshot, "dns_upstreams", "\n") {
            patch.insert("dns_upstreams".into(), list_value(&text));
        }
        add_choice(
            &mut patch,
            "upstream_protocol",
            &protocol,
            &["http2", "http3", "auto"],
        );
        if !(string(&snapshot, "tls_profile").is_empty() && tls.selected() == 1) {
            add_choice(&mut patch, "tls_profile", &tls, &tls_values);
        }
        if sni.text().as_str() != string(&snapshot, "custom_sni") {
            patch.insert("custom_sni".into(), Value::String(sni.text().to_string()));
        }
        if ipv6.is_active() != stored_ipv6 {
            patch.insert("has_ipv6".into(), Value::Boolean(ipv6.is_active()));
        }
        let auth_selection = auth.selected();
        let auth_value = if auth_selection == 0 {
            random.text()
        } else {
            auth_key.text()
        };
        if clear_auth.is_active() {
            for key in ["client_random", "client_random_auth_key"] {
                patch.insert(key.into(), Value::String(String::new()));
            }
        } else if !auth_value.is_empty() {
            let (active, inactive) = if auth_selection == 0 {
                ("client_random", "client_random_auth_key")
            } else {
                ("client_random_auth_key", "client_random")
            };
            patch.insert(active.into(), Value::String(auth_value.to_string()));
            patch.insert(inactive.into(), Value::String(String::new()));
        } else if auth_selection != stored_auth {
            crate::secret::wipe_table(&mut patch);
            feedback.set_label("Enter a new TLS authentication value or select Clear.");
            return;
        }
        if let Some(value) = certificate.borrow().as_ref() {
            patch.insert("certificate".into(), Value::String(value.clone()));
        }
        patch.retain(|key, value| snapshot.get(key) != Some(value));
        if routing_profile.selected() != original_routing {
            let Some(assignment) = routing_ids.get(routing_profile.selected() as usize) else {
                crate::secret::wipe_table(&mut patch);
                return;
            };
            patch.insert("routing_assignment".into(), assignment.clone().into());
        }
        if !patch.is_empty() {
            add_routing_version(&mut patch, &snapshot);
        }
        let (Some(dialog), Some(content)) = (weak_dialog.upgrade(), weak_content.upgrade()) else {
            crate::secret::wipe_table(&mut patch);
            return;
        };
        submit(&dialog, &content, &feedback, &id, patch, on_changed.clone());
    });
    dialog.present();
}

fn submit(
    dialog: &Window,
    content: &gtk::Box,
    feedback: &Label,
    id: &str,
    mut patch: Table,
    on_changed: Rc<dyn Fn()>,
) {
    if patch.is_empty() {
        feedback.set_label("No changes to save.");
        return;
    }
    // The patch can carry a new password or TLS authentication value.
    let text = toml::to_string(&patch);
    crate::secret::wipe_table(&mut patch);
    let Ok(mut text) = text else {
        feedback.set_label("Cannot generate profile changes.");
        return;
    };
    if text.len() > 128 * 1024 {
        crate::secret::wipe_string(&mut text);
        feedback.set_label("Profile changes are too large.");
        return;
    }
    content.set_sensitive(false);
    let dialog = dialog.clone();
    let content = content.clone();
    let feedback = feedback.clone();
    let id = id.to_owned();
    gtk::glib::MainContext::default().spawn_local(async move {
        let result = crate::config_import::edit(&id, &text).await;
        crate::secret::wipe_string(&mut text);
        on_changed();
        match result {
            Ok(()) => dialog.close(),
            Err(message) => {
                feedback.set_label(message);
                content.set_sensitive(true);
            }
        }
    });
}

fn add_routing_version(patch: &mut Table, snapshot: &Table) {
    for key in ["routing_revision", "routing_selected"] {
        if let Some(value) = snapshot.get(key) {
            patch.insert(key.into(), value.clone());
        }
    }
}

fn open_routing(
    parent: &Window,
    id: String,
    snapshot: Table,
    on_changed: Rc<dyn Fn()>,
    managed: bool,
) {
    let content = form();
    let mode = choice(
        &content,
        "VPN mode",
        &[
            "Keep existing",
            "VPN by default · listed destinations go directly",
            "Direct by default · only listed destinations use the VPN",
        ],
    );
    message(
        &content,
        "Enable Replace to edit a whole list. Empty clears it. Keep LAN exclusions unless intentionally changing them.",
    );
    let destination_route = message(&content, "");
    let exclusions = ListField::new(&content, "Replace the destination list");
    if managed {
        mode.set_sensitive(false);
        exclusions.replace.set_sensitive(false);
        message(
            &content,
            "The assigned routing profile controls VPN mode and destination rules.",
        );
    }
    let included = ListField::new(&content, "Replace included TUN routes (CIDR)");
    let excluded = ListField::new(&content, "Replace excluded TUN routes (CIDR)");
    let choices = ["Keep existing", "Enabled", "Disabled"];
    let kill = choice(&content, "Kill switch", &choices);
    let system_dns = choice(&content, "Change system DNS (TUN)", &choices);
    let early_ack = choice(&content, "Domain matching: TCP early ACK", &choices);
    message(
        &content,
        "Disabling kill switch can expose traffic on failure. Disconnect before saving the selected profile.",
    );
    fill_choice(&mode, &snapshot, "vpn_mode", &["general", "selective"]);
    let existing_selective = snapshot.get("vpn_mode").and_then(Value::as_str) == Some("selective");
    let show_destination_route = move |selection| {
        destination_route.set_label(
            if selection == 2 || (selection == 0 && existing_selective) {
                "Listed destinations use the VPN. Everything else goes directly."
            } else {
                "Listed destinations bypass the VPN. Everything else uses the VPN."
            },
        );
    };
    show_destination_route(mode.selected());
    mode.connect_selected_notify(move |field| show_destination_route(field.selected()));
    exclusions.fill(&snapshot, "exclusions");
    included.fill(&snapshot, "included_routes");
    excluded.fill(&snapshot, "excluded_routes");
    fill_bool(&kill, &snapshot, "killswitch_enabled");
    fill_bool(&system_dns, &snapshot, "change_system_dns");
    fill_bool(&early_ack, &snapshot, "exclusions_tcp_early_ack_enabled");
    let feedback = message(&content, "");
    let save = Button::with_label("Save routing");
    content.append(&save);
    let dialog = window(parent, &content, "Routing rules");
    let weak_dialog = dialog.downgrade();
    let weak_content = content.downgrade();
    save.connect_clicked(move |_| {
        let mut patch = Table::new();
        if !managed {
            add_choice(&mut patch, "vpn_mode", &mode, &["general", "selective"]);
            exclusions.add(&mut patch, "exclusions");
        }
        included.add(&mut patch, "included_routes");
        excluded.add(&mut patch, "excluded_routes");
        add_bool(&mut patch, "killswitch_enabled", &kill);
        add_bool(&mut patch, "change_system_dns", &system_dns);
        add_bool(&mut patch, "exclusions_tcp_early_ack_enabled", &early_ack);
        patch.retain(|key, value| snapshot.get(key) != Some(value));
        if patch
            .get("included_routes")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
        {
            feedback.set_label("Included routes must not be empty.");
            return;
        }
        if !patch.is_empty() {
            add_routing_version(&mut patch, &snapshot);
        }
        let (Some(dialog), Some(content)) = (weak_dialog.upgrade(), weak_content.upgrade()) else {
            return;
        };
        submit(&dialog, &content, &feedback, &id, patch, on_changed.clone());
    });
    dialog.present();
}
