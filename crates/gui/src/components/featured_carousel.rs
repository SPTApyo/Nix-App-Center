//! The rotating featured banner of the home page.

use adw::prelude::*;

use crate::i18n::t;
use nix_app_center_core::Package;
use relm4::prelude::*;

use crate::ui::{icon, space};
use crate::util::AppItem;

pub struct FeaturedCarousel {
    carousel: adw::Carousel,
    /// Brand colors of the current slides.
    brand_css: gtk::CssProvider,
    slides: Vec<gtk::Widget>,
}

#[derive(Debug)]
pub enum FeaturedInput {
    Set(Vec<AppItem>),
    Open(Package),
    Prev,
    Next,
}

#[relm4::component(pub)]
impl SimpleComponent for FeaturedCarousel {
    type Init = ();
    type Input = FeaturedInput;
    type Output = Package;

    view! {
        gtk::Box {
            set_orientation: gtk::Orientation::Vertical,
            set_spacing: space::S,
            set_height_request: 220,

            gtk::Overlay {
                set_vexpand: true,

                #[local_ref]
                carousel -> adw::Carousel {
                    set_vexpand: true,
                    add_css_class: "card",
                },

                add_overlay = &gtk::Button {
                    set_icon_name: "go-previous-symbolic",
                    set_tooltip_text: Some(&t("Previous")),
                    set_halign: gtk::Align::Start,
                    set_valign: gtk::Align::Center,
                    set_margin_start: space::S,
                    add_css_class: "carousel-arrow",
                    add_css_class: "circular",
                    add_css_class: "flat",
                    connect_clicked => FeaturedInput::Prev,
                },
                add_overlay = &gtk::Button {
                    set_icon_name: "go-next-symbolic",
                    set_tooltip_text: Some(&t("Next")),
                    set_halign: gtk::Align::End,
                    set_valign: gtk::Align::Center,
                    set_margin_end: space::S,
                    add_css_class: "carousel-arrow",
                    add_css_class: "circular",
                    add_css_class: "flat",
                    connect_clicked => FeaturedInput::Next,
                },
            },

            #[local_ref]
            dots -> adw::CarouselIndicatorDots {
                set_carousel: Some(&carousel),
            },
        }
    }

    fn init(
        _: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let carousel = adw::Carousel::new();
        let dots = adw::CarouselIndicatorDots::new();

        let brand_css = gtk::CssProvider::new();
        if let Some(display) = gtk::gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &brand_css,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
        let model = FeaturedCarousel {
            carousel: carousel.clone(),
            brand_css,
            slides: Vec::new(),
        };
        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            FeaturedInput::Set(items) => {
                for w in self.slides.drain(..) {
                    self.carousel.remove(&w);
                }

                let dark = adw::StyleManager::default().is_dark();
                let mut css = String::new();
                for (idx, item) in items.into_iter().take(6).enumerate() {
                    let slide = build_slide(&item, idx, &sender);
                    // The app's brand color when declared.
                    let brand =
                        nix_app_center_core::brand_colors(&item.package).and_then(|(light, d)| {
                            if dark {
                                d.or(light)
                            } else {
                                light.or(d)
                            }
                        });
                    // Colors are validated `#rrggbb`.
                    if let Some(color) = brand {
                        slide.add_css_class(&format!("brand-{idx}"));
                        css.push_str(&format!(
                            "button.carousel-slide.brand-{idx} {{ background: {color}; }} \
                             button.carousel-slide.brand-{idx} label {{ color: {}; }}\n",
                            text_color(&color)
                        ));
                    }
                    self.carousel.append(&slide);
                    self.slides.push(slide.upcast());
                }
                self.brand_css.load_from_data(&css);
            }
            FeaturedInput::Open(pkg) => {
                let _ = sender.output(pkg);
            }
            FeaturedInput::Prev => self.scroll(-1),
            FeaturedInput::Next => self.scroll(1),
        }
    }
}

impl FeaturedCarousel {
    fn scroll(&self, dir: i32) {
        let n = self.carousel.n_pages() as i32;
        if n == 0 {
            return;
        }
        let pos = self.carousel.position().round() as i32;
        let target = (pos + dir).rem_euclid(n) as usize;
        if let Some(w) = self.slides.get(target) {
            self.carousel.scroll_to(w, true);
        }
    }
}

/// Black or white, whichever reads better on `hex`.
fn text_color(hex: &str) -> &'static str {
    let c = |i: usize| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0)) / 255.0;
    let luminance = 0.2126 * c(1) + 0.7152 * c(3) + 0.0722 * c(5);
    if luminance > 0.55 {
        "#000000"
    } else {
        "#ffffff"
    }
}

fn build_slide(
    item: &AppItem,
    idx: usize,
    sender: &ComponentSender<FeaturedCarousel>,
) -> gtk::Button {
    let name = gtk::Label::builder()
        .label(&item.package.name)
        .xalign(0.0)
        .wrap(true)
        .build();
    name.add_css_class("title-1");

    let summary = gtk::Label::builder()
        .label(&item.package.description)
        .xalign(0.0)
        .wrap(true)
        .lines(2)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();

    let text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .valign(gtk::Align::Center)
        .spacing(space::XS)
        .build();
    text.append(&name);
    text.append(&summary);

    let inner = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .spacing(space::L)
        .build();
    inner.append(item.icon(icon::BANNER).widget());
    inner.append(&text);

    let btn = gtk::Button::builder()
        .child(&inner)
        .hexpand(true)
        .vexpand(true)
        .build();
    btn.add_css_class("carousel-slide");
    btn.add_css_class(&format!("carousel-slide-{}", idx % 6));

    let pkg = item.package.clone();
    let s = sender.clone();
    btn.connect_clicked(move |_| {
        s.input(FeaturedInput::Open(pkg.clone()));
    });

    btn
}
