//! Raised surfaces: cards, notices and code.

use gtk::prelude::*;

use super::{heading, space};

/// A card with the padding every card has.
pub fn card(orientation: gtk::Orientation, spacing: i32) -> gtk::Box {
    let card = gtk::Box::new(orientation, spacing);
    card.add_css_class("card");
    card.add_css_class("padded");
    card
}

/// A small card: an app or a part of the system, and a word about it in
/// `tone` (success, error or dim-label).
pub fn mini_card(icon: &impl IsA<gtk::Widget>, name: &str, detail: &str, tone: &str) -> gtk::Box {
    let line = |text: &str, class: &str| {
        let label = gtk::Label::new(Some(text));
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        label.add_css_class(class);
        label
    };
    let detail = line(detail, "caption");
    detail.add_css_class(tone);
    let text = gtk::Box::new(gtk::Orientation::Vertical, 0);
    text.append(&line(name, "heading"));
    text.append(&detail);
    let card = card(gtk::Orientation::Horizontal, space::S);
    card.add_css_class("compact");
    card.append(icon);
    card.append(&text);
    card
}

/// How serious a notice is.
#[derive(Clone, Copy, PartialEq)]
pub enum Notice {
    Info,
    Warning,
}

/// A tinted card: a title, an explanation, then an action when there is one.
pub fn notice(kind: Notice, title: &str, text: &str, action: Option<&gtk::Button>) -> gtk::Box {
    let notice = card(gtk::Orientation::Vertical, space::XS);
    notice.add_css_class(match kind {
        Notice::Info => "info",
        Notice::Warning => "warning",
    });
    let title = heading(title);
    title.set_xalign(0.5);
    let text = gtk::Label::new(Some(text));
    text.set_justify(gtk::Justification::Center);
    text.set_wrap(true);
    text.set_selectable(true);
    // Focused, it would select all its text.
    text.set_focusable(false);
    notice.append(&title);
    notice.append(&text);
    if let Some(button) = action {
        button.set_halign(gtk::Align::Center);
        button.set_margin_top(space::XS);
        notice.append(button);
    }
    notice
}

/// Code to read or copy, wrapped.
pub fn code_block(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("card");
    label.add_css_class("code");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label.set_selectable(true);
    label.set_focusable(false);
    label
}

/// Code in a view that scrolls: a log, a diff or an editor.
pub fn code_view(buffer: &gtk::TextBuffer, editable: bool) -> gtk::ScrolledWindow {
    let view = gtk::TextView::with_buffer(buffer);
    view.add_css_class("code");
    view.set_editable(editable);
    view.set_cursor_visible(editable);
    view.set_monospace(true);
    view.set_top_margin(space::S);
    view.set_bottom_margin(space::S);
    view.set_left_margin(space::S);
    view.set_right_margin(space::S);
    let scroller = gtk::ScrolledWindow::builder()
        .child(&view)
        .hexpand(true)
        .vexpand(true)
        .build();
    scroller.add_css_class("card");
    scroller
}
