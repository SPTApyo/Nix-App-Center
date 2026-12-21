//! Placeholders shaped like what is loading.

use gtk::prelude::*;

use super::{boxed_list, icon, space, tile_grid};

/// A shimmering block of `width` by `height`.
pub fn skeleton(width: i32, height: i32) -> gtk::Box {
    let block = gtk::Box::builder()
        .width_request(width)
        .height_request(height)
        .halign(gtk::Align::Start)
        .build();
    block.add_css_class("skeleton");
    block
}

/// The icon and the lines of text of a row or a tile.
fn icon_and_lines(widths: &[i32]) -> gtk::Box {
    let text = gtk::Box::new(gtk::Orientation::Vertical, space::XS);
    text.set_valign(gtk::Align::Center);
    text.set_hexpand(true);
    for (i, width) in widths.iter().enumerate() {
        text.append(&skeleton(*width, if i == 0 { 16 } else { 12 }));
    }
    let shape = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
    shape.append(&skeleton(icon::TILE, icon::TILE));
    shape.append(&text);
    shape
}

/// `n` rows shaped like `PackageRow`.
pub fn skeleton_list(n: usize) -> gtk::ListBox {
    let list = boxed_list();
    for _ in 0..n {
        let row = icon_and_lines(&[160, 220]);
        row.set_margin_top(space::S);
        row.set_margin_bottom(space::S);
        row.set_margin_start(space::S);
        row.set_margin_end(space::S);
        list.append(&row);
    }
    list
}

/// `n` tiles shaped like `AppTile`.
pub fn skeleton_grid(n: usize) -> gtk::FlowBox {
    let grid = tile_grid(3);
    for _ in 0..n {
        let tile = icon_and_lines(&[90, 120, 80]);
        tile.add_css_class("card");
        tile.add_css_class("padded");
        grid.append(&tile);
    }
    grid
}
