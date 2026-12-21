//! Capsules: a short fact about a row or a tile.

use gtk::prelude::*;
use nix_app_center_core::{Origin, Package};
use std::cell::RefCell;
use std::time::{Duration, Instant};

use super::{icon, space};
use crate::i18n::t;

/// How a badge reads.
#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Neutral,
    /// A count to act on.
    Accent,
    Success,
    Warning,
}

impl Tone {
    fn class(self) -> &'static str {
        match self {
            Tone::Neutral => "neutral",
            Tone::Accent => "accent",
            Tone::Success => "success",
            Tone::Warning => "warning",
        }
    }
}

fn capsule(tone: Tone) -> gtk::Box {
    let capsule = gtk::Box::new(gtk::Orientation::Horizontal, space::XS);
    capsule.set_valign(gtk::Align::Center);
    capsule.add_css_class("badge");
    capsule.add_css_class(tone.class());
    capsule
}

/// A capsule with `text`.
pub fn badge(text: &str, tone: Tone) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_valign(gtk::Align::Center);
    label.add_css_class("badge");
    label.add_css_class(tone.class());
    label
}

/// A capsule with an icon, then `text`.
pub fn icon_badge(name: &str, text: &str, tone: Tone) -> gtk::Box {
    let capsule = capsule(tone);
    capsule.append(&gtk::Image::from_icon_name(name));
    capsule.append(&gtk::Label::new(Some(text)));
    capsule
}

/// The installed pill: a green check when `check`, where the app is installed, then whether
/// as a module or a package. Hidden when the app is not installed.
pub fn installed_pill(item: Option<&nix_app_center_core::Installed>, check: bool) -> gtk::Box {
    let pill = capsule(Tone::Success);
    pill.set_visible(item.is_some());
    let Some(item) = item else {
        return pill;
    };
    let (place, place_text) = match item.origin {
        Origin::System => (
            "installed-system-symbolic",
            t("Installed on the system, for every user"),
        ),
        Origin::Home => ("installed-home-symbolic", t("Installed in your home")),
        Origin::Flatpak => ("installed-flatpak-symbolic", t("Installed with Flatpak")),
        Origin::AppImage => ("installed-appimage-symbolic", t("Installed as an AppImage")),
    };
    let how = match item.origin {
        Origin::Flatpak | Origin::AppImage => None,
        _ if item.module => Some((
            "installed-module-symbolic",
            t("through a module, with what it sets up around the app"),
        )),
        _ => Some(("installed-package-symbolic", t("as a package"))),
    };
    let check = check.then_some(("installed-check-symbolic", "check"));
    let facts = [Some((place, "fact")), how.as_ref().map(|h| (h.0, "fact"))];
    for (name, class) in check.into_iter().chain(facts.into_iter().flatten()) {
        let image = gtk::Image::from_icon_name(name);
        image.set_pixel_size(icon::SYMBOL);
        image.add_css_class(class);
        pill.append(&image);
    }
    pill.set_tooltip_text(Some(&match how {
        Some((_, how_text)) => format!("{place_text}, {how_text}"),
        None => place_text,
    }));
    pill
}

/// How `pkg` is installed, if it is; read every 5 s at most.
pub fn installed(pkg: &Package) -> Option<nix_app_center_core::Installed> {
    if pkg.attr.is_empty() {
        return None;
    }
    INDEX.with_borrow_mut(|cache| {
        if cache
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(5))
        {
            *cache = Some((Instant::now(), nix_app_center_core::installed_index()));
        }
        let (_, index) = cache.as_ref()?;
        nix_app_center_core::find_installed(index, &pkg.attr, &pkg.version, None).cloned()
    })
}

thread_local! {
    static INDEX: RefCell<Option<(Instant, Vec<nix_app_center_core::Installed>)>> =
        const { RefCell::new(None) };
    /// Live pills and what they show, redrawn after an apply.
    static PILLS: RefCell<Vec<(gtk::glib::WeakRef<gtk::Box>, Package)>> =
        const { RefCell::new(Vec::new()) };
}

/// The installed pill of `pkg`, kept up to date by `refresh_installed`.
pub fn live_pill(pkg: &Package) -> gtk::Box {
    let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    slot.set_valign(gtk::Align::Center);
    slot.append(&installed_pill(installed(pkg).as_ref(), true));
    PILLS.with_borrow_mut(|p| p.push((slot.downgrade(), pkg.clone())));
    slot
}

/// Reads the machine again and redraws every pill: after an apply.
pub fn refresh_installed() {
    INDEX.with_borrow_mut(|c| *c = None);
    PILLS.with_borrow_mut(|pills| {
        pills.retain(|(slot, pkg)| {
            let Some(slot) = slot.upgrade() else {
                return false;
            };
            super::clear(&slot);
            slot.append(&installed_pill(installed(pkg).as_ref(), true));
            true
        });
    });
}
