//! The window's left sidebar: one row per page of the view stack, a count
//! beside Updates, and System Settings at the bottom.

use adw::prelude::*;

use crate::i18n::t;
use crate::ui::{self, space, Tone};

/// The sidebar, and the label counting pending updates.
pub struct Sidebar {
    pub widget: gtk::Box,
    pub list: gtk::ListBox,
    pub updates_count: gtk::Label,
}

/// A sidebar for the pages of `stack`, given as (name, title, icon).
pub fn build(stack: &adw::ViewStack, pages: &[(&str, String, &str)]) -> Sidebar {
    let list = gtk::ListBox::new();
    list.add_css_class("navigation-sidebar");
    let updates_count = ui::badge("", Tone::Accent);
    updates_count.add_css_class("numeric");
    updates_count.set_visible(false);
    for (name, title, icon) in pages {
        let row_box = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
        row_box.set_margin_top(space::XS);
        row_box.set_margin_bottom(space::XS);
        row_box.set_margin_start(space::XS);
        row_box.set_margin_end(space::XS);
        row_box.append(&gtk::Image::from_icon_name(icon));
        let label = gtk::Label::new(Some(title));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        row_box.append(&label);
        if *name == "updates" {
            row_box.append(&updates_count);
        }
        let row = gtk::ListBoxRow::builder().child(&row_box).build();
        row.set_widget_name(name);
        list.append(&row);
    }
    // Follow the stack when something else changes the page.
    let follow = {
        let list = list.clone();
        move |stack: &adw::ViewStack| {
            let Some(name) = stack.visible_child_name() else {
                return;
            };
            let mut i = 0;
            while let Some(row) = list.row_at_index(i) {
                if row.widget_name() == name.as_str() && !row.is_selected() {
                    list.select_row(Some(&row));
                }
                i += 1;
            }
        }
    };
    // Only a click or Enter changes the page: a resize may move the
    // selection, which then goes back to the shown page.
    list.connect_row_activated({
        let stack = stack.clone();
        move |_, row| stack.set_visible_child_name(&row.widget_name())
    });
    list.connect_row_selected({
        let (stack, follow) = (stack.clone(), follow.clone());
        move |_, _| {
            let (stack, follow) = (stack.clone(), follow.clone());
            gtk::glib::idle_add_local_once(move || follow(&stack));
        }
    });
    follow(stack);
    stack.connect_visible_child_notify(follow);

    // A row like the pages above, though it opens a dialog.
    let settings = gtk::ListBox::new();
    settings.add_css_class("navigation-sidebar");
    settings.set_selection_mode(gtk::SelectionMode::None);
    let settings_box = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
    settings_box.set_margin_top(space::XS);
    settings_box.set_margin_bottom(space::XS);
    settings_box.set_margin_start(space::XS);
    settings_box.set_margin_end(space::XS);
    settings_box.append(&gtk::Image::from_icon_name("emblem-system-symbolic"));
    let settings_label = gtk::Label::new(Some(&t("System Settings")));
    settings_label.set_xalign(0.0);
    settings_box.append(&settings_label);
    settings.append(&gtk::ListBoxRow::builder().child(&settings_box).build());
    settings.connect_row_activated(|list, _| {
        let _ = list.activate_action("win.system-settings", None);
    });
    settings.set_margin_bottom(space::XS);

    let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let scroller = gtk::ScrolledWindow::builder()
        .child(&list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    widget.append(&scroller);
    widget.append(&settings);
    Sidebar {
        widget,
        list,
        updates_count,
    }
}
