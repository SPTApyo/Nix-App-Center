//! The icon of an app, sharp at every display scale.

use gtk::prelude::*;
use nix_app_center_core::Package;
use std::cell::RefCell;
use std::rc::Rc;

use super::tokens::icon::SYMBOL;

/// An app's icon: the colored tile of its family, a shimmer while the image
/// loads, then the image resampled to the very pixels it covers.
#[derive(Clone)]
pub struct AppIcon {
    root: gtk::Stack,
    image: gtk::Image,
    px: i32,
    /// Kept to draw again when the display scale changes.
    bytes: Rc<RefCell<Option<gtk::glib::Bytes>>>,
}

impl AppIcon {
    /// The family tile of `pkg`, `px` square.
    pub fn new(pkg: &Package, px: i32) -> Self {
        let root = gtk::Stack::new();
        root.set_size_request(px, px);
        root.set_halign(gtk::Align::Center);
        root.set_valign(gtk::Align::Center);
        // The glyph's own expand would reach the row.
        root.set_hexpand(false);
        let (glyph, class) = family(pkg);
        let shimmer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        shimmer.add_css_class("icon-shimmer");
        let image = gtk::Image::builder().pixel_size(px).build();
        root.add_named(&tile(glyph, class, px), Some("family"));
        root.add_named(&shimmer, Some("loading"));
        root.add_named(&image, Some("image"));

        let bytes: Rc<RefCell<Option<gtk::glib::Bytes>>> = Rc::default();
        image.connect_scale_factor_notify({
            let bytes = bytes.clone();
            move |image| {
                let texture = bytes
                    .borrow()
                    .as_ref()
                    .and_then(|b| texture(b, px * image.scale_factor()));
                if texture.is_some() {
                    image.set_paintable(texture.as_ref());
                }
            }
        });
        Self {
            root,
            image,
            px,
            bytes,
        }
    }

    pub fn widget(&self) -> &gtk::Stack {
        &self.root
    }

    /// Shows the image at `url`, fetched aside unless already there.
    pub fn load(&self, url: String) {
        if let Some(bytes) = nix_app_center_core::cached_bytes_if_present(&url) {
            self.show(bytes);
            return;
        }
        self.root.set_visible_child_name("loading");
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let _ = tx.send_blocking(nix_app_center_core::cached_fetch_bytes(&url));
        });
        let icon = self.clone();
        gtk::glib::spawn_future_local(async move {
            match rx.recv().await {
                Ok(Some(bytes)) => icon.show(bytes),
                _ => icon.root.set_visible_child_name("family"),
            }
        });
    }

    /// Shows the image in `bytes`, or the family tile when unreadable.
    pub fn show(&self, bytes: Vec<u8>) {
        let bytes = gtk::glib::Bytes::from_owned(bytes);
        match texture(&bytes, self.px * self.image.scale_factor()) {
            Some(texture) => {
                self.image.set_paintable(Some(&texture));
                self.bytes.replace(Some(bytes));
                self.root.set_visible_child_name("image");
            }
            None => self.root.set_visible_child_name("family"),
        }
    }
}

/// An icon of the system's theme, or a generic tile when it has none: a
/// menu entry can name an icon its package does not ship.
pub fn theme_icon(icon: Option<&gtk::gio::Icon>, px: i32) -> gtk::Widget {
    let theme = gtk::gdk::Display::default().map(|d| gtk::IconTheme::for_display(&d));
    let found = icon.filter(|i| {
        !i.is::<gtk::gio::ThemedIcon>() || theme.as_ref().is_some_and(|t| t.has_gicon(*i))
    });
    match found {
        Some(i) => {
            let image = gtk::Image::from_gicon(i);
            image.set_pixel_size(px);
            image.set_valign(gtk::Align::Center);
            image.upcast()
        }
        None => tile("package-x-generic-symbolic", "kind-generic", px).upcast(),
    }
}

/// The image in `data` fit in a `px` square, its proportions kept.
fn texture(data: &gtk::glib::Bytes, px: i32) -> Option<gtk::gdk::Texture> {
    let stream = gtk::gio::MemoryInputStream::from_bytes(data);
    let pixbuf = gtk::gdk_pixbuf::Pixbuf::from_stream_at_scale(
        &stream,
        px,
        px,
        true,
        gtk::gio::Cancellable::NONE,
    )
    .ok()?;
    Some(gtk::gdk::Texture::for_pixbuf(&pixbuf))
}

/// A colored tile with a white glyph.
fn tile(glyph: &str, class: &str, px: i32) -> gtk::Box {
    let tile = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    tile.set_size_request(px, px);
    tile.set_halign(gtk::Align::Center);
    tile.set_valign(gtk::Align::Center);
    tile.set_hexpand(false);
    tile.add_css_class("fallback-tile");
    tile.add_css_class(class);
    if px <= super::icon::ROW {
        tile.add_css_class("small");
    }
    let image = gtk::Image::from_icon_name(glyph);
    // Three quarters of the tile, in whole grids.
    image.set_pixel_size((px * 3 / 4 / SYMBOL).max(1) * SYMBOL);
    image.set_hexpand(true);
    tile.append(&image);
    tile
}

/// Glyph and color class of a package without an icon, by family.
fn family(pkg: &Package) -> (&'static str, &'static str) {
    use nix_app_center_core::IconKind::*;
    match pkg.icon_kind() {
        Game => ("applications-games-symbolic", "kind-game"),
        Audio => ("audio-x-generic-symbolic", "kind-audio"),
        Video => ("video-x-generic-symbolic", "kind-video"),
        Graphics => ("applications-graphics-symbolic", "kind-graphics"),
        Office => ("x-office-document-symbolic", "kind-office"),
        Development => ("applications-engineering-symbolic", "kind-development"),
        Terminal => ("utilities-terminal-symbolic", "kind-terminal"),
        Internet => ("web-browser-symbolic", "kind-internet"),
        Security => ("security-high-symbolic", "kind-security"),
        Science => ("applications-science-symbolic", "kind-science"),
        Education => ("accessories-dictionary-symbolic", "kind-education"),
        System => ("emblem-system-symbolic", "kind-system"),
        Font => ("font-x-generic-symbolic", "kind-font"),
        Theme => ("preferences-desktop-appearance-symbolic", "kind-theme"),
        Library => ("application-x-addon-symbolic", "kind-library"),
        Generic => ("package-x-generic-symbolic", "kind-generic"),
    }
}
