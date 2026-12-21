//! How a page is laid out: its column, its sections, its lists and grids.

use adw::prelude::*;

use super::{dim_label, section_title, space};

/// The centered column of a page, `width` at most.
pub fn column(width: i32) -> adw::Clamp {
    adw::Clamp::builder()
        .maximum_size(width)
        .tightening_threshold(width * 2 / 3)
        .margin_start(space::S)
        .margin_end(space::S)
        .build()
}

/// Lays `child` out as the column of a page, scrolled smoothly.
pub fn fill_page(scroller: &gtk::ScrolledWindow, width: i32, child: &impl IsA<gtk::Widget>) {
    let column = column(width);
    column.set_margin_top(space::L);
    column.set_margin_bottom(space::L);
    column.set_child(Some(child));
    scroller.set_child(Some(&column));
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    crate::util::smooth_scroll(scroller);
}

/// The margins of a panel or a dialog: the corners of its cards follow its
/// own.
pub fn pad_panel(panel: &impl IsA<gtk::Widget>) {
    panel.set_margin_top(space::S);
    panel.set_margin_bottom(space::S);
    panel.set_margin_start(space::S);
    panel.set_margin_end(space::S);
}

/// A section: its title, an explanation and an action, then its content.
pub fn section(
    title: &str,
    subtitle: Option<&str>,
    action: Option<&gtk::Button>,
    child: &impl IsA<gtk::Widget>,
) -> gtk::Box {
    let titles = gtk::Box::new(gtk::Orientation::Vertical, space::XXS);
    titles.set_hexpand(true);
    titles.set_valign(gtk::Align::Center);
    titles.append(&section_title(title));
    if let Some(s) = subtitle {
        titles.append(&dim_label(s));
    }
    let head = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
    head.append(&titles);
    if let Some(button) = action {
        head.append(button);
    }
    let section = gtk::Box::new(gtk::Orientation::Vertical, space::S);
    section.append(&head);
    section.append(child);
    section
}

/// The rounded card of rows, without selection.
pub fn boxed_list() -> gtk::ListBox {
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    list.set_valign(gtk::Align::Start);
    list
}

/// A grid of equal cards, `columns` at most.
pub fn tile_grid(columns: u32) -> gtk::FlowBox {
    gtk::FlowBox::builder()
        .homogeneous(true)
        .column_spacing(space::S as u32)
        .row_spacing(space::S as u32)
        .min_children_per_line(1)
        .max_children_per_line(columns)
        .selection_mode(gtk::SelectionMode::None)
        .hexpand(true)
        .valign(gtk::Align::Start)
        .build()
}

/// A flow of small cards, as many on a line as fit.
pub fn mini_grid() -> gtk::FlowBox {
    gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .max_children_per_line(4)
        .column_spacing(space::XS as u32)
        .row_spacing(space::XS as u32)
        .build()
}

/// What a page shows without anything to list.
pub fn empty_page(icon: &str, title: &str, description: &str) -> adw::StatusPage {
    adw::StatusPage::builder()
        .icon_name(icon)
        .title(title)
        .description(crate::util::esc(description))
        .vexpand(true)
        .build()
}

/// What a page shows while it loads; it spins as long as `parent` shows.
pub fn loading_page(parent: &impl IsA<gtk::Widget>, title: &str) -> adw::StatusPage {
    adw::StatusPage::builder()
        .title(title)
        .paintable(&adw::SpinnerPaintable::new(Some(parent)))
        .vexpand(true)
        .build()
}

/// Removes every child of `parent`.
pub fn clear(parent: &gtk::Box) {
    while let Some(child) = parent.first_child() {
        parent.remove(&child);
    }
}
