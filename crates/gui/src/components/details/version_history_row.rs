//! A release row: version, date, notes, and a badge on the version Nix gives.

use gtk::prelude::*;

use crate::i18n::t;
use crate::ui::{self, space, Tone};
use crate::util::format_relative;

/// Row body; `badge` labels the version Nix gives ("Installed", "Available").
fn body(
    version: &str,
    timestamp: i64,
    description: Option<&str>,
    badge: Option<(&str, Tone)>,
    url: Option<&str>,
) -> gtk::Box {
    let vb = gtk::Box::new(gtk::Orientation::Vertical, 0);
    ui::pad_panel(&vb);
    vb.set_valign(gtk::Align::Start);
    vb.set_hexpand(true);

    let head = gtk::Box::new(gtk::Orientation::Horizontal, space::S);

    head.append(&ui::heading(&t("Version {}").replace("{}", version)));

    if let Some((text, tone)) = badge {
        head.append(&ui::badge(text, tone));
    }

    let date = gtk::Label::new(Some(&format_relative(timestamp)));
    date.set_hexpand(true);
    date.set_xalign(1.0);
    date.add_css_class("dim-label");
    head.append(&date);
    if let Some(url) = url.filter(|u| !u.is_empty()) {
        let link = ui::icon_button("external-link-symbolic", &t("Release Notes"));
        let url = url.to_string();
        link.connect_clicked(move |_| {
            crate::util::open_uri(&url);
        });
        head.append(&link);
    }
    vb.append(&head);

    match description.filter(|s| !s.trim().is_empty()) {
        Some(desc) => {
            let body = gtk::Label::new(Some(desc));
            body.set_margin_top(space::XS);
            body.set_xalign(0.0);
            body.set_wrap(true);
            vb.append(&body);
        }
        None => {
            let none = ui::dim_label(&t("No details for this version."));
            none.set_margin_top(space::XS);
            vb.append(&none);
        }
    }
    vb
}

/// The release row.
pub fn row(
    version: &str,
    timestamp: i64,
    description: Option<&str>,
    badge: Option<(&str, Tone)>,
    url: Option<&str>,
) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_selectable(false);
    row.set_activatable(false);
    row.set_child(Some(&body(version, timestamp, description, badge, url)));
    row
}
