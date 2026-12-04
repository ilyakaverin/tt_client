//! Routing choices shared by the new and existing VPN profile forms.
use gtk::prelude::*;
use gtk::{Button, DropDown, Label, TextView, Window};
use trusttunnel_gui::routing::{Assignment, Catalog, DefaultRoute, Ruleset};

pub fn selector(
    form: &gtk::Box,
    catalog: &Catalog,
    current: &Assignment,
    include_custom: bool,
) -> (DropDown, Vec<String>) {
    let label = Label::new(Some("Routing profile"));
    label.set_xalign(0.0);
    form.append(&label);
    let mut names = vec!["Default"];
    let mut ids = vec!["default".into()];
    if include_custom {
        names.push("Custom (keep current rules)");
        ids.push("custom".into());
    }
    for (id, ruleset) in catalog.rulesets() {
        names.push(&ruleset.name);
        ids.push(id.clone());
    }
    let selected = match current {
        Assignment::Default => "default",
        Assignment::Custom => "custom",
        Assignment::Named(id) => id,
    };
    let field = DropDown::from_strings(&names);
    field.set_selected(ids.iter().position(|id| id == selected).unwrap_or(0) as u32);
    form.append(&field);
    (field, ids)
}

fn text_area(form: &gtk::Box, title: &str) -> TextView {
    let label = Label::new(Some(title));
    label.set_xalign(0.0);
    form.append(&label);
    let text = TextView::new();
    text.set_wrap_mode(gtk::WrapMode::WordChar);
    let scroll = gtk::ScrolledWindow::builder()
        .min_content_height(100)
        .vexpand(true)
        .child(&text)
        .build();
    form.append(&scroll);
    text
}

fn lines(view: &TextView) -> Vec<String> {
    let buffer = view.buffer();
    buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), false)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn open(parent: &Window, catalog: Catalog, has_current: bool) -> Window {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(16);
    content.set_margin_end(16);
    let mut ids = vec![String::new(), String::new()];
    let mut names = vec!["New routing profile", "Preset · .ru and .рф direct"];
    for (id, ruleset) in catalog.rulesets() {
        ids.push(id.clone());
        names.push(&ruleset.name);
    }
    let assigned = catalog.selected_assignment();
    let initial = match assigned {
        Assignment::Named(id) => ids.iter().position(|item| item == id).unwrap_or(0) as u32,
        _ => 0,
    };
    let chooser = DropDown::from_strings(&names);
    if has_current {
        let current = match assigned {
            Assignment::Custom => "Custom",
            Assignment::Default => "Default",
            Assignment::Named(id) => &catalog.rulesets()[id].name,
        };
        let label = Label::new(Some(&format!("Selected VPN uses {current}")));
        label.set_wrap(true);
        label.set_xalign(0.0);
        content.append(&label);
    }
    content.append(&chooser);
    let name_label = Label::new(Some("Name"));
    name_label.set_xalign(0.0);
    content.append(&name_label);
    let name = gtk::Entry::new();
    content.append(&name);
    let mode_label = Label::new(Some("Default route"));
    mode_label.set_xalign(0.0);
    content.append(&mode_label);
    let mode = DropDown::from_strings(&["Through VPN", "Direct"]);
    content.append(&mode);
    let vpn = text_area(&content, "Through VPN, one domain, IP or CIDR per line");
    let bypass = text_area(&content, "Direct, one domain, IP or CIDR per line");
    let detail = Label::new(None);
    detail.set_wrap(true);
    detail.set_xalign(0.0);
    content.append(&detail);
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let save = Button::with_label("Save ruleset");
    let apply = Button::with_label("Use for selected VPN");
    apply.set_visible(has_current);
    apply.set_sensitive(false);
    let delete = Button::with_label("Delete");
    buttons.append(&save);
    buttons.append(&delete);
    buttons.append(&apply);
    content.append(&buttons);
    let feedback = Label::new(None);
    feedback.set_wrap(true);
    feedback.set_xalign(0.0);
    content.append(&feedback);
    let window = Window::builder()
        .title("Routing profiles")
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .default_width(480)
        .default_height(500)
        .child(&content)
        .build();

    let show_mode = |label: &Label, selection| {
        label.set_label(if selection == 0 {
            "The Direct list applies in this mode. The Through VPN list is kept for Direct mode."
        } else {
            "The Through VPN list applies in this mode. The Direct list is kept for Through VPN mode."
        });
    };
    show_mode(&detail, mode.selected());
    mode.connect_selected_notify(move |field| show_mode(&detail, field.selected()));

    delete.set_sensitive(false);
    {
        let (ids, name, mode, vpn, bypass, delete) = (
            ids.clone(),
            name.clone(),
            mode.clone(),
            vpn.clone(),
            bypass.clone(),
            delete.downgrade(),
        );
        let catalog = catalog.clone();
        let apply = apply.downgrade();
        let feedback = feedback.clone();
        let preset = Ruleset {
            name: ".ru and .рф direct".into(),
            default_route: DefaultRoute::Vpn,
            vpn: Vec::new(),
            bypass: vec!["*.ru".into(), "*.xn--p1ai".into()],
        };
        chooser.connect_selected_notify(move |field| {
            let id = ids.get(field.selected() as usize);
            let selected = id.and_then(|id| catalog.rulesets().get(id));
            let rules = selected.or_else(|| (field.selected() == 1).then_some(&preset));
            name.set_text(rules.map_or("", |rule| &rule.name));
            mode.set_selected(u32::from(
                rules.is_some_and(|rule| rule.default_route == DefaultRoute::Direct),
            ));
            vpn.buffer()
                .set_text(&rules.map_or_else(String::new, |rule| rule.vpn.join("\n")));
            bypass
                .buffer()
                .set_text(&rules.map_or_else(String::new, |rule| rule.bypass.join("\n")));
            if let Some(delete) = delete.upgrade() {
                delete.set_sensitive(selected.is_some());
            }
            if let Some(apply) = apply.upgrade() {
                let already_applied = matches!(
                    catalog.selected_assignment(),
                    Assignment::Named(applied) if Some(applied) == id
                );
                apply.set_sensitive(selected.is_some() && !already_applied);
            }
            feedback.set_label("");
        });
    }
    chooser.set_selected(initial);
    {
        let (window, content, chooser, feedback, ids) = (
            window.downgrade(),
            content.downgrade(),
            chooser.clone(),
            feedback.clone(),
            ids.clone(),
        );
        let revision = catalog.revision();
        let selected = catalog.selected().unwrap_or("").to_owned();
        apply.connect_clicked(move |_| {
            let Some(id) = ids
                .get(chooser.selected() as usize)
                .filter(|id| !id.is_empty())
            else {
                return;
            };
            let (Some(window), Some(content)) = (window.upgrade(), content.upgrade()) else {
                return;
            };
            let patch = toml::Table::from_iter([
                ("routing_assignment".into(), id.clone().into()),
                ("routing_revision".into(), revision.into()),
                ("routing_selected".into(), selected.clone().into()),
            ]);
            let Ok(patch) = toml::to_string(&patch) else {
                feedback.set_label("Cannot encode the routing assignment.");
                return;
            };
            content.set_sensitive(false);
            let feedback = feedback.clone();
            gtk::glib::MainContext::default().spawn_local(async move {
                match crate::config_import::edit("current", &patch).await {
                    Ok(()) => window.close(),
                    Err(error) => {
                        feedback.set_label(error);
                        content.set_sensitive(true);
                    }
                }
            });
        });
    }
    {
        let (window, content, chooser, feedback) = (
            window.downgrade(),
            content.downgrade(),
            chooser.clone(),
            feedback.clone(),
        );
        let ids = ids.clone();
        let revision = catalog.revision();
        save.connect_clicked(move |_| {
            let Some(id) = ids.get(chooser.selected() as usize) else {
                return;
            };
            let rule = Ruleset {
                name: name.text().trim().into(),
                default_route: if mode.selected() == 0 {
                    DefaultRoute::Vpn
                } else {
                    DefaultRoute::Direct
                },
                vpn: lines(&vpn),
                bypass: lines(&bypass),
            };
            let mut request = rule.to_table();
            if Ruleset::from_table(request.clone()).is_err() {
                feedback.set_label("Enter a name and unique valid destinations in each list.");
                return;
            }
            request.insert("operation".into(), "put".into());
            request.insert("id".into(), id.clone().into());
            request.insert("revision".into(), revision.into());
            if let (Some(window), Some(content)) = (window.upgrade(), content.upgrade()) {
                submit(window, content, feedback.clone(), request, false);
            }
        });
    }
    {
        let (window, content) = (window.downgrade(), content.downgrade());
        delete.connect_clicked(move |_| {
            let Some(id) = ids
                .get(chooser.selected() as usize)
                .filter(|id| !id.is_empty())
            else {
                return;
            };
            let request = toml::Table::from_iter([
                ("operation".into(), "delete".into()),
                ("id".into(), id.clone().into()),
                ("revision".into(), catalog.revision().into()),
            ]);
            if let (Some(window), Some(content)) = (window.upgrade(), content.upgrade()) {
                submit(window, content, feedback.clone(), request, true);
            }
        });
    }
    window.present();
    window
}

fn submit(window: Window, content: gtk::Box, feedback: Label, request: toml::Table, delete: bool) {
    content.set_sensitive(false);
    gtk::glib::MainContext::default().spawn_local(async move {
        if delete {
            let dialog = gtk::AlertDialog::builder()
                .message("Delete routing profile?")
                .buttons(["Cancel", "Delete"])
                .cancel_button(0)
                .default_button(0)
                .modal(true)
                .build();
            if !matches!(dialog.choose_future(Some(&window)).await, Ok(1)) {
                content.set_sensitive(true);
                return;
            }
        }
        match crate::config_import::edit_routing(&request).await {
            Ok(()) => window.close(),
            Err(error) => {
                feedback.set_label(error);
                content.set_sensitive(true);
            }
        }
    });
}
