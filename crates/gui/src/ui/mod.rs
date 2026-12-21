//! The design system: the sizes and the parts every view is built from.
//! A size, a color or a widget two views share belongs here, so changing it
//! once changes the whole app. See docs/design-system.md.

mod app_icon;
mod badge;
mod button;
mod card;
mod dialog;
mod page;
mod photo;
mod skeleton;
mod stars;
mod text;
pub mod tokens;

pub use app_icon::{theme_icon, AppIcon};
pub use badge::{badge, icon_badge, installed, installed_pill, live_pill, refresh_installed, Tone};
pub use button::{action, icon_button, icon_label, row_button, Kind};
pub use card::{card, code_block, code_view, mini_card, notice, Notice};
pub use dialog::{dialog, dialog_with, Size};
pub use page::{
    boxed_list, clear, column, empty_page, fill_page, loading_page, mini_grid, pad_panel, section,
    tile_grid,
};
pub use photo::Photo;
pub use skeleton::{skeleton, skeleton_grid, skeleton_list};
pub use stars::{rating, stars};
pub use text::{dim_label, heading, section_title};
pub use tokens::{icon, space, width};
