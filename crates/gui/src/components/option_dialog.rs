//! A NixOS option: its facts and a line to paste.

use adw::prelude::*;
use nix_app_center_core::NixOption;

use crate::i18n::t;
use crate::ui::{self, Kind, Size, space};
use crate::util::esc;

pub fn present(parent: &impl IsA<gtk::Widget>, option: &NixOption) {
    let body = gtk::Box::new(gtk::Orientation::Vertical, space::S);

    let name = ui::section_title(&option.name);
    name.add_css_class("monospace");
    name.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    name.set_selectable(true);
    body.append(&name);

    let description = gtk::Label::new(Some(&option.description));
    description.set_wrap(true);
    description.set_xalign(0.0);
    description.set_selectable(true);
    body.append(&description);

    let facts = ui::boxed_list();
    for (title, value) in [
        (t("Type"), Some(option.type_.clone())),
        (t("Default"), option.default.clone()),
        (t("Example"), option.example.clone()),
        (t("Declared in"), option.declarations.first().cloned()),
    ] {
        if let Some(v) = value.filter(|v| !v.is_empty()) {
            let row = adw::ActionRow::builder()
                .title(esc(&title))
                .subtitle(esc(&v))
                .subtitle_selectable(true)
                .build();
            row.add_css_class("property");
            facts.append(&row);
        }
    }
    body.append(&facts);

    let snippet = if option.type_ == nix_app_center_core::FLAKE_MODULE {
        option.snippet()
    } else {
        format!("{} = {};", option.name, proposed_value(option))
    };
    let code = ui::code_block(&snippet);
    let copy = ui::row_button(&t("_Copy"), Kind::Plain);
    copy.set_halign(gtk::Align::End);
    copy.connect_clicked(move |_| crate::util::copy_to_clipboard(&snippet));
    body.append(&code);
    body.append(&copy);

    if option.type_ == nix_app_center_core::FLAKE_MODULE {
        body.append(&flake_module_actions(option));
    }

    // Set it from here, in the files of Nix App Center.
    let writable = option.type_ != nix_app_center_core::FLAKE_MODULE
        && if option.home {
            nix_app_center_core::detect_layout().home.is_some()
        } else {
            nix_app_center_core::detect_layout().system.is_some()
        };
    if writable {
        let current = nix_app_center_core::load_manifest().option_value(&option.name, option.home);
        let value = adw::EntryRow::builder()
            .title(t("Value"))
            .text(current.clone().unwrap_or_else(|| proposed_value(option)))
            .build();
        value.add_css_class("monospace");
        let list = ui::boxed_list();
        list.append(&value);
        let label = if current.is_some() {
            t("_Change in My Configuration")
        } else {
            t("_Set in My Configuration")
        };
        let set = ui::action(&label, Kind::Suggested);
        let unset = ui::action(&t("_Stop Setting"), Kind::Plain);
        unset.set_visible(current.is_some());
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
        buttons.set_halign(gtk::Align::Center);
        buttons.append(&unset);
        buttons.append(&set);
        let status = ui::dim_label("");
        let (name, home) = (option.name.clone(), option.home);
        set.connect_clicked({
            let (value, status, unset) = (value.clone(), status.clone(), unset.clone());
            let name = name.clone();
            move |_| {
                status.set_label(
                    &match nix_app_center_core::set_option(&name, &value.text(), home) {
                        Ok(()) => {
                            unset.set_visible(true);
                            t("Saved. Apply your configuration to use it.")
                        }
                        Err(e) => crate::util::failed(&e),
                    },
                );
            }
        });
        unset.connect_clicked({
            let status = status.clone();
            move |b| {
                status.set_label(&match nix_app_center_core::unset_option(&name, home) {
                    Ok(()) => {
                        b.set_visible(false);
                        t("Removed. Apply your configuration to undo it.")
                    }
                    Err(e) => crate::util::failed(&e),
                });
            }
        });
        body.append(&list);
        body.append(&buttons);
        body.append(&status);
    }

    let title = if option.home {
        t("Home Manager Option")
    } else {
        t("NixOS Option")
    };
    ui::dialog(&title, Size::Form, &body).present(Some(parent));
}

/// What setting the option most likely means: the opposite of a boolean's
/// default, else the example or default.
fn proposed_value(option: &NixOption) -> String {
    if option.type_ == "boolean" {
        return (option.default.as_deref() != Some("true")).to_string();
    }
    snippet_value(&option.snippet())
}

/// The value side of `name = value;`.
fn snippet_value(snippet: &str) -> String {
    snippet
        .split_once(" = ")
        .map(|(_, v)| v.trim_end_matches(';').to_string())
        .unwrap_or_default()
}

/// Import and remove buttons of a module a flake ships.
fn flake_module_actions(option: &NixOption) -> gtk::Box {
    let source = option.declarations.first().cloned().unwrap_or_default();
    let module = option
        .name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_string();
    let key = format!("{source}#{module}");
    let home = option.home;
    let imported = || {
        nix_app_center_core::load_manifest()
            .kept
            .iter()
            .any(|e| e.option && e.package.attr == key)
    };
    let import = ui::action(&t("_Import in My Configuration"), Kind::Suggested);
    let remove = ui::action(&t("_Stop Importing"), Kind::Plain);
    import.set_visible(!imported());
    remove.set_visible(imported());
    let status = ui::dim_label("");
    import.connect_clicked({
        let (remove, status, source, module) = (
            remove.clone(),
            status.clone(),
            source.clone(),
            module.clone(),
        );
        move |b| {
            status.set_label(
                &match nix_app_center_core::import_flake_module(&source, &module, home) {
                    Ok(()) => {
                        b.set_visible(false);
                        remove.set_visible(true);
                        t("Saved. Apply your configuration to use it.")
                    }
                    Err(e) => crate::util::failed(&e),
                },
            );
        }
    });
    remove.connect_clicked({
        let (import, status) = (import.clone(), status.clone());
        move |b| {
            status.set_label(&match nix_app_center_core::unset_option(&key, home) {
                Ok(()) => {
                    b.set_visible(false);
                    import.set_visible(true);
                    t("Removed. Apply your configuration to undo it.")
                }
                Err(e) => crate::util::failed(&e),
            });
        }
    });
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
    buttons.set_halign(gtk::Align::Center);
    buttons.append(&remove);
    buttons.append(&import);
    let column = gtk::Box::new(gtk::Orientation::Vertical, space::XS);
    column.append(&buttons);
    column.append(&status);
    column
}
