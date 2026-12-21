//! The app tile of every grid: icon, name, installed pill and description.
//! A click opens the details page.

use gtk::prelude::*;
use nix_app_center_core::Package;
use relm4::factory::{DynamicIndex, FactoryComponent, FactorySender};

use crate::ui::{self, icon, space};
use crate::util::AppItem;

pub struct AppTile {
    package: Package,
    icon: ui::AppIcon,
}

#[derive(Debug)]
pub enum TileMsg {
    Open,
}

#[relm4::factory(pub)]
impl FactoryComponent for AppTile {
    type Init = AppItem;
    type Input = TileMsg;
    type Output = Package; // click opens the details page
    type CommandOutput = ();
    type ParentWidget = gtk::FlowBox;

    view! {
        #[root]
        gtk::Button {
            add_css_class: "card",
            add_css_class: "app-tile",
            set_width_request: 190,
            set_hexpand: true,
            connect_clicked => TileMsg::Open,

            gtk::Box {
                set_spacing: space::S,

                #[local_ref]
                icon -> gtk::Stack {},

                gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,
                    set_valign: gtk::Align::Center,
                    set_hexpand: true,
                    set_spacing: space::XS,

                    gtk::Box {
                        set_spacing: space::XS,

                        gtk::Label {
                            set_label: &self.package.name,
                            set_xalign: 0.0,
                            set_hexpand: true,
                            // Three columns fit the page.
                            set_max_width_chars: 12,
                            set_width_chars: 0,
                            set_ellipsize: gtk::pango::EllipsizeMode::End,
                            add_css_class: "app-tile-name",
                        },

                        ui::live_pill(&self.package) -> gtk::Box {},
                    },
                    gtk::Label {
                        set_label: self.package.description.trim(),
                        set_xalign: 0.0,
                        set_yalign: 0.0,
                        set_wrap: true,
                        // Long words must not widen the tile.
                        set_wrap_mode: gtk::pango::WrapMode::WordChar,
                        set_lines: 2,
                        set_max_width_chars: 16,
                        set_width_chars: 0,
                        set_ellipsize: gtk::pango::EllipsizeMode::End,
                        add_css_class: "dim-label",
                    },
                },
            },
        }
    }

    fn init_model(item: Self::Init, _idx: &DynamicIndex, _sender: FactorySender<Self>) -> Self {
        Self {
            icon: item.icon(icon::TILE),
            package: item.package,
        }
    }

    fn init_widgets(
        &mut self,
        _index: &DynamicIndex,
        root: Self::Root,
        _returned_widget: &gtk::FlowBoxChild,
        sender: FactorySender<Self>,
    ) -> Self::Widgets {
        let icon = self.icon.widget();
        let widgets = view_output!();
        widgets
    }

    fn update(&mut self, msg: Self::Input, sender: FactorySender<Self>) {
        match msg {
            TileMsg::Open => {
                let _ = sender.output(self.package.clone());
            }
        }
    }
}
