//! The icon of an app, sharp at every display scale.

use gtk::prelude::*;
use nix_app_center_core::Package;
use std::cell::RefCell;
use std::rc::Rc;

/// An app's icon: the drawing of its family, a shimmer while the image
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
    /// The family icon of `pkg`, `px` square.
    pub fn new(pkg: &Package, px: i32) -> Self {
        let root = gtk::Stack::new();
        root.set_size_request(px, px);
        root.set_halign(gtk::Align::Center);
        root.set_valign(gtk::Align::Center);
        let shimmer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        shimmer.add_css_class("icon-shimmer");
        let image = gtk::Image::builder().pixel_size(px).build();
        root.add_named(&drawing(family(pkg), px), Some("family"));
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

    /// Shows the image in `bytes`, or the family icon when unreadable.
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

/// An icon of the system's theme, or a generic one when it has none: a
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
        None => drawing("nix-app-center-kind-generic", px).upcast(),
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

/// One of the app's own full color icons.
fn drawing(name: &str, px: i32) -> gtk::Image {
    gtk::Image::builder()
        .icon_name(name)
        .pixel_size(px)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .build()
}

/// The icon of a package that has none, by family.
fn family(pkg: &Package) -> &'static str {
    use nix_app_center_core::IconKind::*;
    match pkg.icon_kind() {
        Game => "nix-app-center-kind-game",
        Audio => "nix-app-center-kind-audio",
        Video => "nix-app-center-kind-video",
        Graphics => "nix-app-center-kind-graphics",
        Office => "nix-app-center-kind-office",
        Development => "nix-app-center-kind-development",
        Terminal => "nix-app-center-kind-terminal",
        Internet => "nix-app-center-kind-internet",
        Security => "nix-app-center-kind-security",
        Science => "nix-app-center-kind-science",
        Education => "nix-app-center-kind-education",
        System => "nix-app-center-kind-system",
        Font => "nix-app-center-kind-font",
        Theme => "nix-app-center-kind-theme",
        Library => "nix-app-center-kind-library",
        Generic => "nix-app-center-kind-generic",
    }
}
