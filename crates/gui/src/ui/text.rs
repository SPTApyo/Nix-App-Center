//! Text levels: a section's title, a heading inside it, dimmed text.

use gtk::prelude::*;

/// The title of a page's section.
pub fn section_title(text: &str) -> gtk::Label {
    leveled(text, "title-4")
}

/// A heading inside a section, a card or a panel.
pub fn heading(text: &str) -> gtk::Label {
    leveled(text, "heading")
}

/// Secondary text, wrapped.
pub fn dim_label(text: &str) -> gtk::Label {
    leveled(text, "dim-label")
}

fn leveled(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class(class);
    label.set_xalign(0.0);
    label.set_wrap(true);
    label
}
