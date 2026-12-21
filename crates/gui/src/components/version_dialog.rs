//! Picks the version of an app: each one is held at the nixpkgs revision
//! that shipped it.

use adw::prelude::*;
use nix_app_center_core::VersionChoice;

use crate::i18n::t;
use crate::ui::{self, space, Size, Tone};
use crate::util::esc;

/// What the user picked.
pub enum Pick {
    Version(VersionChoice),
    /// Back to the version the configuration gives.
    Follow,
    /// Hold the version installed now.
    Installed,
}

/// Lists `choices`, marking the installed version and the one at
/// `held_rev`; `on_pick` gets the choice.
pub fn present(
    parent: &impl IsA<gtk::Widget>,
    choices: Vec<VersionChoice>,
    held_rev: Option<String>,
    installed: Option<String>,
    on_pick: impl Fn(Pick) + 'static,
) {
    let on_pick = std::rc::Rc::new(on_pick);

    let body = gtk::Box::new(gtk::Orientation::Vertical, space::S);
    let dialog = ui::dialog(&t("Choose a Version"), Size::Form, &body);
    let note = ui::dim_label(&t(
        "An earlier version comes from an older nixpkgs and gets no security updates.",
    ));
    body.append(&note);

    let list = ui::boxed_list();
    let (label, pick) = if held_rev.is_some() {
        (t("_Resume Updates"), Pick::Follow)
    } else {
        (t("_Stop Updates at This Version"), Pick::Installed)
    };
    let top = adw::ButtonRow::builder()
        .title(label)
        .use_underline(true)
        .build();
    let pick = std::cell::Cell::new(Some(pick));
    top.connect_activated({
        let (dialog, on_pick) = (dialog.clone(), on_pick.clone());
        move |_| {
            dialog.close();
            if let Some(p) = pick.take() {
                on_pick(p);
            }
        }
    });
    list.append(&top);
    for choice in choices {
        let source = if choice.cached {
            t("Ready to download")
        } else {
            t("Builds on your computer")
        };
        let row = adw::ActionRow::builder()
            .title(esc(&choice.version))
            .subtitle(esc(&format!("{} · {source}", choice.date)))
            .activatable(true)
            .build();
        if installed.as_deref() == Some(choice.version.as_str()) {
            let text = crate::i18n::pgettext("version badge", "Installed");
            row.add_suffix(&ui::badge(&text, Tone::Success));
        } else if held_rev.as_deref() == Some(choice.rev.as_str()) {
            row.add_suffix(&ui::badge(&t("In use"), Tone::Neutral));
        }
        row.connect_activated({
            let (dialog, on_pick) = (dialog.clone(), on_pick.clone());
            move |_| {
                dialog.close();
                on_pick(Pick::Version(choice.clone()));
            }
        });
        list.append(&row);
    }
    body.append(&list);

    dialog.present(Some(parent));
}
