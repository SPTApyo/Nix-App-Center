//! Ratings, as five stars.

use gtk::prelude::*;

use super::{dim_label, icon, space};

/// Icon and CSS class of star `position` (1 to 5): full, half or empty.
fn star(value: f32, position: i32) -> (&'static str, &'static str) {
    let position = position as f32;
    let value = (value * 2.0).round() / 2.0;
    if value >= position {
        ("starred-symbolic", "on")
    } else if value >= position - 0.5 {
        ("semi-starred-symbolic", "on")
    } else {
        ("non-starred-symbolic", "off")
    }
}

/// Five stars filled up to `value`, to the nearest half, `px` each.
pub fn stars(value: f32, px: i32) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, space::XXS);
    line.set_halign(gtk::Align::Start);
    line.set_valign(gtk::Align::Center);
    line.add_css_class("stars");
    for position in 1..=5 {
        let (name, class) = star(value, position);
        let image = gtk::Image::from_icon_name(name);
        image.set_pixel_size(px);
        image.add_css_class(class);
        line.append(&image);
    }
    line
}

/// Five stars, then how many people rated.
pub fn rating(rating: &nix_app_center_core::Rating) -> gtk::Box {
    let line = stars(rating.stars, icon::SYMBOL);
    let count = dim_label(&format!("({})", rating.total));
    count.add_css_class("caption");
    count.set_margin_start(space::XS);
    line.append(&count);
    line
}

#[cfg(test)]
mod tests {
    use super::star;

    #[test]
    fn stars_fill_to_the_nearest_half() {
        let fourth = |value| star(value, 4).0;
        assert_eq!(fourth(3.2), "non-starred-symbolic");
        assert_eq!(fourth(3.3), "semi-starred-symbolic");
        assert_eq!(fourth(3.7), "semi-starred-symbolic");
        assert_eq!(fourth(3.9), "starred-symbolic");
        assert_eq!(star(5.0, 5).0, "starred-symbolic");
    }
}
