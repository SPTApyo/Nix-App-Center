//! The window's left sidebar: one row per page of the view stack, a count
//! beside Updates, then at the foot what waits to be applied, Settings and
//! this machine.

use adw::prelude::*;

use crate::ui::{self, space, Tone};

/// The sidebar, and the label counting pending updates.
pub struct Sidebar {
    pub widget: gtk::Box,
    pub updates_count: gtk::Label,
}

/// A page of the view stack: its name, title and icon.
pub type Page = (&'static str, String, &'static str);

/// A sidebar for the pages of `stack`; `last` stays at the foot.
pub fn build(stack: &adw::ViewStack, pages: &[Page], last: Page) -> Sidebar {
    let updates_count = ui::badge("", Tone::Accent);
    updates_count.add_css_class("numeric");
    updates_count.set_visible(false);
    let top = list(pages, &updates_count);
    let foot = list(&[last], &updates_count);
    // Only a click or Enter changes the page: a resize may move the
    // selection, which then goes back to the shown page.
    let follow = {
        let lists = [top.clone(), foot.clone()];
        move |stack: &adw::ViewStack| {
            let name = stack.visible_child_name().unwrap_or_default();
            for list in &lists {
                let mut rows = (0..).map_while(|i| list.row_at_index(i));
                let shown = rows.find(|row| row.widget_name() == name);
                if shown != list.selected_row() {
                    list.select_row(shown.as_ref());
                }
            }
        }
    };
    for list in [&top, &foot] {
        list.connect_row_selected({
            let (stack, follow) = (stack.clone(), follow.clone());
            move |_, _| {
                let (stack, follow) = (stack.clone(), follow.clone());
                gtk::glib::idle_add_local_once(move || follow(&stack));
            }
        });
    }
    follow(stack);
    stack.connect_visible_child_notify(follow);

    let scroller = gtk::ScrolledWindow::builder()
        .child(&top)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    let status = crate::components::machine_status::build();
    let task = crate::components::apply_dialog::indicator();
    let widget = gtk::Box::new(gtk::Orientation::Vertical, 0);
    widget.append(&scroller);
    for part in [
        task.upcast_ref::<gtk::Widget>(),
        status.pending.upcast_ref(),
    ] {
        part.set_margin_start(space::S);
        part.set_margin_end(space::S);
        widget.append(part);
    }
    widget.append(&foot);
    status.machine.set_margin_start(space::XS);
    status.machine.set_margin_end(space::XS);
    status.machine.set_margin_bottom(space::XS);
    widget.append(&status.machine);
    Sidebar {
        widget,
        updates_count,
    }
}

/// Rows opening `pages`, even from an app's page.
fn list(pages: &[Page], updates_count: &gtk::Label) -> gtk::ListBox {
    let list = gtk::ListBox::new();
    list.add_css_class("navigation-sidebar");
    for (name, title, icon) in pages {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
        line.set_margin_top(space::XS);
        line.set_margin_bottom(space::XS);
        line.set_margin_start(space::XS);
        line.set_margin_end(space::XS);
        line.append(&gtk::Image::from_icon_name(icon));
        let label = gtk::Label::new(Some(title));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        line.append(&label);
        if *name == "updates" {
            line.append(updates_count);
        }
        let row = gtk::ListBoxRow::builder().child(&line).build();
        row.set_widget_name(name);
        list.append(&row);
    }
    list.connect_row_activated(|list, row| {
        let name = row.widget_name().to_variant();
        let _ = list.activate_action("app.show-tab", Some(&name));
    });
    list
}
