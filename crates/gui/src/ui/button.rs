//! Buttons. A page or a panel has pills; rows and header bars, which are
//! dense, have plain buttons; an icon alone is flat and says what it does in
//! its tooltip.

use gtk::prelude::*;

/// What a button does to the user's machine.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Plain,
    /// Beside a more useful one, or a link to another view.
    Flat,
    /// The action the view is for: one at most.
    Suggested,
    /// Deletes something.
    Destructive,
}

impl Kind {
    fn apply(self, button: &impl IsA<gtk::Widget>) {
        match self {
            Kind::Plain => {}
            Kind::Flat => button.add_css_class("flat"),
            Kind::Suggested => button.add_css_class("suggested-action"),
            Kind::Destructive => button.add_css_class("destructive-action"),
        }
    }
}

/// A pill, for a page or a panel. `label` holds the mnemonic.
pub fn action(label: &str, kind: Kind) -> gtk::Button {
    let button = gtk::Button::with_mnemonic(label);
    button.add_css_class("pill");
    button.set_valign(gtk::Align::Center);
    kind.apply(&button);
    button
}

/// A button of a row or a header bar. `label` holds the mnemonic.
pub fn row_button(label: &str, kind: Kind) -> gtk::Button {
    let button = gtk::Button::with_mnemonic(label);
    button.set_valign(gtk::Align::Center);
    kind.apply(&button);
    button
}

/// An icon alone.
pub fn icon_button(name: &str, tooltip: &str) -> gtk::Button {
    let button = gtk::Button::from_icon_name(name);
    button.add_css_class("flat");
    button.set_valign(gtk::Align::Center);
    button.set_tooltip_text(Some(tooltip));
    button
}

/// A flat button with an icon and a label, for a secondary action.
pub fn icon_label(name: &str, label: &str) -> gtk::Button {
    let content = adw::ButtonContent::builder()
        .icon_name(name)
        .label(label)
        .use_underline(true)
        .build();
    let button = gtk::Button::builder().child(&content).build();
    button.add_css_class("flat");
    button.set_valign(gtk::Align::Center);
    button
}
