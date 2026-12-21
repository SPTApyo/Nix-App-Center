//! The Settings page: those of Nix App Center, then the options of the
//! user's own configuration, in one list.

use crate::components::sidebar::Pages;
use crate::i18n::t;
use crate::views::{preferences, system_settings};

/// The page, and what opens one of its categories.
pub struct Settings {
    pub widget: adw::ToastOverlay,
    pub pages: Pages,
}

pub fn page() -> Settings {
    let pages = Pages::new(|group| match group {
        preferences::GROUP => "Nix App Center".to_string(),
        _ => t("This Computer"),
    });
    pages.replace(preferences::GROUP, preferences::sections());
    let widget = adw::ToastOverlay::new();
    widget.set_child(Some(&system_settings::attach(&pages, &widget)));
    Settings { widget, pages }
}
