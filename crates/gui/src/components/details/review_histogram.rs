//! The ratings card: the average and its stars, beside one bar per level.

use gtk::prelude::*;
use nix_app_center_core::Rating;

use crate::ui::{self, icon, space};
use crate::util::plural;

/// The card of `rating`.
pub fn histogram(rating: &Rating) -> gtk::Box {
    let value = gtk::Label::new(Some(&format!("{:.1}", rating.stars)));
    value.add_css_class("review-average");
    let stars = ui::stars(rating.stars, icon::SYMBOL);
    stars.set_halign(gtk::Align::Center);
    let total = ui::dim_label(&plural("{} rating", "{} ratings", rating.total as i64));
    total.set_xalign(0.5);

    let average = gtk::Box::new(gtk::Orientation::Vertical, space::XS);
    average.set_valign(gtk::Align::Center);
    average.append(&value);
    average.append(&stars);
    average.append(&total);

    let card = ui::card(gtk::Orientation::Horizontal, space::XL);
    card.add_css_class("ratings");
    card.append(&average);
    card.append(&bars(rating));
    card
}

fn bars(rating: &Rating) -> gtk::Grid {
    let grid = gtk::Grid::new();
    grid.set_row_spacing(space::XS as u32);
    grid.set_column_spacing(space::S as u32);
    grid.set_valign(gtk::Align::Center);
    let counts = [
        rating.star5,
        rating.star4,
        rating.star3,
        rating.star2,
        rating.star1,
    ];
    let total = counts.iter().sum::<u64>().max(1);
    for (row, count) in counts.into_iter().enumerate() {
        let level = gtk::Box::new(gtk::Orientation::Horizontal, space::XS);
        let number = gtk::Label::new(Some(&(5 - row).to_string()));
        number.add_css_class("numeric");
        level.append(&number);
        level.append(&gtk::Image::from_icon_name("starred-symbolic"));

        let bar = gtk::ProgressBar::new();
        bar.set_fraction(count as f64 / total as f64);
        bar.set_hexpand(true);
        bar.set_valign(gtk::Align::Center);

        let count = ui::dim_label(&count.to_string());
        count.set_xalign(1.0);
        count.add_css_class("numeric");

        let row = row as i32;
        grid.attach(&level, 0, row, 1, 1);
        grid.attach(&bar, 1, row, 1, 1);
        grid.attach(&count, 2, row, 1, 1);
    }
    grid
}
