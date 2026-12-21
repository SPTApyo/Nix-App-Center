//! The screenshots of an app: a strip on its page, and a viewer to go through
//! them in full size.

use adw::prelude::*;
use gtk::glib::{self, clone};

use crate::i18n::t;
use crate::ui::{self, space, width, Photo};

/// Height of the strip, less when the window is too narrow for a wide shot.
const HEIGHT: i32 = 400;

pub struct Screenshots {
    root: gtk::Overlay,
    /// One button per screenshot, in the order of the app's metadata.
    strip: gtk::Box,
    /// The part of the strip in view.
    view: gtk::Adjustment,
}

impl Screenshots {
    pub fn new() -> Self {
        let strip = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
        let scroller = gtk::ScrolledWindow::builder()
            .child(&strip)
            .hscrollbar_policy(gtk::PolicyType::External)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .overflow(gtk::Overflow::Hidden)
            .build();
        scroller.add_css_class("screenshots");
        let root = gtk::Overlay::builder()
            .child(&scroller)
            .visible(false)
            .build();
        let view = scroller.hadjustment();
        let [previous, next] = arrows(&root);
        for (arrow, forward) in [(&previous, false), (&next, true)] {
            arrow.connect_clicked(clone!(
                #[weak]
                strip,
                #[weak]
                view,
                move |_| slide(&strip, &view, forward)
            ));
        }
        let update = move |view: &gtk::Adjustment| {
            let mut more = [
                view.value() > view.lower() + 1.0,
                view.value() < view.upper() - view.page_size() - 1.0,
            ];
            if is_rtl(&previous) {
                more.reverse();
            }
            previous.set_sensitive(more[0]);
            next.set_sensitive(more[1]);
        };
        update(&view);
        view.connect_value_changed(update.clone());
        view.connect_changed(update);
        view.connect_page_size_notify(clone!(
            #[weak]
            strip,
            move |view| {
                // Sizes cannot change while GTK gives them.
                glib::idle_add_local_once(clone!(
                    #[weak]
                    view,
                    move || fit(&strip, &view)
                ));
            }
        ));
        Self { root, strip, view }
    }

    pub fn widget(&self) -> &gtk::Overlay {
        &self.root
    }

    /// Makes room for the screenshots of the app `name`, one per caption.
    pub fn expect(&self, name: &str, captions: Vec<Option<String>>) {
        ui::clear(&self.strip);
        self.root.set_visible(!captions.is_empty());
        for caption in captions {
            let picture = gtk::Picture::builder()
                .content_fit(gtk::ContentFit::ScaleDown)
                .alternative_text(caption.as_deref().unwrap_or(name))
                .build();
            let slot = gtk::Button::builder()
                .child(&picture)
                .overflow(gtk::Overflow::Hidden)
                .tooltip_text(caption.unwrap_or_else(|| t("Enlarge")))
                .sensitive(false)
                .build();
            slot.add_css_class("skeleton");
            slot.set_cursor_from_name(Some("zoom-in"));
            slot.connect_clicked(open);
            self.strip.append(&slot);
        }
        fit(&self.strip, &self.view);
    }

    /// Shows the screenshot `index`, or drops its place when it has none.
    pub fn fill(&self, index: usize, texture: Option<gtk::gdk::Texture>) {
        let slots = slots(&self.strip);
        let Some((slot, picture)) = slots.get(index) else {
            return;
        };
        let photo = texture.map(|t| Photo::new(t, self.root.scale_factor()));
        slot.remove_css_class("skeleton");
        slot.set_sensitive(true);
        slot.set_visible(photo.is_some());
        picture.set_paintable(photo.as_ref());
        self.root
            .set_visible(slots.iter().any(|(slot, _)| slot.get_visible()));
        fit(&self.strip, &self.view);
    }
}

/// The buttons of the strip and the picture in each.
fn slots(strip: &impl IsA<gtk::Widget>) -> Vec<(gtk::Button, gtk::Picture)> {
    std::iter::successors(strip.first_child(), |w| w.next_sibling())
        .filter_map(|w| {
            let slot = w.downcast::<gtk::Button>().ok()?;
            let picture = slot.child().and_downcast()?;
            Some((slot, picture))
        })
        .collect()
}

fn is_rtl(widget: &impl IsA<gtk::Widget>) -> bool {
    widget.direction() == gtk::TextDirection::Rtl
}

/// Gives the screenshots one height, and none more width than the page.
fn fit(strip: &gtk::Box, view: &gtk::Adjustment) {
    let room = match view.page_size() as i32 {
        0 => width::PAGE,
        room => room,
    };
    let height = HEIGHT.min(room * 9 / 16);
    for (slot, picture) in slots(strip) {
        let shown = picture.paintable().map_or(height * 16 / 9, |photo| {
            let (w, h) = (photo.intrinsic_width(), photo.intrinsic_height().max(1));
            w * height.min(h) / h
        });
        slot.set_size_request(shown.min(room), height);
    }
}

/// Slides the strip to the start of the next screenshot on that side.
fn slide(strip: &gtk::Box, view: &gtk::Adjustment, forward: bool) {
    let now = view.value();
    let starts = slots(strip)
        .into_iter()
        .filter_map(|(slot, _)| slot.compute_bounds(strip))
        .map(|bounds| f64::from(bounds.x()));
    let target = if forward != is_rtl(strip) {
        starts.filter(|x| *x > now + 1.0).reduce(f64::min)
    } else {
        starts.filter(|x| *x < now - 1.0).reduce(f64::max)
    };
    if let Some(target) = target {
        let last = view.upper() - view.page_size();
        let value = adw::PropertyAnimationTarget::new(view, "value");
        adw::TimedAnimation::new(strip, now, target.min(last), 300, value).play();
    }
}

/// The previous and next buttons over `overlay`. The stylesheet hides the
/// one that leads nowhere.
fn arrows(overlay: &gtk::Overlay) -> [gtk::Button; 2] {
    [
        (
            "go-previous-symbolic",
            t("Previous Screenshot"),
            gtk::Align::Start,
        ),
        ("go-next-symbolic", t("Next Screenshot"), gtk::Align::End),
    ]
    .map(|(icon, tooltip, side)| {
        let arrow = gtk::Button::builder()
            .icon_name(icon)
            .tooltip_text(tooltip)
            .halign(side)
            .valign(gtk::Align::Center)
            .build();
        arrow.add_css_class("osd");
        arrow.add_css_class("circular");
        arrow.add_css_class("slide-arrow");
        overlay.add_overlay(&arrow);
        arrow
    })
}

/// Opens the viewer on the screenshot of `slot`.
fn open(slot: &gtk::Button) {
    let Some(strip) = slot.parent() else { return };
    let shown: Vec<_> = slots(&strip)
        .into_iter()
        .filter(|(_, picture)| picture.paintable().is_some())
        .collect();
    let first = shown.iter().position(|(other, _)| other == slot);
    let carousel = adw::Carousel::builder()
        .spacing(space::L as u32)
        .margin_start(space::S)
        .margin_end(space::S)
        .vexpand(true)
        .build();
    for (_, small) in &shown {
        let large = gtk::Picture::builder()
            .content_fit(gtk::ContentFit::ScaleDown)
            .hexpand(true)
            .build();
        large.set_paintable(small.paintable().as_ref());
        large.set_alternative_text(small.alternative_text().as_deref());
        carousel.append(&large);
    }
    let overlay = gtk::Overlay::builder().child(&carousel).build();
    let [previous, next] = arrows(&overlay);
    let dots = adw::CarouselIndicatorDots::builder()
        .carousel(&carousel)
        .margin_top(space::XS)
        .margin_bottom(space::XS)
        .visible(shown.len() > 1)
        .build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&overlay);
    content.append(&dots);
    let dialog = ui::dialog_with("", ui::Size::Wide, &adw::HeaderBar::new(), &content);
    dialog.set_follows_content_size(true);

    for (arrow, step) in [(&previous, -1.0), (&next, 1.0)] {
        arrow.connect_clicked(clone!(
            #[weak]
            carousel,
            move |_| turn(&carousel, step)
        ));
    }
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(clone!(
        #[weak]
        carousel,
        #[upgrade_or]
        glib::Propagation::Proceed,
        move |_, key, _, _| {
            let step = match key {
                gtk::gdk::Key::Left => -1.0,
                gtk::gdk::Key::Right => 1.0,
                _ => return glib::Propagation::Proceed,
            };
            turn(&carousel, if is_rtl(&carousel) { -step } else { step });
            glib::Propagation::Stop
        }
    ));
    dialog.add_controller(keys);

    let update = clone!(
        #[weak]
        dialog,
        move |carousel: &adw::Carousel| {
            let page = carousel.position().round() as usize;
            previous.set_sensitive(page > 0);
            next.set_sensitive(page + 1 < shown.len());
            if let Some(title) = shown.get(page).and_then(|(_, p)| p.alternative_text()) {
                dialog.set_title(&title);
            }
        }
    );
    update(&carousel);
    carousel.connect_position_notify(update);
    dialog.present(Some(slot));
    // The carousel ignores a jump until it has a size.
    carousel.add_tick_callback(move |carousel, _| {
        if carousel.width() == 0 {
            return glib::ControlFlow::Continue;
        }
        carousel.scroll_to(&carousel.nth_page(first.unwrap_or(0) as u32), false);
        glib::ControlFlow::Break
    });
}

/// Slides the viewer by `step` pages.
fn turn(carousel: &adw::Carousel, step: f64) {
    let last = f64::from(carousel.n_pages().saturating_sub(1));
    let page = (carousel.position() + step).round().clamp(0.0, last);
    carousel.scroll_to(&carousel.nth_page(page as u32), true);
}
