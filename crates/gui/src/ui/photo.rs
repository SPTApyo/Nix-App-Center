//! Screenshots, drawn sharp when shown smaller than they are.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

/// The stylesheet's --radius-card, which cannot round a drawn image.
const CORNER: f32 = 12.0;

mod imp {
    use super::*;
    use std::cell::OnceCell;

    #[derive(Default)]
    pub struct Photo {
        pub texture: OnceCell<gtk::gdk::Texture>,
        pub scale: OnceCell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Photo {
        const NAME: &'static str = "NacPhoto";
        type Type = super::Photo;
        type Interfaces = (gtk::gdk::Paintable,);
    }

    impl ObjectImpl for Photo {}

    impl Photo {
        fn logical(&self, side: impl Fn(&gtk::gdk::Texture) -> i32) -> i32 {
            self.texture.get().map_or(0, side) / self.scale.get().unwrap_or(&1)
        }
    }

    impl PaintableImpl for Photo {
        fn intrinsic_width(&self) -> i32 {
            self.logical(|t| t.width())
        }

        fn intrinsic_height(&self) -> i32 {
            self.logical(|t| t.height())
        }

        fn snapshot(&self, snapshot: &gtk::gdk::Snapshot, width: f64, height: f64) {
            let (Some(texture), Some(snapshot)) =
                (self.texture.get(), snapshot.downcast_ref::<gtk::Snapshot>())
            else {
                return;
            };
            let bounds = gtk::graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
            snapshot.push_rounded_clip(&gtk::gsk::RoundedRect::from_rect(bounds, CORNER));
            snapshot.append_scaled_texture(texture, gtk::gsk::ScalingFilter::Trilinear, &bounds);
            snapshot.pop();
        }
    }
}

glib::wrapper! {
    /// An image that averages its pixels when shrunk. A plain texture drops
    /// most of them, which breaks the text of a screenshot.
    pub struct Photo(ObjectSubclass<imp::Photo>) @implements gtk::gdk::Paintable;
}

impl Photo {
    /// `texture` at its sharpest on a screen of that scale factor: one pixel
    /// of the image for one of the screen.
    pub fn new(texture: gtk::gdk::Texture, scale: i32) -> Self {
        let photo: Self = glib::Object::new();
        photo.imp().texture.get_or_init(|| texture);
        photo.imp().scale.get_or_init(|| scale.max(1));
        photo
    }
}
