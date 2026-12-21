//! A category page: New & Updated, then Other Software.

use adw::prelude::*;
use nix_app_center_core::Package;
use relm4::factory::FactoryVecDeque;
use relm4::prelude::*;

use crate::components::AppTile;
use crate::i18n::t;
use crate::ui::{self, space, width};
use crate::util::AppItem;

type Section = Vec<(Package, Option<String>)>;

pub struct CategoryModel {
    label: String,
    recent: FactoryVecDeque<AppTile>,
    others: FactoryVecDeque<AppTile>,
    loading: bool,
    has_recent: bool,
    has_others: bool,
}

#[derive(Debug)]
pub enum CategoryMsg {
    Loaded((Section, Section)),
    Open(Package),
}

#[relm4::component(pub)]
impl SimpleComponent for CategoryModel {
    type Init = (&'static [&'static str], String); // (slug union, label)
    type Input = CategoryMsg;
    type Output = Package;

    view! {
        adw::NavigationPage {
            set_title: &model.label,

            #[wrap(Some)]
            set_child = &adw::ToolbarView {
                add_top_bar = &adw::HeaderBar {},

                #[wrap(Some)]
                #[name(scroller)]
                set_content = &gtk::ScrolledWindow {
                    set_vexpand: true,

                    ui::column(width::TILES) -> adw::Clamp {
                        set_margin_top: space::L,
                        set_margin_bottom: space::L,

                        gtk::Box {
                            set_orientation: gtk::Orientation::Vertical,
                            set_spacing: space::S,

                            #[local_ref]
                            skeleton -> gtk::FlowBox {
                                #[watch]
                                set_visible: model.loading,
                            },

                            ui::empty_page(
                                "edit-find-symbolic",
                                &t("Nothing to Show"),
                                &t("None of these apps are in nixpkgs"),
                            ) -> adw::StatusPage {
                                #[watch]
                                set_visible: !model.loading && !model.has_recent && !model.has_others,
                            },

                            ui::section_title(&t("New & Updated")) -> gtk::Label {
                                #[watch]
                                set_visible: model.has_recent,
                            },
                            #[local_ref]
                            recent_flow -> gtk::FlowBox {
                                #[watch]
                                set_visible: model.has_recent,
                            },

                            ui::section_title(&t("Other Software")) -> gtk::Label {
                                #[watch]
                                set_visible: model.has_others,
                                set_margin_top: space::S,
                            },
                            #[local_ref]
                            others_flow -> gtk::FlowBox {
                                #[watch]
                                set_visible: model.has_others,
                            },
                        }
                    }
                }
            }
        }
    }

    fn init(
        (slugs, label): Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let recent = FactoryVecDeque::builder()
            .launch(ui::tile_grid(3))
            .forward(sender.input_sender(), CategoryMsg::Open);
        let others = FactoryVecDeque::builder()
            .launch(ui::tile_grid(3))
            .forward(sender.input_sender(), CategoryMsg::Open);

        let model = CategoryModel {
            label: t(&label),
            recent,
            others,
            loading: true,
            has_recent: false,
            has_others: false,
        };
        let recent_flow: &gtk::FlowBox = model.recent.widget();
        let others_flow: &gtk::FlowBox = model.others.widget();
        let skeleton = ui::skeleton_grid(9);
        let widgets = view_output!();
        crate::util::smooth_scroll(&widgets.scroller);

        let s = sender.input_sender().clone();
        std::thread::spawn(move || {
            let _ = s.send(CategoryMsg::Loaded(
                nix_app_center_core::category_sections_union(slugs, 200),
            ));
        });

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            CategoryMsg::Loaded((recent_items, others_items)) => {
                self.has_recent = !recent_items.is_empty();
                self.has_others = !others_items.is_empty();

                let mut g = self.recent.guard();
                for (p, icon) in recent_items {
                    g.push_back(AppItem::new(p, icon));
                }
                drop(g);

                let mut g = self.others.guard();
                for (p, icon) in others_items {
                    g.push_back(AppItem::new(p, icon));
                }
                drop(g);

                self.loading = false;
            }
            CategoryMsg::Open(pkg) => {
                let _ = sender.output(pkg);
            }
        }
    }
}
