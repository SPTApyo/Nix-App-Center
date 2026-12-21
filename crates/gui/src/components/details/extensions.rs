//! The extensions of an app: the chosen ones on its page, and the list to
//! choose from.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use nix_app_center_core::{extension_name, Extension};

use crate::i18n::t;
use crate::ui::{self, space, Kind, Size, Tone};
use crate::util::{esc, plural};

/// What an app's page knows of its extensions.
pub struct Extensions<'a> {
    pub app: &'a str,
    pub attr: &'a str,
    /// The ones the app is built with.
    pub chosen: &'a [String],
    /// Those of nixpkgs; `None` until they are read.
    pub known: Option<&'a [Extension]>,
}

/// The section. `on_change` gets the new choice.
pub fn section(of: &Extensions, on_change: impl Fn(Vec<String>) + 'static) -> gtk::Box {
    let on_change = Rc::new(on_change);
    let choose = ui::row_button(&t("_Choose…"), Kind::Plain);
    choose.set_sensitive(of.known.is_some_and(|k| !k.is_empty()));
    if let Some(known) = of.known {
        let (known, chosen) = (known.to_vec(), of.chosen.to_vec());
        let title = t("Extensions of {}").replace("{}", of.app);
        let warning = nix_app_center_core::extensions_exclusive(of.attr).then(|| {
            t("{} then only has the extensions chosen here: the ones you added from inside it stop showing.")
                .replace("{}", of.app)
        });
        let on_change = on_change.clone();
        choose.connect_clicked(move |button| {
            let on_change = on_change.clone();
            pick(
                button,
                &title,
                warning.as_deref(),
                known.clone(),
                &chosen,
                move |new| on_change(new),
            );
        });
    }

    let list = ui::boxed_list();
    for attr in of.chosen {
        let about = of
            .known
            .and_then(|known| known.iter().find(|e| e.attr == *attr));
        let row = adw::ActionRow::builder()
            .title(esc(extension_name(attr)))
            .subtitle(esc(about.map_or("", |e| e.description.as_str())))
            .build();
        let remove = ui::icon_button("user-trash-symbolic", &t("Remove"));
        let rest: Vec<String> = of.chosen.iter().filter(|a| *a != attr).cloned().collect();
        let on_change = on_change.clone();
        remove.connect_clicked(move |_| on_change(rest.clone()));
        row.add_suffix(&remove);
        list.append(&row);
    }
    if of.chosen.is_empty() {
        let row = adw::ActionRow::builder()
            .title(t("No Extensions Chosen"))
            .subtitle(esc(&match of.known {
                None => t("Looking for extensions…"),
                Some([]) => t("The list could not be read."),
                Some(known) => plural(
                    "{} to choose from. It is installed with the app, on every computer using your configuration.",
                    "{} to choose from. They are installed with the app, on every computer using your configuration.",
                    known.len() as i64,
                ),
            }))
            .build();
        row.add_prefix(&gtk::Image::from_icon_name("application-x-addon-symbolic"));
        list.append(&row);
    }
    ui::section(&t("Extensions"), None, Some(&choose), &list)
}

/// Lists `known` to tick, the ones in `chosen` first; `on_save` gets the
/// new choice.
fn pick(
    parent: &impl IsA<gtk::Widget>,
    title: &str,
    warning: Option<&str>,
    mut known: Vec<Extension>,
    chosen: &[String],
    on_save: impl Fn(Vec<String>) + 'static,
) {
    known.sort_by_key(|e| !chosen.contains(&e.attr));
    let picked = Rc::new(RefCell::new(chosen.to_vec()));
    let search = gtk::SearchEntry::builder()
        .placeholder_text(t("Search"))
        .hexpand(true)
        .build();
    let save = ui::row_button(&t("_Save"), Kind::Suggested);
    save.set_sensitive(false);

    let list = ui::boxed_list();
    let empty = ui::dim_label(&t("No Extension Found"));
    ui::pad_panel(&empty);
    list.set_placeholder(Some(&empty));
    for extension in &known {
        list.append(&row(extension, &picked, chosen, &save));
    }
    list.set_filter_func({
        let search = search.clone();
        move |row| {
            let Ok(i) = usize::try_from(row.index()) else {
                return true;
            };
            known.get(i).is_none_or(|e| matches(e, &search.text()))
        }
    });
    search.connect_search_changed({
        let list = list.clone();
        move |_| list.invalidate_filter()
    });

    let body = gtk::Box::new(gtk::Orientation::Vertical, space::S);
    if let Some(text) = warning {
        body.append(&ui::notice(
            ui::Notice::Info,
            &t("Good to Know"),
            text,
            None,
        ));
    }
    body.append(&list);
    ui::pad_panel(&body);
    let scroller = gtk::ScrolledWindow::builder()
        .child(&body)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    bar.set_margin_start(space::S);
    bar.set_margin_end(space::S);
    bar.append(&search);
    content.append(&bar);
    content.append(&scroller);
    let header = adw::HeaderBar::new();
    header.pack_start(&save);
    let dialog = ui::dialog_with(title, Size::Form, &header, &content);
    search.set_key_capture_widget(Some(&dialog));
    // The entry keeps Escape from the dialog.
    search.connect_stop_search({
        let dialog = dialog.downgrade();
        move |_| {
            if let Some(dialog) = dialog.upgrade() {
                dialog.close();
            }
        }
    });
    save.connect_clicked({
        let dialog = dialog.clone();
        move |_| {
            dialog.close();
            on_save(picked.borrow().clone());
        }
    });
    dialog.present(Some(parent));
    search.grab_focus();
}

fn row(
    extension: &Extension,
    picked: &Rc<RefCell<Vec<String>>>,
    before: &[String],
    save: &gtk::Button,
) -> adw::ActionRow {
    let about = [extension.publisher().unwrap_or(""), &extension.description]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let row = adw::ActionRow::builder()
        .title(esc(extension.name()))
        .subtitle(esc(&about))
        .subtitle_lines(2)
        .build();
    if extension.unfree {
        row.add_suffix(&ui::badge(&t("Proprietary"), Tone::Warning));
    }
    let check = gtk::CheckButton::builder()
        .active(before.contains(&extension.attr))
        .valign(gtk::Align::Center)
        .build();
    check.connect_toggled({
        let (picked, save) = (picked.clone(), save.clone());
        let (attr, before) = (extension.attr.clone(), before.to_vec());
        move |check| {
            let mut picked = picked.borrow_mut();
            picked.retain(|a| *a != attr);
            if check.is_active() {
                picked.push(attr.clone());
            }
            save.set_sensitive(!same(&picked, &before));
        }
    });
    row.add_prefix(&check);
    row.set_activatable_widget(Some(&check));
    row
}

/// The same extensions, in any order.
fn same(a: &[String], b: &[String]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// Every word of `query` is in the attribute or the description.
fn matches(extension: &Extension, query: &str) -> bool {
    let text = format!("{} {}", extension.attr, extension.description).to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_looks_at_names_and_descriptions() {
        let python = Extension {
            attr: "ms-python.python".into(),
            version: "2026.1".into(),
            description: "Language support for Python".into(),
            unfree: false,
        };
        assert!(matches(&python, ""));
        assert!(matches(&python, "Python lang"));
        assert!(matches(&python, "ms-py"));
        assert!(!matches(&python, "python rust"));
    }

    #[test]
    fn the_order_of_a_choice_is_no_change() {
        let list = |items: &[&str]| items.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert!(same(&list(&["a", "b"]), &list(&["b", "a"])));
        assert!(!same(&list(&["a"]), &list(&["a", "b"])));
        assert!(!same(&list(&["a", "c"]), &list(&["a", "b"])));
    }
}
