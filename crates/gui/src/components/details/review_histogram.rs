//! The ratings histogram: average, stars, one bar per star level, total.

use gtk::prelude::*;
use nix_app_center_core::Rating;

use crate::i18n::t;
use crate::ui::{self, icon, space};
use crate::util::plural;

/// The histogram of `rating`.
pub fn histogram(rating: &Rating) -> gtk::Grid {
    let grid = gtk::Grid::new();
    ui::pad_panel(&grid);
    grid.set_row_spacing(space::XS as u32);
    grid.set_column_spacing(space::XS as u32);

    let value = gtk::Label::new(Some(&format!("{:.1}", rating.stars)));
    value.set_halign(gtk::Align::Start);
    value.set_valign(gtk::Align::Center);
    value.add_css_class("review-average");
    grid.attach(&value, 0, 0, 1, 1);

    let vbox = gtk::Box::new(gtk::Orientation::Vertical, space::XS);
    vbox.set_halign(gtk::Align::Start);
    vbox.set_valign(gtk::Align::Center);
    vbox.set_hexpand(true);
    vbox.set_vexpand(true);
    vbox.set_margin_start(space::XS);
    vbox.set_margin_top(space::XS);

    vbox.append(&ui::stars(rating.stars, icon::ROW));

    let out_of = gtk::Label::new(Some(&t("out of 5 stars")));
    out_of.set_halign(gtk::Align::Start);
    out_of.set_valign(gtk::Align::Center);
    out_of.add_css_class("caption");
    vbox.append(&out_of);
    grid.attach(&vbox, 1, 0, 1, 1);

    grid.attach(&bars(rating), 0, 1, 2, 1);

    let total = gtk::Label::new(Some(&plural(
        "{} rating in total",
        "{} ratings in total",
        rating.total as i64,
    )));
    total.set_halign(gtk::Align::Start);
    total.set_valign(gtk::Align::Center);
    total.set_hexpand(true);
    total.set_margin_top(space::XS);
    grid.attach(&total, 0, 2, 2, 1);

    grid
}

/// The stars naming each bar, as high as its text would be.
const STAR: i32 = 12;

fn bars(rating: &Rating) -> gtk::Grid {
    let g = gtk::Grid::new();
    g.set_row_spacing(space::XXS as u32);
    g.set_column_spacing(space::XXS as u32);
    g.add_css_class("review-histogram");

    let counts = [
        rating.star5,
        rating.star4,
        rating.star3,
        rating.star2,
        rating.star1,
    ];
    // Bars relative to the most frequent level.
    let max = counts.iter().copied().max().unwrap_or(0).max(1);

    for (row, count) in counts.iter().enumerate() {
        let level = 5 - row as i32;

        let bar = gtk::ProgressBar::new();
        bar.set_fraction(*count as f64 / max as f64);
        bar.set_halign(gtk::Align::Fill);
        bar.set_hexpand(true);
        bar.set_valign(gtk::Align::Center);
        bar.set_height_request(6);
        bar.set_margin_end(space::XS);
        bar.add_css_class("review-histogram-bar");
        g.attach(&bar, 0, row as i32, 1, 1);

        for col in 1..=level {
            let star = gtk::Image::from_icon_name("starred-symbolic");
            star.set_pixel_size(STAR);
            star.set_sensitive(false);
            g.attach(&star, col, row as i32, 1, 1);
        }
    }
    g
}
