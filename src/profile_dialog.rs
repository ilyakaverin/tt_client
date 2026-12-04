//! Native profile editor. Secrets never enter a subprocess command line.
use gtk::prelude::*;
use gtk::{Button, CheckButton, Entry, TextView, Window};

use crate::profile::Profile;

const PROTOCOLS: &[&str] = &["http2", "http3", "auto"];
const TLS_PROFILES: &[&str] = &[
    "chrome",
    "chrome_canary",
    "safari",
    "firefox",
    "okhttp",
    "openssl",
    "boringssl",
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
        .split(',')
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
    dns: Entry,
    certificate: TextView,
    client_random: Entry,
    auth_key: Entry,
    ipv6: CheckButton,
    skip_verification: CheckButton,
    anti_dpi: CheckButton,
}

impl Fields {
    fn new(form: &gtk::Box) -> Self {
        let name = entry(form, "Profile name", false);
        let hostname = entry(form, "Server hostname", false);
        let addresses = entry(form, "Addresses (host:port, comma separated)", false);
        let username = entry(form, "Username", false);
        let password = entry(form, "Password", true);
        let advanced = gtk::Expander::new(Some("Advanced settings"));
        let extra = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let protocol = select(&extra, "Protocol", PROTOCOLS);
        let tls_profile = select(&extra, "TLS profile", TLS_PROFILES);
        let custom_sni = entry(&extra, "Custom SNI", false);
        let dns = entry(&extra, "DNS upstreams (comma separated)", false);
        let client_random = entry(&extra, "TLS client random prefix[/mask]", true);
        let auth_key = entry(&extra, "TLS client random authentication key", true);
        let cert_label = gtk::Label::new(Some("Certificate (PEM, optional)"));
        cert_label.set_xalign(0.0);
        extra.append(&cert_label);
        let certificate = TextView::new();
        certificate.set_monospace(true);
        let cert_scroll = gtk::ScrolledWindow::builder()
            .min_content_height(100)
            .child(&certificate)
            .build();
        extra.append(&cert_scroll);
        let ipv6 = CheckButton::with_label("Endpoint supports IPv6");
        let skip_verification =
            CheckButton::with_label("Disable certificate verification (unsafe)");
        let anti_dpi = CheckButton::with_label("Anti-DPI");
        for field in [&ipv6, &skip_verification, &anti_dpi] {
            extra.append(field);
        }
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
            client_random,
            auth_key,
            ipv6,
            skip_verification,
            anti_dpi,
        };
        fields.fill(&Profile::default());
        fields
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
        self.dns.set_text(&profile.dns.join(", "));
        self.certificate.buffer().set_text(&profile.certificate);
        self.client_random.set_text(&profile.client_random);
        self.auth_key.set_text(&profile.auth_key);
        self.ipv6.set_active(profile.ipv6);
        self.skip_verification.set_active(profile.skip_verification);
        self.anti_dpi.set_active(profile.anti_dpi);
    }

    fn read(&self) -> Profile {
        let buffer = self.certificate.buffer();
        Profile {
            name: self.name.text().to_string(),
            hostname: self.hostname.text().to_string(),
            addresses: split(&self.addresses.text()),
            username: self.username.text().to_string(),
            password: self.password.text().to_string(),
            protocol: PROTOCOLS[self.protocol.selected() as usize].into(),
            tls_profile: TLS_PROFILES[self.tls_profile.selected() as usize].into(),
            custom_sni: self.custom_sni.text().to_string(),
            dns: split(&self.dns.text()),
            certificate: buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), true)
                .to_string(),
            client_random: self.client_random.text().to_string(),
            auth_key: self.auth_key.text().to_string(),
            ipv6: self.ipv6.is_active(),
            skip_verification: self.skip_verification.is_active(),
            anti_dpi: self.anti_dpi.is_active(),
        }
    }
}

pub fn open(parent: &impl IsA<Window>, on_saved: impl Fn() + 'static) {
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
    let fields = std::rc::Rc::new(Fields::new(&form));
    let notice = gtk::Label::new(Some(
        "New profiles use system-wide VPN routing by default. An existing connection is not replaced.",
    ));
    notice.set_wrap(true);
    notice.set_xalign(0.0);
    form.append(&notice);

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
        let fields = fields.clone();
        let feedback = feedback.clone();
        decode.connect_clicked(move |_| match Profile::from_link(&link.text()) {
            Ok(profile) => {
                fields.fill(&profile);
                if profile.skip_verification {
                    feedback.set_label("Warning: this link disables certificate verification. Review Advanced settings.");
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
            let message = crate::config_import::install(bytes).await;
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
