//! The foot of the left sidebar: what waits to be applied with the Apply
//! button, and this machine, which opens History.

use adw::prelude::*;
use nix_app_center_core::Package;

use crate::i18n::t;
use crate::ui::{self, icon, space, AppIcon, Kind};

/// Changes named in the card; the rest are counted.
const NAMED: usize = 3;

/// What the foot shows, to rebuild it only when it changed.
#[derive(PartialEq)]
struct State {
    /// The apps to add and to remove, when something waits.
    pending: Option<(Vec<String>, Vec<String>)>,
    /// The NixOS release and the generation that runs.
    release: Option<String>,
    generation: Option<u32>,
}

/// Blocking: run it off the main thread.
fn state() -> State {
    let current = nix_app_center_core::history()
        .into_iter()
        .find(|p| p.current);
    State {
        pending: nix_app_center_core::apply_pending()
            .then(|| nix_app_center_core::pending_changes().unwrap_or_default()),
        release: current
            .as_ref()
            .and_then(|p| p.version.as_deref())
            .map(|v| v.split('.').take(2).collect::<Vec<_>>().join(".")),
        generation: current.map(|p| p.number),
    }
}

/// The two parts of the foot; they follow the machine by themselves.
pub struct Status {
    pub pending: gtk::Box,
    pub machine: gtk::Button,
}

pub fn build() -> Status {
    let pending = ui::card(gtk::Orientation::Vertical, space::XS);
    pending.add_css_class("nested");
    pending.set_visible(false);
    let detail = ui::dim_label("");
    detail.add_css_class("caption");
    let names = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let host = gtk::Label::new(Some(&gtk::glib::host_name()));
    host.set_xalign(0.0);
    host.set_ellipsize(gtk::pango::EllipsizeMode::End);
    names.append(&host);
    names.append(&detail);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
    line.append(&gtk::Image::from_icon_name("computer-symbolic"));
    line.append(&names);
    let machine = gtk::Button::builder()
        .child(&line)
        .tooltip_text(t("Open History"))
        .action_name("app.show-tab")
        .action_target(&"history".to_variant())
        .build();
    machine.add_css_class("flat");
    machine.add_css_class("machine");

    let shown = std::rc::Rc::new(std::cell::RefCell::new(None));
    let refresh = {
        let (pending, detail) = (pending.downgrade(), detail.downgrade());
        move || {
            let (pending, detail, shown) = (pending.clone(), detail.clone(), shown.clone());
            gtk::glib::spawn_future_local(async move {
                let Ok(now) = gtk::gio::spawn_blocking(state).await else {
                    return;
                };
                let (Some(pending), Some(detail)) = (pending.upgrade(), detail.upgrade()) else {
                    return;
                };
                pending.set_visible(
                    now.pending.is_some() && !crate::components::apply_dialog::is_running(),
                );
                if shown.borrow().as_ref() == Some(&now) {
                    return;
                }
                if let Some((added, removed)) = &now.pending {
                    fill(&pending, added, removed);
                }
                detail.set_text(&about(&now));
                detail.set_visible(!detail.text().is_empty());
                shown.replace(Some(now));
            });
        }
    };
    refresh();
    gtk::glib::timeout_add_seconds_local(2, {
        let machine = machine.downgrade();
        move || {
            let Some(machine) = machine.upgrade() else {
                return gtk::glib::ControlFlow::Break;
            };
            if machine.is_mapped() {
                refresh();
            }
            gtk::glib::ControlFlow::Continue
        }
    });
    Status { pending, machine }
}

/// `NixOS 26.11, Generation 155`.
fn about(state: &State) -> String {
    [
        state.release.as_ref().map(|v| format!("NixOS {v}")),
        state
            .generation
            .map(|n| t("Generation {}").replace("{}", &n.to_string())),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ")
}

fn fill(card: &gtk::Box, added: &[String], removed: &[String]) {
    ui::clear(card);
    let title = ui::dim_label(&t("Waiting to Be Applied"));
    title.add_css_class("heading");
    card.append(&title);
    let changes: Vec<(&String, bool)> = added
        .iter()
        .map(|app| (app, false))
        .chain(removed.iter().map(|app| (app, true)))
        .collect();
    if changes.is_empty() {
        card.append(&ui::dim_label(&t("Settings changed, no app.")));
    }
    for (attr, removed) in changes.iter().take(NAMED) {
        card.append(&app_line(attr, *removed));
    }
    let rest = ui::dim_label("");
    if let Some(more) = changes.len().checked_sub(NAMED).filter(|n| *n > 0) {
        rest.set_text(&crate::util::plural(
            "and {} more",
            "and {} more",
            more as i64,
        ));
    }
    rest.set_hexpand(true);
    let apply = ui::row_button(&t("_Apply"), Kind::Suggested);
    apply.set_tooltip_text(Some(&t(
        "Your configuration changed: rebuild it to install or remove the apps.",
    )));
    apply.connect_clicked(crate::components::apply_dialog::apply_now);
    crate::components::apply_dialog::guard(&apply);
    let foot = gtk::Box::new(gtk::Orientation::Horizontal, space::XS);
    foot.add_css_class("foot");
    foot.append(&rest);
    foot.append(&apply);
    card.append(&foot);
}

/// The icon and the name of an app, crossed out when it goes away. Both come
/// after the attribute, once read.
fn app_line(attr: &str, removed: bool) -> gtk::Box {
    let package = Package::from_attr(attr);
    let app = AppIcon::new(&package, icon::SMALL);
    let label = gtk::Label::new(Some(attr));
    label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
    line.append(app.widget());
    line.append(&label);
    if removed {
        let crossed = gtk::pango::AttrList::new();
        crossed.insert(gtk::pango::AttrInt::new_strikethrough(true));
        label.set_attributes(Some(&crossed));
        line.add_css_class("dim-label");
        line.set_tooltip_text(Some(&t("Removed")));
    }
    gtk::glib::spawn_future_local(async move {
        let meta =
            gtk::gio::spawn_blocking(move || nix_app_center_core::cached_app_meta(&package, 1280))
                .await;
        let Ok(meta) = meta else { return };
        if !meta.name.is_empty() {
            label.set_text(&meta.name);
        }
        if let Some(url) = meta.icon_url {
            app.load(url);
        }
    });
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_machine_line_skips_what_is_unknown() {
        let state = |release: Option<&str>, generation| State {
            pending: None,
            release: release.map(String::from),
            generation,
        };
        assert_eq!(
            about(&state(Some("26.11"), Some(155))),
            "NixOS 26.11, Generation 155"
        );
        assert_eq!(about(&state(None, Some(3))), "Generation 3");
        assert_eq!(about(&state(None, None)), "");
    }
}
