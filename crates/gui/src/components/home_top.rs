//! The top of Explore: a search field with suggestions, apps to try
//! without installing, and what moved in the user's channel.

use std::rc::Rc;

use adw::prelude::*;
use nix_app_center_core::{AppUpdate, Package};

use crate::i18n::t;
use crate::views::history::{card_widget, Card};

/// How many apps the try shelf shows.
const SHELF: usize = 3;

pub struct HomeTop {
    pub widget: gtk::Box,
    shelf: gtk::FlowBox,
    channel: gtk::Box,
    open: Rc<dyn Fn(Package)>,
}

/// Suggestions under the search field: (label, query).
fn chips() -> Vec<(String, &'static str)> {
    vec![
        (t("Web browsers"), "browser"),
        (t("Video editing"), "video editor"),
        (t("Games"), "game"),
        (t("The rg command"), "rg"),
    ]
}

fn heading(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class("title-4");
    l.set_xalign(0.0);
    l.set_hexpand(true);
    l
}

pub fn build(search: Rc<dyn Fn(String)>, open: Rc<dyn Fn(Package)>) -> HomeTop {
    let widget = gtk::Box::new(gtk::Orientation::Vertical, 14);
    widget.set_margin_bottom(12);

    let entry = gtk::SearchEntry::builder()
        .placeholder_text(t("Search 120 000 packages, or a command like rg"))
        .hexpand(true)
        .build();
    entry.add_css_class("home-search");
    entry.connect_activate({
        let search = search.clone();
        move |e| {
            let q = e.text().to_string();
            if !q.trim().is_empty() {
                search(q);
            }
        }
    });
    widget.append(&entry);
    let chip_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    for (label, query) in chips() {
        let chip = gtk::Button::with_label(&label);
        chip.add_css_class("pill");
        chip.add_css_class("home-chip");
        let search = search.clone();
        chip.connect_clicked(move |_| search(query.to_string()));
        chip_row.append(&chip);
    }
    widget.append(&chip_row);

    widget.append(&heading(&t("Try Without Installing")));
    let shelf = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(true)
        .min_children_per_line(1)
        .max_children_per_line(SHELF as u32)
        .column_spacing(12)
        .row_spacing(12)
        .build();
    widget.append(&shelf);

    let channel = gtk::Box::new(gtk::Orientation::Vertical, 10);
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
    fn shelf_card(&self, pkg: &Package, line: String, icon: Option<gtk::gio::Icon>) -> gtk::Button {
        let name = if pkg.name.is_empty() {
            pkg.attr.clone()
        } else {
            pkg.name.clone()
        };
        let content = card_widget(&Card {
            icon,
            icon_name: "application-x-executable-symbolic",
            name,
            detail: line,
            tone: "dim-label",
        });
        content.remove_css_class("history-card");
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
            self.shelf.append(&self.shelf_card(&e.package, line, icon));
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
            let card = self.shelf_card(pkg, t("Runs without installing"), None);
            if let (Some(url), Some(image)) = (icon_url.clone(), first_image(&card)) {
                let (tx, rx) = async_channel::bounded::<Vec<u8>>(1);
                std::thread::spawn(move || {
                    if let Some(bytes) = nix_app_center_core::cached_fetch_bytes(&url) {
                        let _ = tx.send_blocking(bytes);
                    }
                });
                gtk::glib::spawn_future_local(async move {
                    if let Ok(bytes) = rx.recv().await {
                        let icon = gtk::gio::BytesIcon::new(&gtk::glib::Bytes::from_owned(bytes));
                        image.set_from_gicon(&icon);
                    }
                });
            }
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
        while let Some(c) = self.channel.first_child() {
            self.channel.remove(&c);
        }
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        head.append(&heading(&t("Your Channel")));
        if !apps.is_empty() {
            let update = gtk::Button::with_label(&crate::util::plural(
                "Update {} app",
                "Update {} apps",
                apps.len() as i64,
            ));
            update.add_css_class("suggested-action");
            update.add_css_class("pill");
            update.set_action_name(Some("app.show-tab"));
            update.set_action_target_value(Some(&"updates".to_variant()));
            head.append(&update);
        }
        self.channel.append(&head);
        if apps.is_empty() {
            self.channel
                .append(&crate::util::dim_label(&t("Your apps are up to date.")));
        } else {
            let cards = gtk::FlowBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .max_children_per_line(4)
                .column_spacing(8)
                .row_spacing(8)
                .build();
            for u in apps {
                let info = gtk::gio::DesktopAppInfo::from_filename(&u.app.desktop_file);
                cards.append(&card_widget(&Card {
                    icon: info.as_ref().and_then(gtk::gio::prelude::AppInfoExt::icon),
                    icon_name: "application-x-executable-symbolic",
                    name: info.map_or_else(
                        || u.app.pname.clone(),
                        |i| gtk::gio::prelude::AppInfoExt::name(&i).to_string(),
                    ),
                    detail: format!("{} → {}", u.app.version, u.new_version),
                    tone: "dim-label",
                }));
            }
            self.channel.append(&cards);
        }
        self.channel.set_visible(true);
    }
}

/// The first image inside `widget`: the card's icon.
fn first_image(widget: &impl IsA<gtk::Widget>) -> Option<gtk::Image> {
    let mut child = widget.first_child();
    while let Some(c) = child {
        if let Ok(image) = c.clone().downcast::<gtk::Image>() {
            return Some(image);
        }
        if let Some(found) = first_image(&c) {
            return Some(found);
        }
        child = c.next_sibling();
    }
    None
}

/// The icon of the first desktop file a store path ships.
fn desktop_icon(out: &std::path::Path) -> Option<gtk::gio::Icon> {
    use gtk::gio::prelude::AppInfoExt;
    std::fs::read_dir(out.join("share/applications"))
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "desktop"))
        .find_map(|p| gtk::gio::DesktopAppInfo::from_filename(p)?.icon())
}
