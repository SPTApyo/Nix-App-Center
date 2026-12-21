//! Screenshots, drawn sharp when shown smaller than they are.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

mod imp {
    use super::*;
    use std::cell::OnceCell;

    #[derive(Default)]
    pub struct Photo {
        pub texture: OnceCell<gtk::gdk::Texture>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Photo {
        const NAME: &'static str = "NacPhoto";
        type Type = super::Photo;
        type Interfaces = (gtk::gdk::Paintable,);
    }

    impl ObjectImpl for Photo {}

    impl PaintableImpl for Photo {
        fn intrinsic_width(&self) -> i32 {
            self.texture.get().map_or(0, |t| t.width())
        }

        fn intrinsic_height(&self) -> i32 {
            self.texture.get().map_or(0, |t| t.height())
        }

        fn snapshot(&self, snapshot: &gtk::gdk::Snapshot, width: f64, height: f64) {
            let (Some(texture), Some(snapshot)) =
                (self.texture.get(), snapshot.downcast_ref::<gtk::Snapshot>())
            else {
                return;
            };
            let bounds = gtk::graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
            snapshot.append_scaled_texture(texture, gtk::gsk::ScalingFilter::Trilinear, &bounds);
        }
    }
}

glib::wrapper! {
    /// An image that averages its pixels when shrunk. A plain texture drops
    /// most of them, which breaks the text of a screenshot.
    pub struct Photo(ObjectSubclass<imp::Photo>) @implements gtk::gdk::Paintable;
}

impl Photo {
    /// The image in `data`; `None` when unreadable.
    pub fn from_bytes(data: Vec<u8>) -> Option<Self> {
        let texture = gtk::gdk::Texture::from_bytes(&glib::Bytes::from_owned(data)).ok()?;
        let photo: Self = glib::Object::new();
        photo.imp().texture.set(texture).ok()?;
        Some(photo)
    }
}
