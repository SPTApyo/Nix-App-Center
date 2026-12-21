//! The attach dialog: shows the exact diff to the user's file and writes
//! only on approval; "Do It Myself" copies the lines instead.

use crate::i18n::t;
use crate::ui::{self, space, Kind, Size};
use adw::prelude::*;
use nix_app_center_core::AttachPlan;

/// Offers the attach; `on_attached` runs once accepted and written.
pub fn present(
    parent: &impl IsA<gtk::Widget>,
    plan: AttachPlan,
    on_attached: impl Fn(Result<(), String>) + 'static,
) {
    let (explanation, body, can_patch) = match &plan {
        AttachPlan::Patch {
            site, backup, diff, ..
        } => (
            t(
                "Nix App Center wrote its own files, but nothing imports them yet, so your kept \
               apps have no real effect.\n\n\
               To fix this, Nix App Center needs to add the lines below to\n{site}\n\
               A backup will be written to\n{backup}\n\n\
               It is only needed once.",
            )
            .replace("{site}", &site.display().to_string())
            .replace("{backup}", &backup.display().to_string()),
            diff.clone(),
            true,
        ),
        AttachPlan::Manual { site, snippet } => (
            t(
                "Nix App Center cannot find a top-level “imports” list in\n{site}\n\n\
               It will not guess where to write in your file. Add these lines \
               yourself, wherever you see fit.",
            )
            .replace("{site}", &site.display().to_string()),
            snippet.clone(),
            false,
        ),
        AttachPlan::AlreadyAttached => (
            t("Nix App Center is already connected to your configuration. Nothing to do."),
            String::new(),
            false,
        ),
        AttachPlan::NoLayout => (
            t(
                "Nix App Center cannot find your Nix configuration (neither /etc/nixos nor \
               ~/.config/home-manager). It will not guess: your apps stay in the \
               manifest, but no file is generated.",
            ),
            String::new(),
            false,
        ),
    };

    let label = gtk::Label::new(Some(&explanation));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_selectable(true);

    let content = gtk::Box::new(gtk::Orientation::Vertical, space::S);
    ui::pad_panel(&content);
    content.append(&label);
    if !body.is_empty() {
        let code = gtk::TextBuffer::new(None);
        code.set_text(&body);
        content.append(&ui::code_view(&code, false));
    }

    let header = adw::HeaderBar::new();
    let dialog = ui::dialog_with(
        &t("Connect Nix App Center to Your Configuration"),
        Size::Wide,
        &header,
        &content,
    );

    let label = if can_patch {
        t("_Do It Myself")
    } else {
        t("_Close")
    };
    let close = ui::row_button(&label, Kind::Plain);
    close.set_tooltip_text(Some(&t(
        "Copy the lines to paste yourself, and change nothing.",
    )));
    header.pack_start(&close);
    {
        let dialog = dialog.clone();
        let body = body.clone();
        close.connect_clicked(move |_| {
            if !body.is_empty() {
                crate::util::copy_to_clipboard(&body);
            }
            dialog.close();
        });
    }

    if can_patch {
        let accept = ui::row_button(&t("_Add Import Line"), Kind::Suggested);
        accept.set_tooltip_text(Some(&t(
            "Add these lines to your file. A backup is written first.",
        )));
        header.pack_end(&accept);

        let dialog2 = dialog.clone();
        accept.connect_clicked(move |_| {
            let res = nix_app_center_core::attach_commit(&plan).map_err(|e| e.to_string());
            on_attached(res);
            dialog2.close();
        });
    }

    dialog.present(Some(parent));
}
