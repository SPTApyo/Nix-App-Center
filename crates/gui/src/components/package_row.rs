//! A search result row; a click opens the details page, where the actions
//! are.

use adw::prelude::*;
use nix_app_center_core::{Package, Rating};
use relm4::factory::{DynamicIndex, FactoryComponent, FactorySender};
use relm4::RelmWidgetExt;

use crate::ui::{self, icon, space};
use crate::util::AppItem;

pub struct PackageRow {
    package: Package,
    rating: Option<Rating>,
    icon: ui::AppIcon,
}

#[derive(Debug)]
pub enum RowMsg {
    Open,
}

#[relm4::factory(pub)]
impl FactoryComponent for PackageRow {
    type Init = AppItem;
    type Input = RowMsg;
    type Output = Package; // activation opens the details page
    type CommandOutput = ();
    type ParentWidget = gtk::ListBox;

    view! {
        #[root]
        gtk::Box {
            set_spacing: space::S,
            set_margin_all: space::S,

            add_controller = gtk::GestureClick {
                connect_released[sender] => move |_, _, _, _| {
                    sender.input(RowMsg::Open);
                }
            },

            #[local_ref]
            icon -> gtk::Stack {},

            #[name(text)]
            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_valign: gtk::Align::Center,
                set_hexpand: true,
                set_spacing: space::XXS,

                gtk::Label {
                    set_label: &self.package.name,
                    set_xalign: 0.0,
                    set_ellipsize: gtk::pango::EllipsizeMode::End,
                    add_css_class: "heading",
                },
                gtk::Label {
                    set_label: &row_subtitle(&self.package),
                    set_xalign: 0.0,
                    set_ellipsize: gtk::pango::EllipsizeMode::End,
                    add_css_class: "dim-label",
                },
            },

            ui::live_pill(&self.package) -> gtk::Box {},
        }
    }

    fn init_model(item: Self::Init, _idx: &DynamicIndex, _sender: FactorySender<Self>) -> Self {
        Self {
            icon: item.icon(icon::TILE),
            package: item.package,
            rating: item.rating,
        }
    }

    fn init_widgets(
        &mut self,
        _index: &DynamicIndex,
        root: Self::Root,
        _returned_widget: &gtk::ListBoxRow,
        sender: FactorySender<Self>,
    ) -> Self::Widgets {
        let icon = self.icon.widget();
        let widgets = view_output!();
        if let Some(rating) = &self.rating {
            widgets.text.append(&ui::rating(rating));
        }
        widgets
    }

    fn update(&mut self, msg: Self::Input, sender: FactorySender<Self>) {
        match msg {
            RowMsg::Open => {
                let _ = sender.output(self.package.clone());
            }
        }
    }
}

fn row_subtitle(pkg: &Package) -> String {
    if !pkg.description.is_empty() {
        pkg.description.trim().to_string()
    } else if pkg.version.is_empty() {
        pkg.attr.clone()
    } else {
        format!("{} · {}", pkg.version, pkg.attr)
    }
}
