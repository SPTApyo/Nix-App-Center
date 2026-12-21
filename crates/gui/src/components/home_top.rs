//! The top of Explore: apps to try without installing, and what moved
//! in the user's channel.

use std::rc::Rc;

use adw::prelude::*;
use nix_app_center_core::{AppUpdate, Package};

use crate::i18n::t;
use crate::ui::{self, Kind, action, icon, space};
use crate::util::AppItem;

/// How many apps the try shelf shows.
const SHELF: usize = 3;

pub struct HomeTop {
    pub widget: gtk::Box,
    shelf: gtk::FlowBox,
    channel: gtk::Box,
    open: Rc<dyn Fn(Package)>,
}

pub fn build(open: Rc<dyn Fn(Package)>) -> HomeTop {
    let widget = gtk::Box::new(gtk::Orientation::Vertical, space::S);
    widget.set_margin_bottom(space::S);

    widget.append(&ui::section_title(&t("Try Without Installing")));
    let shelf = ui::tile_grid(SHELF as u32);
    shelf.set_min_children_per_line(SHELF as u32);
    widget.append(&shelf);

    let channel = gtk::Box::new(gtk::Orientation::Vertical, space::S);
    channel.set_visible(false);
    widget.append(&channel);

    let top = HomeTop {
        widget,
        shelf,
        channel,
        open,
    };
    top.fill_tried();
    top
}

impl HomeTop {
    /// A shelf card: the app, a line about it, and a button opening its page.
    fn shelf_card(&self, pkg: &Package, line: &str, icon: &impl IsA<gtk::Widget>) -> gtk::Button {
        let name = if pkg.name.is_empty() {
            pkg.attr.clone()
        } else {
            pkg.name.clone()
        };
        let content = ui::mini_card(icon, &name, line, "dim-label");
        let button = gtk::Button::builder().child(&content).build();
        button.add_css_class("card");
        button.add_css_class("shelf-card");
        let (open, pkg) = (self.open.clone(), pkg.clone());
        button.connect_clicked(move |_| open(pkg.clone()));
        button
    }

    /// The apps tried last, newest first.
    fn fill_tried(&self) {
        let mut tried = nix_app_center_core::load_tried().tried;
        tried.sort_by_key(|e| std::cmp::Reverse(e.last_tried));
        for e in tried.into_iter().take(SHELF) {
            let icon = e
                .out_paths
                .iter()
                .find_map(|p| desktop_icon(std::path::Path::new(p)));
            let line = t("Tried {}").replace(
                "{}",
                &crate::util::format_relative(e.last_tried as i64).to_lowercase(),
            );
            let icon = ui::theme_icon(icon.as_ref(), icon::ROW);
            self.shelf
                .append(&self.shelf_card(&e.package, &line, &icon));
        }
    }

    /// Fills the shelf's free places with popular apps, icons fetched aside.
    pub fn suggest(&self, items: &[(Package, Option<String>)]) {
        let mut free = SHELF.saturating_sub(self.count());
        let installed: std::collections::HashSet<String> = nix_app_center_core::profile_apps()
            .into_iter()
            .map(|a| a.pname.to_lowercase())
            .collect();
        for (pkg, icon_url) in items {
            if free == 0 {
                break;
            }
            if installed.contains(&pkg.attr.to_lowercase()) {
                continue;
            }
            let line = pkg.description.lines().next().unwrap_or_default();
            let icon = AppItem::new(pkg.clone(), icon_url.clone()).icon(icon::ROW);
            let card = self.shelf_card(pkg, line, icon.widget());
            self.shelf.append(&card);
            free -= 1;
        }
    }

    fn count(&self) -> usize {
        let mut n = 0;
        while self.shelf.child_at_index(n as i32).is_some() {
            n += 1;
        }
        n
    }

    /// What the last update check found for the user's apps.
    pub fn set_channel(&self, apps: &[AppUpdate]) {
        ui::clear(&self.channel);
        // Nothing moved: Updates says the rest.
        self.channel.set_visible(!apps.is_empty());
        if apps.is_empty() {
            return;
        }
        let update = action(
            &crate::util::plural("Update {} app", "Update {} apps", apps.len() as i64),
            Kind::Suggested,
        );
        update.set_action_name(Some("app.show-tab"));
        update.set_action_target_value(Some(&"updates".to_variant()));
        let cards = ui::mini_grid();
        for u in apps {
            let info = gio_unix::DesktopAppInfo::from_filename(&u.app.desktop_file);
            let icon = info.as_ref().and_then(gtk::gio::prelude::AppInfoExt::icon);
            let name = info.map_or_else(
                || u.app.pname.clone(),
                |i| gtk::gio::prelude::AppInfoExt::name(&i).to_string(),
            );
            cards.append(&ui::mini_card(
                &ui::theme_icon(icon.as_ref(), icon::ROW),
                &name,
                &format!("{} → {}", u.app.version, u.new_version),
                "dim-label",
            ));
        }
        self.channel.append(&ui::section(
            &t("Your Channel"),
            None,
            Some(&update),
            &cards,
        ));
    }
}

/// The icon of the first desktop file a store path ships.
fn desktop_icon(out: &std::path::Path) -> Option<gtk::gio::Icon> {
    use gtk::gio::prelude::AppInfoExt;
    std::fs::read_dir(out.join("share/applications"))
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "desktop"))
        .find_map(|p| gio_unix::DesktopAppInfo::from_filename(p)?.icon())
}
