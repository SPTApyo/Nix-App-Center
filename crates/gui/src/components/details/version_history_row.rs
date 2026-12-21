//! A version of an app: its number, its date and, when known, its notes.

use gtk::prelude::*;

use crate::i18n::t;
use crate::ui::{self, space, Tone};

/// What a version row shows.
#[derive(Default)]
pub struct Version<'a> {
    pub number: &'a str,
    /// The date, and where the version comes from.
    pub detail: String,
    pub badge: Option<(String, Tone)>,
    pub notes: Option<&'a str>,
    /// The most lines of notes; the rest is cut.
    pub lines: Option<i32>,
    /// The full release notes.
    pub url: Option<&'a str>,
    pub action: Option<gtk::Button>,
}

/// The row of `version`.
pub fn row(version: Version) -> gtk::ListBoxRow {
    let title = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
    title.append(&ui::heading(version.number));
    if let Some((text, tone)) = &version.badge {
        title.append(&ui::badge(text, *tone));
    }
    let titles = gtk::Box::new(gtk::Orientation::Vertical, space::XXS);
    titles.set_hexpand(true);
    titles.set_valign(gtk::Align::Center);
    titles.append(&title);
    if !version.detail.is_empty() {
        titles.append(&ui::dim_label(&version.detail));
    }

    let head = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
    head.append(&titles);
    if let Some(url) = version.url.filter(|u| !u.is_empty()) {
        let link = ui::icon_button("external-link-symbolic", &t("Release Notes"));
        let url = url.to_string();
        link.connect_clicked(move |_| crate::util::open_uri(&url));
        head.append(&link);
    }
    if let Some(button) = &version.action {
        head.append(button);
    }

    let body = gtk::Box::new(gtk::Orientation::Vertical, space::S);
    body.add_css_class("version-row");
    body.append(&head);
    if let Some(notes) = version.notes.map(str::trim).filter(|n| !n.is_empty()) {
        let label = gtk::Label::new(Some(notes));
        label.set_xalign(0.0);
        label.set_wrap(true);
        if let Some(lines) = version.lines {
            label.set_lines(lines);
            label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        }
        body.append(&label);
    }
    let row = gtk::ListBoxRow::new();
    row.set_selectable(false);
    row.set_activatable(false);
    row.set_child(Some(&body));
    row
}
