//! Native profile editor. Secrets never enter a subprocess command line.
use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Button, CheckButton, Entry, TextView, Window};

use crate::profile::Profile;

const PROTOCOLS: &[&str] = &["http2", "http3", "auto"];
const PROTOCOL_LABELS: &[&str] = &["HTTP/2", "QUIC", "Auto"];
const TLS_PROFILES: &[&str] = &[
    "chrome",
    "chrome_canary",
    "safari",
    "firefox",
    "okhttp",
    "openssl",
    "boringssl",
];
const TLS_LABELS: &[&str] = &[
    "Chrome",
    "Chrome Canary",
    "Safari",
    "Firefox",
    "OkHttp",
    "OpenSSL",
    "BoringSSL",
];

fn entry(form: &gtk::Box, label: &str, secret: bool) -> Entry {
    let title = gtk::Label::new(Some(label));
    title.set_xalign(0.0);
    form.append(&title);
    let field = Entry::new();
    field.set_visibility(!secret);
    if secret {
        field.set_input_purpose(gtk::InputPurpose::Password);
    }
    form.append(&field);
    field
}

fn select(form: &gtk::Box, label: &str, values: &[&str]) -> gtk::DropDown {
    let title = gtk::Label::new(Some(label));
    title.set_xalign(0.0);
    form.append(&title);
    let field = gtk::DropDown::from_strings(values);
    form.append(&field);
    field
}

fn choose(field: &gtk::DropDown, options: &[&str], value: &str) {
    let position = options.iter().position(|item| *item == value).unwrap_or(0);
    field.set_selected(position as u32);
}

fn split(value: &str) -> Vec<String> {
    value
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

struct Fields {
    name: Entry,
    hostname: Entry,
    addresses: Entry,
    username: Entry,
    password: Entry,
    protocol: gtk::DropDown,
    tls_profile: gtk::DropDown,
    custom_sni: Entry,
    dns: TextView,
    certificate: Rc<RefCell<String>>,
    certificate_status: gtk::Label,
    import_certificate: Button,
    remove_certificate: Button,
    auth_type: gtk::DropDown,
    client_random: Entry,
    auth_key: Entry,
    ipv6: CheckButton,
    skip_verification: CheckButton,
    anti_dpi: CheckButton,
}

impl Fields {
    fn new(
        form: &gtk::Box,
        catalog: &trusttunnel_gui::routing::Catalog,
    ) -> (Self, gtk::DropDown, Vec<String>) {
        let name = entry(form, "Server name", false);
        let addresses = entry(form, "Address", false);
        let hostname = entry(form, "Domain name from server certificate", false);
        let username = entry(form, "Username", false);
        let password = entry(form, "Password", true);
        let reveal = CheckButton::with_label("Show password");
        form.append(&reveal);
        let weak_password = password.downgrade();
        reveal.connect_toggled(move |button| {
            if let Some(password) = weak_password.upgrade() {
                password.set_visibility(button.is_active());
            }
        });
        let (routing, routing_ids) = crate::routing_dialog::selector(
            form,
            catalog,
            &trusttunnel_gui::routing::Assignment::Default,
            false,
        );
        let dns_label = gtk::Label::new(Some("DNS server addresses, one per line"));
        dns_label.set_xalign(0.0);
        form.append(&dns_label);
        let dns = TextView::new();
        dns.set_wrap_mode(gtk::WrapMode::WordChar);
        let dns_scroll = gtk::ScrolledWindow::builder()
            .min_content_height(70)
            .child(&dns)
            .build();
        form.append(&dns_scroll);
        let advanced = gtk::Expander::new(Some("Advanced"));
        let extra = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let protocol = select(&extra, "Protocol", PROTOCOL_LABELS);
        let tls_profile = select(&extra, "TLS fingerprint", TLS_LABELS);
        let custom_sni = entry(&extra, "Custom SNI", false);
        let auth_type = select(
            &extra,
            "TLS authentication type",
            &["Client Random", "Client Random auth key"],
        );
        let client_random = entry(&extra, "Client Random, hex sequence", true);
        let auth_key = entry(&extra, "Client Random auth key, hex sequence", true);
        let random_label = client_random.prev_sibling();
        let key_label = auth_key.prev_sibling();
        let weak_random = client_random.downgrade();
        let weak_key = auth_key.downgrade();
        let weak_random_label = random_label.as_ref().map(|label| label.downgrade());
        let weak_key_label = key_label.as_ref().map(|label| label.downgrade());
        let update_auth = move |selection: u32| {
            if let Some(field) = weak_random.upgrade() {
                field.set_visible(selection == 0);
            }
            if let Some(field) = weak_key.upgrade() {
                field.set_visible(selection == 1);
            }
            if let Some(label) = weak_random_label.as_ref().and_then(|label| label.upgrade()) {
                label.set_visible(selection == 0);
            }
            if let Some(label) = weak_key_label.as_ref().and_then(|label| label.upgrade()) {
                label.set_visible(selection == 1);
            }
        };
        update_auth(0);
        auth_type.connect_selected_notify(move |field| update_auth(field.selected()));
        let cert_label = gtk::Label::new(Some("Self-signed certificate, PEM file"));
        cert_label.set_xalign(0.0);
        extra.append(&cert_label);
        let certificate = Rc::new(RefCell::new(String::new()));
        let certificate_status = gtk::Label::new(Some("No certificate imported"));
        certificate_status.set_xalign(0.0);
        extra.append(&certificate_status);
        let import_certificate = Button::with_label("Import PEM…");
        let remove_certificate = Button::with_label("Remove certificate");
        extra.append(&import_certificate);
        extra.append(&remove_certificate);
        let ipv6 = CheckButton::with_label("Allow IPv6 connections via the server");
        let skip_verification =
            CheckButton::with_label("Disable certificate verification (unsafe)");
        let anti_dpi = CheckButton::with_label("Anti-DPI (imported compatibility option)");
        extra.append(&ipv6);
        extra.append(&skip_verification);
        extra.append(&anti_dpi);
        skip_verification.set_visible(false);
        anti_dpi.set_visible(false);
        advanced.set_child(Some(&extra));
        form.append(&advanced);
        let fields = Self {
            name,
            hostname,
            addresses,
            username,
            password,
            protocol,
            tls_profile,
            custom_sni,
            dns,
            certificate,
            certificate_status,
            import_certificate,
            remove_certificate,
            auth_type,
            client_random,
            auth_key,
            ipv6,
            skip_verification,
            anti_dpi,
        };
        fields.fill(&Profile::default());
        (fields, routing, routing_ids)
    }

    fn fill(&self, profile: &Profile) {
        self.name.set_text(&profile.name);
        self.hostname.set_text(&profile.hostname);
        self.addresses.set_text(&profile.addresses.join(", "));
        self.username.set_text(&profile.username);
        self.password.set_text(&profile.password);
        choose(&self.protocol, PROTOCOLS, &profile.protocol);
        choose(&self.tls_profile, TLS_PROFILES, &profile.tls_profile);
        self.custom_sni.set_text(&profile.custom_sni);
        self.dns.buffer().set_text(&profile.dns.join("\n"));
        *self.certificate.borrow_mut() = profile.certificate.clone();
        self.certificate_status
            .set_label(if profile.certificate.is_empty() {
                "No certificate imported"
            } else {
                "Certificate loaded from link"
            });
        self.client_random.set_text(&profile.client_random);
        self.auth_key.set_text(&profile.auth_key);
        let use_key = !profile.auth_key.is_empty();
        self.auth_type.set_selected(u32::from(use_key));
        let show_random = !use_key || !profile.client_random.is_empty();
        self.client_random.set_visible(show_random);
        self.auth_key.set_visible(use_key);
        if let Some(label) = self.client_random.prev_sibling() {
            label.set_visible(show_random);
        }
        if let Some(label) = self.auth_key.prev_sibling() {
            label.set_visible(use_key);
        }
        self.ipv6.set_active(profile.ipv6);
        self.skip_verification.set_active(profile.skip_verification);
        self.anti_dpi.set_active(profile.anti_dpi);
        self.skip_verification
            .set_visible(profile.skip_verification);
        self.anti_dpi.set_visible(profile.anti_dpi);
    }

    fn read(&self) -> Profile {
        let buffer = self.dns.buffer();
        let dns = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
        Profile {
            name: self.name.text().to_string(),
            hostname: self.hostname.text().to_string(),
            addresses: split(&self.addresses.text()),
            username: self.username.text().to_string(),
            password: self.password.text().to_string(),
            protocol: PROTOCOLS[self.protocol.selected() as usize].into(),
            tls_profile: TLS_PROFILES[self.tls_profile.selected() as usize].into(),
            custom_sni: self.custom_sni.text().to_string(),
            dns: split(&dns),
            certificate: self.certificate.borrow().clone(),
            // Read each widget's own visibility, even when Advanced is collapsed.
            client_random: if WidgetExt::is_visible(&self.client_random) {
                self.client_random.text().to_string()
            } else {
                String::new()
            },
            auth_key: if WidgetExt::is_visible(&self.auth_key) {
                self.auth_key.text().to_string()
            } else {
                String::new()
            },
            ipv6: self.ipv6.is_active(),
            skip_verification: self.skip_verification.is_active(),
            anti_dpi: self.anti_dpi.is_active(),
        }
    }
}

pub fn open(
    parent: &impl IsA<Window>,
    catalog: trusttunnel_gui::routing::Catalog,
    on_saved: impl Fn() + 'static,
) {
    let on_saved = std::rc::Rc::new(on_saved);
    let form = gtk::Box::new(gtk::Orientation::Vertical, 8);
    form.set_margin_top(16);
    form.set_margin_bottom(16);
    form.set_margin_start(20);
    form.set_margin_end(20);

    let link = entry(&form, "TrustTunnel link (tt://)", false);
    link.set_tooltip_text(Some(
        "The link may contain VPN credentials. Do not share it.",
    ));
    link.set_placeholder_text(Some("Paste a link or enter the fields below"));
    let decode = Button::with_label("Load from link");
    form.append(&decode);
    form.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let (fields, routing, routing_ids) = Fields::new(&form, &catalog);
    let fields = std::rc::Rc::new(fields);
    let revision = catalog.revision();

    let feedback = gtk::Label::new(None);
    feedback.set_wrap(true);
    feedback.set_xalign(0.0);
    form.append(&feedback);
    let save = Button::with_label("Save profile");
    form.append(&save);
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&form)
        .build();
    let window = Window::builder()
        .title("New VPN profile")
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .default_width(460)
        .default_height(620)
        .child(&scroll)
        .build();

    {
        let weak_window = window.downgrade();
        let certificate = fields.certificate.clone();
        let status = fields.certificate_status.clone();
        fields.import_certificate.connect_clicked(move |_| {
            let Some(window) = weak_window.upgrade() else {
                return;
            };
            let certificate = certificate.clone();
            let status = status.clone();
            gtk::glib::MainContext::default().spawn_local(async move {
                let picker = gtk::FileDialog::builder()
                    .title("Import PEM certificate")
                    .build();
                if let Ok(file) = picker.open_future(Some(&window)).await {
                    match file
                        .path()
                        .as_deref()
                        .map(crate::profile_edit::load_certificate)
                    {
                        Some(Ok(text)) => {
                            *certificate.borrow_mut() = text;
                            status.set_label("New certificate selected");
                        }
                        _ => status.set_label("Choose a local PEM certificate under 64 KiB."),
                    }
                }
            });
        });
    }
    {
        let certificate = fields.certificate.clone();
        let status = fields.certificate_status.clone();
        fields.remove_certificate.connect_clicked(move |_| {
            certificate.borrow_mut().clear();
            status.set_label("No certificate imported");
        });
    }
    {
        let fields = fields.clone();
        let feedback = feedback.clone();
        decode.connect_clicked(move |_| match Profile::from_link(&link.text()) {
            Ok(profile) => {
                fields.fill(&profile);
                if profile.skip_verification {
                    feedback.set_label("Warning: this link disables certificate verification. Review Advanced settings.");
                } else if !profile.auth_key.is_empty() && !profile.client_random.is_empty() {
                    feedback.set_label("Link contains both TLS authentication values. Both are retained until you choose another type.");
                } else {
                    feedback.set_label("Link loaded. Review the fields and save.");
                }
            }
            Err(message) => feedback.set_label(message),
        });
    }

    let weak_window = window.downgrade();
    let weak_form = form.downgrade();
    save.connect_clicked(move |_| {
        let Some(assignment) = routing_ids.get(routing.selected() as usize).cloned() else {
            return;
        };
        let bytes = match fields.read().to_config() {
            Ok(bytes) => bytes,
            Err(message) => {
                feedback.set_label(message);
                return;
            }
        };
        let (Some(window), Some(form)) = (weak_window.upgrade(), weak_form.upgrade()) else {
            return;
        };
        form.set_sensitive(false);
        let feedback = feedback.clone();
        let on_saved = on_saved.clone();
        gtk::glib::MainContext::default().spawn_local(async move {
            let message = crate::config_import::install(bytes, &assignment, revision).await;
            form.set_sensitive(true);
            match message {
                Ok(message) => {
                    if let Some(parent) = window.transient_for() {
                        gtk::AlertDialog::builder()
                            .message(message)
                            .modal(true)
                            .build()
                            .show(Some(&parent));
                    }
                    on_saved();
                    window.close();
                }
                Err(message) => feedback.set_label(message),
            }
        });
    });
    window.present();
}
