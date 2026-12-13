//! The "Your configuration" panel beside Explore: this machine, what waits
//! to be applied, the Apply button and the last generations.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;

use crate::i18n::t;
use crate::views::history::{app_card, card_widget, desktop_files};

/// What the panel shows, to rebuild it only when it changed.
#[derive(PartialEq)]
struct State {
    pending: bool,
    changes: Option<(Vec<String>, Vec<String>)>,
    points: Vec<nix_app_center_core::HistoryPoint>,
    apps: HashMap<String, PathBuf>,
}

/// Blocking: run it off the main thread.
fn state() -> State {
    let pending = nix_app_center_core::apply_pending();
    State {
        pending,
        changes: nix_app_center_core::pending_changes(),
        points: nix_app_center_core::history(),
        apps: if pending {
            desktop_files()
        } else {
            HashMap::new()
        },
    }
}

/// The panel. It reads the state again while it shows.
pub fn build() -> gtk::ScrolledWindow {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 14);
    body.add_css_class("config-panel");
    let scroller = gtk::ScrolledWindow::builder()
        .child(&body)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    let shown: Rc<RefCell<Option<State>>> = Rc::default();
    let refresh = {
        let (body, shown) = (body.clone(), shown.clone());
        move || {
            let (body, shown) = (body.clone(), shown.clone());
            gtk::glib::spawn_future_local(async move {
                let Ok(now) = gtk::gio::spawn_blocking(state).await else {
                    return;
                };
                if shown.borrow().as_ref() == Some(&now) {
                    return;
                }
                fill(&body, &now);
                shown.replace(Some(now));
            });
        }
    };
    scroller.connect_map({
        let refresh = refresh.clone();
        move |_| refresh()
    });
    gtk::glib::timeout_add_seconds_local(2, {
        let scroller = scroller.downgrade();
        move || {
            let Some(scroller) = scroller.upgrade() else {
                return gtk::glib::ControlFlow::Break;
            };
            if scroller.is_mapped() {
                refresh();
            }
            gtk::glib::ControlFlow::Continue
        }
    });
    scroller
}

fn heading(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class("heading");
    l.set_xalign(0.0);
    l
}

fn fill(body: &gtk::Box, state: &State) {
    while let Some(child) = body.first_child() {
        body.remove(&child);
    }
    let points = &state.points;
    let current = points.iter().find(|p| p.current);

    // This machine.
    let machine = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let icon = gtk::Image::from_icon_name("computer-symbolic");
    icon.set_pixel_size(32);
    machine.append(&icon);
    let names = gtk::Box::new(gtk::Orientation::Vertical, 2);
    let host = gtk::Label::new(Some(&gtk::glib::host_name()));
    host.add_css_class("title-4");
    host.set_xalign(0.0);
    names.append(&host);
    let mut about = Vec::new();
    if let Some(v) = current.and_then(|p| p.version.as_deref()) {
        about.push(format!(
            "NixOS {}",
            v.split('.').take(2).collect::<Vec<_>>().join(".")
        ));
    }
    if let Some(n) = current.map(|p| p.number) {
        about.push(t("Generation {}").replace("{}", &n.to_string()));
    }
    names.append(&crate::util::dim_label(&about.join(", ")));
    machine.append(&names);
    body.append(&machine);

    // What waits to be applied.
    body.append(&heading(&t("Waiting to Be Applied")));
    if state.pending {
        let apps = &state.apps;
        let (added, removed) = state.changes.clone().unwrap_or_default();
        let cards: Vec<_> = added
            .iter()
            .map(|a| app_card(a, t("added"), "success", apps))
            .chain(
                removed
                    .iter()
                    .map(|a| app_card(a, t("removed"), "error", apps)),
            )
            .collect();
        if cards.is_empty() {
            body.append(&crate::util::dim_label(&t("Settings changed, no app.")));
        }
        for card in &cards {
            body.append(&card_widget(card));
        }
        let apply = gtk::Button::with_mnemonic(&t("_Apply"));
        apply.add_css_class("suggested-action");
        apply.add_css_class("pill");
        apply.set_tooltip_text(Some(&t(
            "Your configuration changed: rebuild it to install or remove the apps.",
        )));
        apply.connect_clicked(crate::components::apply_dialog::apply_now);
        crate::components::apply_dialog::guard(&apply);
        body.append(&apply);
    } else {
        body.append(&crate::util::dim_label(&t(
            "Nothing waits: everything you added is installed.",
        )));
    }

    // The last generations, and the way to History.
    if points.len() > 1 {
        body.append(&heading(&t("Last Generations")));
        let list = crate::util::boxed_list();
        for p in points.iter().take(3) {
            let row = adw::ActionRow::builder()
                .title(t("Generation {}").replace("{}", &p.number.to_string()))
                .subtitle(crate::util::esc(&crate::components::go_back::when(p)))
                .build();
            if p.current {
                row.add_suffix(&crate::util::dim_label(&t("Current")));
            }
            list.append(&row);
        }
        body.append(&list);
        let open = gtk::Button::with_mnemonic(&t("Open _History"));
        open.add_css_class("flat");
        open.set_action_name(Some("app.show-tab"));
        open.set_action_target_value(Some(&"history".to_variant()));
        body.append(&open);
    }
}
