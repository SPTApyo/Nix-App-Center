//! The details page, laid out like GNOME Software's. The sections are
//! widgets from `components::details`; this file assembles and loads them.

use adw::prelude::*;
use nix_app_center_core::{AppMeta, Package, Rating, Review};
use relm4::factory::FactoryVecDeque;
use relm4::prelude::*;

use crate::components::details::{
    attach_dialog, context_bar, infobox, license_tile, lozenge::Content, nix_editor,
    review_histogram, review_row, screenshot_carousel::ScreenshotCarousel, version_history_row,
};
use crate::components::AppTile;
use crate::i18n::t;
use crate::util::{
    esc, fallback_icon, stars_widget, texture_from_bytes, texture_from_bytes_sized, AppItem,
};

/// Section width.
const CLAMP_MAX: i32 = 860;
const CLAMP_TIGHTEN: i32 = 576;

/// Icon of the origin button.
const ORIGIN_ICON: &str = "nix-snowflake";

pub struct DetailModel {
    package: Package,
    meta: Option<AppMeta>,
    loading: bool,
    /// The app as a Nix profile already holds it.
    installed: Option<nix_app_center_core::ProfileApp>,
    /// True when Nix App Center writes the config; else `nix profile`.
    managed: bool,
    /// The `nix profile` element of this package.
    profile_name: Option<String>,
    profile_busy: bool,
    kept: bool,
    /// The NixOS module that sets the app up.
    module: Option<nix_app_center_core::NixOption>,
    /// File and line of the user's own configuration listing the app.
    declared: Option<(std::path::PathBuf, usize)>,
    /// A Flatpak, AppImage or nix-env install Nix App Center can remove.
    other: Option<nix_app_center_core::Installed>,
    home_module: Option<nix_app_center_core::NixOption>,
    /// nixpkgs versions of the app, newest first, for the history.
    nix_versions: Option<Vec<nix_app_center_core::VersionChoice>>,
    /// Choose a Version… was clicked before the versions arrived.
    choose_pending: bool,
    /// The newer version nixos-unstable has, if any.
    unstable: Option<nix_app_center_core::VersionChoice>,
    /// Module lookups still running.
    lookups: u8,
    /// Add to Configuration waits for them.
    keep_pending: bool,
    /// What the user allowed on this page for a proprietary or insecure app.
    consent: nix_app_center_core::Allowance,
    /// The configuration's own nixpkgs already accepts the app.
    config_allows: bool,
    /// The revision the app is held at.
    pin: Option<nix_app_center_core::Pin>,
    holding: bool,
    /// The app has its own user block, which a hold cannot rewrite.
    custom_blocks: bool,
    icon_tex: Option<gtk::gdk::Texture>,
    // Loaded apart; the flag tells pending from unknown.
    size_loaded: bool,
    closure_size: Option<u64>,
    /// The binary cache its flake offers, not used yet.
    offered_cache: Option<nix_app_center_core::Cache>,
    desc_expanded: bool,
    desc_needs_toggle: bool,
    // Screen scale, so images never upscale.
    scale: i32,
    // Feeds the header stars and the histogram.
    rating: Option<Rating>,
    shots: Vec<gtk::gdk::Texture>,
    shot_widths: Vec<i32>,
    lightbox_tex: Option<gtk::gdk::Texture>,
    lightbox_clamp: adw::Clamp,
    lightbox_visible: bool,
    stack: gtk::Stack,
    carousel: ScreenshotCarousel,
    star_box: gtk::Box,
    installs_label: gtk::Label,
    ctx_bar: gtk::Box,
    addons_box: gtk::Box,
    version_box: gtk::Box,
    problems_box: gtk::Box,
    license_box: gtk::Box,
    build_box: gtk::Box,
    /// One switch per recipe flag, with the recipe default.
    flag_rows: Vec<(String, bool, adw::SwitchRow)>,
    reviews_box: gtk::Box,
    dev_apps_box: gtk::Box,
    dev_apps_heading: gtk::Label,
    dev_tiles: FactoryVecDeque<AppTile>,
    similar_box: gtk::Box,
    similar_tiles: FactoryVecDeque<AppTile>,
    addon_tiles: FactoryVecDeque<AppTile>,
    toast_overlay: adw::ToastOverlay,
}

#[derive(Debug)]
pub enum DetailMsg {
    ConfigAllows(bool),
    Loaded(Box<AppMeta>),
    CacheOffered(Option<nix_app_center_core::Cache>),
    UseCache,
    LoadFailed,
    RatingLoaded(Rating),
    InstallsLoaded(u64),
    ReviewsLoaded(Vec<Review>),
    IconLoaded(Vec<u8>),
    ScreenshotLoaded(Vec<u8>, Option<String>),
    ShowShot(usize),
    DismissShot,
    /// Main button: run an app, open a shell for a CLI tool.
    Primary,
    /// Launches the installed copy.
    Open,
    /// The Flathub app shown is not this package.
    ReportMatch,
    Unmatch,
    /// `nix profile` add or remove, without a managed config.
    ProfileToggle,
    ProfileDone(Result<Option<String>, String>),
    /// The launch mode the primary button did not take.
    AltLaunch,
    Run,
    /// Keeps, or stops keeping.
    ToggleKeep,
    Keep,
    Unkeep,
    /// `nix shell` in a terminal, the try-first path for CLI tools.
    Shell,
    CopyCommand,
    /// Opens the Nix editor.
    AdvancedEdit,
    /// Blocks saved; Ok means the app is kept.
    BlocksSaved(Result<(), String>),
    /// Developer apps found in nixpkgs.
    DevAppsResolved(Vec<(Package, Option<String>)>),
    /// Similar apps from nixsoftware.org.
    SimilarResolved(Vec<(Package, Option<String>)>),
    /// An "Other Apps" tile clicked.
    OpenApp(Package),
    /// Opens the nixpkgs package of an add-on, found by name.
    OpenAddon(String),
    AddonMissing(String),
    /// `nix run` failed, with its last error line.
    RunFailed(String),
    SizeLoaded(Option<u64>),
    ModuleLoaded(Option<nix_app_center_core::NixOption>),
    DeclaredLoaded(Option<(std::path::PathBuf, usize)>),
    OtherLoaded(Option<nix_app_center_core::Installed>),
    HomeModuleLoaded(Option<nix_app_center_core::NixOption>),
    RemoveOther,
    TakeOver,
    /// Keeps the app with the switched build options.
    SaveBuildOptions,
    /// Holds the app at the revision in use, or releases it.
    ToggleHold,
    /// Holds the app at an earlier version.
    HoldAt(nix_app_center_core::VersionChoice),
    ChooseVersion,
    ChooseMode,
    KeepAs(nix_app_center_core::InstallMode),
    KeepNow,
    /// The user allowed the app, then the action that asked.
    Consent(nix_app_center_core::Allowance, Box<DetailMsg>),
    CopyName,
    Remove,
    TriedRemoved(Result<u64, String>),
    SetMode(nix_app_center_core::InstallMode),
    VersionsLoaded(Vec<nix_app_center_core::VersionChoice>),
    HistoryLoaded(Vec<nix_app_center_core::VersionChoice>),
    UnstableLoaded(Option<nix_app_center_core::VersionChoice>),
    Held(Result<Option<nix_app_center_core::Pin>, String>),
    ToggleDescription,
    /// Applies the configuration.
    ApplyConfig,
    Applied(Result<nix_app_center_core::ApplyOutcome, String>),
}

impl DetailModel {
    /// After keeping: an apply toast when attached, else the attach dialog.
    fn prompt_apply_or_attach(&self, sender: &ComponentSender<Self>) {
        let layout = nix_app_center_core::detect_layout();
        if nix_app_center_core::is_attached(&layout) {
            apply_toast(
                &self.toast_overlay,
                sender,
                &t("Added to your configuration. Apply it to install."),
            );
        } else {
            let overlay = self.toast_overlay.clone();
            let sender = sender.clone();
            attach_dialog::present(
                &self.toast_overlay,
                nix_app_center_core::attach_plan(&layout),
                move |res| match res {
                    Ok(()) => apply_toast(
                        &overlay,
                        &sender,
                        &t("Connected to your configuration. Apply it to install."),
                    ),
                    Err(e) => crate::util::toast(
                        &overlay,
                        &t("Could not connect: {}").replace("{}", &crate::util::tr_err(&e)),
                    ),
                },
            );
        }
    }
}

/// A toast with an Apply button.
fn apply_toast(overlay: &adw::ToastOverlay, sender: &ComponentSender<DetailModel>, text: &str) {
    let toast = adw::Toast::new(text);
    toast.set_button_label(Some(&t("Apply")));
    let s = sender.input_sender().clone();
    toast.connect_button_clicked(move |_| {
        let _ = s.send(DetailMsg::ApplyConfig);
    });
    overlay.add_toast(toast);
}

#[relm4::component(pub)]
impl SimpleComponent for DetailModel {
    type Init = Package;
    type Input = DetailMsg;
    /// A package to open in a new page.
    type Output = Package;

    view! {
        adw::NavigationPage {
            #[watch]
            set_title: &meta_name(&model.meta, &model.package.name),

            #[wrap(Some)]
            set_child = &adw::ToolbarView {
                add_top_bar = &adw::HeaderBar {},

                #[wrap(Some)]
                #[name(ready_page)]
                set_content = &gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,

                    // Never revealed: nixpkgs has no translation data.
                    adw::Banner {
                        set_button_label: Some(&t("Help _Translate")),
                        set_revealed: false,
                    },

                    gtk::Overlay {
                        #[wrap(Some)]
                        #[name(scroller)]
                        set_child = &gtk::ScrolledWindow {
                            #[watch]
                            set_sensitive: !model.lightbox_visible,

                            gtk::Box {
                                add_css_class: "details-page",
                                set_orientation: gtk::Orientation::Vertical,
                                set_spacing: 18,
                                set_halign: gtk::Align::Fill,
                                set_valign: gtk::Align::Start,
                                set_vexpand: true,

                                // 1. Header
                                adw::Clamp {
                                    set_maximum_size: CLAMP_MAX,
                                    set_tightening_threshold: CLAMP_TIGHTEN,
                                    set_margin_start: 12,
                                    set_margin_end: 12,

                                    #[name(header_box)]
                                    gtk::Box {
                                        set_orientation: gtk::Orientation::Horizontal,
                                        set_spacing: 24,

                                        // Colored fallback when there is no icon.
                                        gtk::Box {
                                            set_width_request: 128,
                                            set_height_request: 128,
                                            set_halign: gtk::Align::Start,
                                            set_valign: gtk::Align::Start,

                                            gtk::Box {
                                                #[watch]
                                                set_visible: model.icon_tex.is_none(),
                                                set_width_request: 128,
                                                set_height_request: 128,
                                                set_hexpand: false,
                                                set_vexpand: false,
                                                add_css_class: "fallback-tile",
                                                add_css_class: fallback_icon(&model.package).1,

                                                gtk::Image {
                                                    set_icon_name: Some(fallback_icon(&model.package).0),
                                                    set_pixel_size: 96,
                                                    // Needed to center the glyph.
                                                    set_hexpand: true,
                                                    set_vexpand: true,
                                                    set_halign: gtk::Align::Center,
                                                    set_valign: gtk::Align::Center,
                                                    add_css_class: "fallback-glyph",
                                                },
                                            },
                                            gtk::Picture {
                                                #[watch]
                                                set_visible: model.icon_tex.is_some(),
                                                #[watch]
                                                set_paintable: model.icon_tex.as_ref(),
                                                set_width_request: 128,
                                                set_height_request: 128,
                                                add_css_class: "icon-dropshadow",
                                            },
                                        },

                                        gtk::Box {
                                            set_orientation: gtk::Orientation::Horizontal,
                                            set_margin_top: 6,
                                            set_spacing: 6,
                                            set_hexpand: true,

                                            gtk::Box {
                                                set_orientation: gtk::Orientation::Vertical,
                                                set_halign: gtk::Align::Fill,
                                                set_valign: gtk::Align::Center,
                                                set_hexpand: true,
                                                set_spacing: 6,

                                                gtk::Box {
                                                    set_spacing: 6,

                                                    gtk::Label {
                                                        #[watch]
                                                        set_label: &meta_name(&model.meta, &model.package.name),
                                                        set_halign: gtk::Align::Fill,
                                                        set_valign: gtk::Align::Start,
                                                        set_hexpand: false,
                                                        set_xalign: 0.0,
                                                        set_selectable: true,
                                                        // Else it takes the initial focus.
                                                        set_focusable: false,
                                                        set_wrap: true,
                                                        set_max_width_chars: 20,
                                                        add_css_class: "app-title",
                                                        add_css_class: "title-1",
                                                    },
                                                    gtk::Button {
                                                        set_icon_name: "edit-copy-symbolic",
                                                        set_valign: gtk::Align::Center,
                                                        #[watch]
                                                        set_tooltip_text: Some(&t("Copy the package name to write in a configuration: pkgs.{}").replace("{}", &model.package.attr)),
                                                        add_css_class: "flat",
                                                        add_css_class: "circular",
                                                        connect_clicked => DetailMsg::CopyName,
                                                    },
                                                },

                                                gtk::Box {
                                                    set_orientation: gtk::Orientation::Horizontal,
                                                    set_spacing: 3,
                                                    set_hexpand: true,
                                                    #[watch]
                                                    set_visible: model.meta.as_ref()
                                                        .and_then(|m| m.developer.as_ref()).is_some(),

                                                    gtk::Label {
                                                        #[watch]
                                                        set_label: model.meta.as_ref()
                                                            .and_then(|m| m.developer.as_deref()).unwrap_or(""),
                                                        set_ellipsize: gtk::pango::EllipsizeMode::End,
                                                        set_selectable: true,
                                                        set_max_width_chars: 100,
                                                        set_xalign: 0.0,
                                                        set_yalign: 0.5,
                                                        set_hexpand: false,
                                                        add_css_class: "app-developer",
                                                        add_css_class: "dim-label",
                                                    },
                                                },

                                                // Verified badge, in the Nix color.
                                                gtk::Box {
                                                    set_orientation: gtk::Orientation::Horizontal,
                                                    set_spacing: 3,
                                                    set_hexpand: true,
                                                    #[watch]
                                                    set_visible: model.meta.as_ref()
                                                        .map(|m| m.verified).unwrap_or(false),

                                                    gtk::Image {
                                                        set_icon_name: Some("app-verified-symbolic"),
                                                        set_pixel_size: 16,
                                                        set_tooltip_text: Some(
                                                            &t("The developer identity is verified")),
                                                        add_css_class: "nix-packaging-color",
                                                    },
                                                    gtk::Label {
                                                        set_label: &t("Verified"),
                                                        set_xalign: 0.0,
                                                        set_yalign: 0.5,
                                                        set_hexpand: false,
                                                        add_css_class: "nix-packaging-color",
                                                    },
                                                },

                                                #[local_ref]
                                                star_box -> gtk::Box {
                                                    set_orientation: gtk::Orientation::Horizontal,
                                                    set_valign: gtk::Align::Start,
                                                    set_visible: false,
                                                },

                                                #[local_ref]
                                                installs_label -> gtk::Label {
                                                    set_xalign: 0.0,
                                                    set_visible: false,
                                                    add_css_class: "dim-label",
                                                    add_css_class: "caption",
                                                },
                                            },

                                            gtk::Box {
                                                set_orientation: gtk::Orientation::Vertical,
                                                set_halign: gtk::Align::End,
                                                set_hexpand: false,
                                                set_valign: gtk::Align::Center,
                                                set_margin_top: 6,
                                                set_spacing: 6,

                                                gtk::Box {
                                                    set_spacing: 8,
                                                    set_halign: gtk::Align::Center,

                                                // Install first, then try; the menu has the rest.
                                                gtk::Button {
                                                    #[watch]
                                                    set_label: &model.keep_label(),
                                                    set_use_underline: true,
                                                    #[watch]
                                                    set_visible: model.install_shown(),
                                                    #[watch]
                                                    set_sensitive: !model.profile_busy,
                                                    #[watch]
                                                    set_tooltip_text: Some(&model.keep_tooltip()),
                                                    set_valign: gtk::Align::Center,
                                                    add_css_class: "suggested-action",
                                                    connect_clicked => DetailMsg::ToggleKeep,
                                                },

                                                #[name(box_install_remove)]
                                                gtk::Box {
                                                    add_css_class: "linked",
                                                    add_css_class: "action-group",
                                                    set_orientation: gtk::Orientation::Horizontal,
                                                    set_halign: gtk::Align::Center,

                                                    gtk::Button {
                                                        #[watch]
                                                        set_label: &if model.installed.is_some() {
                                                            t("_Open")
                                                        } else if model.cli_first() {
                                                            t("Try in a _Shell")
                                                        } else {
                                                            t("_Try")
                                                        },
                                                        set_use_underline: true,
                                                        #[watch]
                                                        set_tooltip_text: Some(&if model.is_self() {
                                                            t("This is the app you are using.")
                                                        } else if model.installed.is_some() {
                                                            t("Open the installed app")
                                                        } else if model.cli_first() {
                                                            t("Open a terminal where this package can be used. Nothing is added to your system.")
                                                        } else {
                                                            t("Start the app without installing it. Nothing is added to your system.")
                                                        }),
                                                        set_valign: gtk::Align::Center,
                                                        #[watch]
                                                        set_class_active: ("suggested-action", !model.install_shown()),
                                                        connect_clicked => DetailMsg::Primary,
                                                    },
                                                    gtk::Button {
                                                        set_icon_name: "user-trash-symbolic",
                                                        #[watch]
                                                        set_visible: model.removable(),
                                                        #[watch]
                                                        set_tooltip_text: Some(&model.remove_tooltip()),
                                                        #[watch]
                                                        set_class_active: ("suggested-action", !model.install_shown()),
                                                        connect_clicked => DetailMsg::Remove,
                                                    },
                                                    gtk::MenuButton {
                                                        set_icon_name: "pan-down-symbolic",
                                                        set_tooltip_text: Some(&t("More Actions")),
                                                        set_valign: gtk::Align::Center,
                                                        #[watch]
                                                        set_class_active: ("suggested-action", !model.install_shown()),

                                                        #[wrap(Some)]
                                                        #[name(actions_popover)]
                                                        set_popover = &gtk::Popover {
                                                            gtk::Box {
                                                                set_orientation: gtk::Orientation::Vertical,
                                                                set_spacing: 4,

                                                                gtk::Button {
                                                                    #[watch]
                                                                    set_label: &model.keep_label(),
                                                                    set_use_underline: true,
                                                                    #[watch]
                                                                    set_sensitive: !model.profile_busy && !model.installed_elsewhere(),
                                                                    set_tooltip_text: Some(&model.keep_tooltip()),
                                                                    #[watch]
                                                                    set_visible: !model.install_shown(),
                                                                    add_css_class: "flat",
                                                                    connect_clicked => DetailMsg::ToggleKeep,
                                                                },
                                                                gtk::Button {
                                                                    #[watch]
                                                                    set_label: &if model.cli_first() { t("_Try the App") } else { t("Try in a _Shell") },
                                                                    set_use_underline: true,
                                                                    #[watch]
                                                                    set_visible: model.installed.is_none() && !model.is_self(),
                                                                    set_tooltip_text: Some(&if model.cli_first() { t("Start the app now, without installing it.") } else { t("Open a terminal where this package can be used, without installing it.") }),
                                                                    add_css_class: "flat",
                                                                    connect_clicked => DetailMsg::AltLaunch,
                                                                },
                                                                gtk::Button {
                                                                    set_label: &t("_Copy Command"),
                                                                    set_use_underline: true,
                                                                    set_tooltip_text: Some(&t("Copy the command that tries this package, to paste in a terminal.")),
                                                                    add_css_class: "flat",
                                                                    connect_clicked => DetailMsg::CopyCommand,
                                                                },
                                                                gtk::Button {
                                                                    set_label: &t("Ad_vanced Options…"),
                                                                    set_use_underline: true,
                                                                    #[watch]
                                                                    set_sensitive: !model.installed_elsewhere(),
                                                                    set_tooltip_text: Some(&t("Write your own Nix for this app: services, options, overrides.")),
                                                                    add_css_class: "flat",
                                                                    connect_clicked => DetailMsg::AdvancedEdit,
                                                                },
                                                                gtk::Button {
                                                                    set_label: &t("I_nstallation Options…"),
                                                                    set_use_underline: true,
                                                                    #[watch]
                                                                    set_visible: model.kept && model.mode().is_some(),
                                                                    set_tooltip_text: Some(&t("Install this app another way: in your home, for every user, or through its module.")),
                                                                    add_css_class: "flat",
                                                                    connect_clicked => DetailMsg::ChooseMode,
                                                                },
                                                                gtk::Separator {
                                                                    set_orientation: gtk::Orientation::Horizontal,
                                                                },
                                                                gtk::Button {
                                                                    set_label: &t("A_pply Configuration"),
                                                                    set_use_underline: true,
                                                                    set_tooltip_text: Some(&t("Rebuild your system now with the apps you added or removed.")),
                                                                    add_css_class: "flat",
                                                                    connect_clicked => DetailMsg::ApplyConfig,
                                                                },
                                                            },
                                                        },
                                                    },
                                                },
                                                },

                                                gtk::Box {
                                                    set_orientation: gtk::Orientation::Horizontal,
                                                    set_spacing: 4,
                                                    set_halign: gtk::Align::Center,
                                                    set_valign: gtk::Align::Center,
                                                    add_css_class: "origin-button",

                                                    #[name(origin_btn)]
                                                    gtk::MenuButton {
                                                        set_always_show_arrow: true,
                                                        add_css_class: "flat",

                                                        #[wrap(Some)]
                                                        set_child = &gtk::Box {
                                                            set_orientation: gtk::Orientation::Horizontal,
                                                            set_spacing: 4,
                                                            set_halign: gtk::Align::Center,
                                                            set_valign: gtk::Align::Center,

                                                            gtk::Image {
                                                                set_icon_name: Some(ORIGIN_ICON),
                                                                set_pixel_size: 16,
                                                                set_valign: gtk::Align::Center,
                                                                add_css_class: "nix-packaging-color",
                                                            },
                                                            #[name(origin_label)]
                                                            gtk::Label {
                                                                set_label: &origin_name(model.package.source.as_deref()),
                                                                set_valign: gtk::Align::Center,
                                                                set_max_width_chars: 12,
                                                                set_ellipsize: gtk::pango::EllipsizeMode::End,
                                                            },
                                                        },

                                                        #[wrap(Some)]
                                                        set_popover = &gtk::Popover {
                                                            add_css_class: "menu",
                                                            gtk::ListBox {
                                                                set_selection_mode: gtk::SelectionMode::None,
                                                                adw::ActionRow {
                                                                    set_title: "nixpkgs",
                                                                    set_subtitle: &t("Nix package collection"),
                                                                },
                                                            },
                                                        },
                                                    },
                                                },
                                            },
                                        },
                                    },
                                },

                                // 2. Screenshots, full width
                                #[local_ref]
                                carousel_widget -> gtk::Stack {},

                                // 3. Summary and description
                                adw::Clamp {
                                    set_maximum_size: CLAMP_MAX,
                                    set_tightening_threshold: CLAMP_TIGHTEN,
                                    set_margin_start: 12,
                                    set_margin_end: 12,

                                    #[name(application_details)]
                                    gtk::Box {
                                        set_orientation: gtk::Orientation::Vertical,
                                        set_spacing: 12,

                                        gtk::Label {
                                            #[watch]
                                            set_visible: model.meta.as_ref()
                                                .and_then(|m| m.summary.as_ref()).is_some(),
                                            #[watch]
                                            set_label: model.meta.as_ref()
                                                .and_then(|m| m.summary.as_deref()).unwrap_or(""),
                                            set_halign: gtk::Align::Fill,
                                            set_valign: gtk::Align::Start,
                                            set_hexpand: true,
                                            set_xalign: 0.0,
                                            set_selectable: true,
                                            set_wrap: true,
                                            set_max_width_chars: 60,
                                            add_css_class: "title-2",
                                        },

                                        gtk::Box {
                                            #[watch]
                                            set_visible: model.loading,
                                            set_orientation: gtk::Orientation::Vertical,
                                            set_spacing: 8,

                                            gtk::Box { add_css_class: "skeleton", set_height_request: 13, set_hexpand: true },
                                            gtk::Box { add_css_class: "skeleton", set_height_request: 13, set_hexpand: true },
                                            gtk::Box { add_css_class: "skeleton", set_height_request: 13, set_width_request: 320, set_halign: gtk::Align::Start },
                                        },
                                        gtk::Stack {
                                            #[watch]
                                            set_visible: !model.loading,
                                            set_transition_type: gtk::StackTransitionType::Crossfade,
                                            set_transition_duration: 280,
                                            set_interpolate_size: true,
                                            set_vhomogeneous: false,
                                            set_hexpand: true,

                                            add_named[Some("short")] = &gtk::Label {
                                                #[watch]
                                                set_label: &desc_display(&model.meta, &model.package.description, false),
                                                set_halign: gtk::Align::Fill,
                                                set_valign: gtk::Align::Start,
                                                set_wrap: true,
                                                set_xalign: 0.0,
                                            },
                                            add_named[Some("full")] = &gtk::Label {
                                                #[watch]
                                                set_label: &desc_display(&model.meta, &model.package.description, true),
                                                set_halign: gtk::Align::Fill,
                                                set_valign: gtk::Align::Start,
                                                set_wrap: true,
                                                set_xalign: 0.0,
                                            },
                                            #[watch]
                                            set_visible_child_name: if model.desc_expanded { "full" } else { "short" },
                                        },
                                        gtk::Button {
                                            #[watch]
                                            set_visible: !model.loading && model.desc_needs_toggle,
                                            #[watch]
                                            set_label: &if model.desc_expanded { t("Show _Less") } else { t("Show _More") },
                                            set_use_underline: true,
                                            add_css_class: "pill",
                                            set_halign: gtk::Align::Center,
                                            set_margin_bottom: 14,
                                            connect_clicked => DetailMsg::ToggleDescription,
                                        },
                                    },
                                },

                                // 4. Add-ons
                                adw::Clamp {
                                    set_maximum_size: CLAMP_MAX,
                                    set_tightening_threshold: CLAMP_TIGHTEN,
                                    set_margin_start: 12,
                                    set_margin_end: 12,

                                    #[local_ref]
                                    addons_box -> gtk::Box {
                                        set_orientation: gtk::Orientation::Vertical,
                                        set_visible: false,
                                    },
                                },

                                // 5. Context tiles
                                adw::Clamp {
                                    set_maximum_size: CLAMP_MAX,
                                    set_tightening_threshold: CLAMP_TIGHTEN,
                                    set_margin_start: 12,
                                    set_margin_end: 12,

                                    #[local_ref]
                                    ctx_bar -> gtk::Box {},
                                },

                                // 6. Version history
                                adw::Clamp {
                                    set_maximum_size: CLAMP_MAX,
                                    set_tightening_threshold: CLAMP_TIGHTEN,
                                    set_margin_start: 12,
                                    set_margin_end: 12,

                                    #[local_ref]
                                    version_box -> gtk::Box {
                                        set_orientation: gtk::Orientation::Vertical,
                                        set_visible: false,
                                    },
                                },

                                // 7. Infobars
                                adw::Clamp {
                                    set_maximum_size: CLAMP_MAX,
                                    set_tightening_threshold: CLAMP_TIGHTEN,
                                    set_margin_start: 12,
                                    set_margin_end: 12,

                                    #[local_ref]
                                    problems_box -> gtk::Box {
                                        set_orientation: gtk::Orientation::Vertical,
                                        set_visible: false,
                                    },
                                },

                                // 8. Build options
                                adw::Clamp {
                                    set_maximum_size: CLAMP_MAX,
                                    set_tightening_threshold: CLAMP_TIGHTEN,
                                    set_margin_start: 12,
                                    set_margin_end: 12,

                                    #[local_ref]
                                    build_box -> gtk::Box {
                                        set_orientation: gtk::Orientation::Vertical,
                                        set_visible: false,
                                    },
                                },

                                // 9. License and links
                                adw::Clamp {
                                    set_maximum_size: CLAMP_MAX,
                                    set_tightening_threshold: CLAMP_TIGHTEN,
                                    set_margin_start: 12,
                                    set_margin_end: 12,

                                    #[local_ref]
                                    license_box -> gtk::Box {},
                                },

                                // 10. Ratings and reviews
                                adw::Clamp {
                                    set_maximum_size: CLAMP_MAX,
                                    set_tightening_threshold: CLAMP_TIGHTEN,
                                    set_margin_start: 12,
                                    set_margin_end: 12,

                                    #[local_ref]
                                    reviews_box -> gtk::Box {
                                        set_orientation: gtk::Orientation::Vertical,
                                        set_spacing: 18,
                                        set_visible: false,
                                    },
                                },

                                // 11. Other apps by the developer
                                adw::Clamp {
                                    set_maximum_size: CLAMP_MAX,
                                    set_tightening_threshold: CLAMP_TIGHTEN,
                                    set_margin_start: 12,
                                    set_margin_end: 12,

                                    #[local_ref]
                                    dev_apps_box -> gtk::Box {
                                        set_orientation: gtk::Orientation::Vertical,
                                        set_spacing: 6,
                                        set_visible: false,
                                    },
                                },

                                // 12. Similar apps
                                adw::Clamp {
                                    set_maximum_size: CLAMP_MAX,
                                    set_tightening_threshold: CLAMP_TIGHTEN,
                                    set_margin_start: 12,
                                    set_margin_end: 12,

                                    #[local_ref]
                                    similar_box -> gtk::Box {
                                        set_orientation: gtk::Orientation::Vertical,
                                        set_spacing: 6,
                                        set_visible: false,
                                    },
                                },
                            }
                        },

                        // Screenshot lightbox
                        add_overlay = &gtk::Revealer {
                            #[watch]
                            set_reveal_child: model.lightbox_visible,
                            #[watch]
                            set_can_target: model.lightbox_visible,
                            set_transition_type: gtk::RevealerTransitionType::Crossfade,
                            set_transition_duration: 200,
                            set_halign: gtk::Align::Fill,
                            set_valign: gtk::Align::Fill,

                            gtk::Button {
                                add_css_class: "lightbox",
                                set_hexpand: true,
                                set_vexpand: true,
                                connect_clicked => DetailMsg::DismissShot,

                                add_controller = gtk::EventControllerKey {
                                    connect_key_pressed[sender] => move |_, key, _, _| {
                                        if key == gtk::gdk::Key::Escape {
                                            sender.input(DetailMsg::DismissShot);
                                            gtk::glib::Propagation::Stop
                                        } else {
                                            gtk::glib::Propagation::Proceed
                                        }
                                    },
                                },

                                // Caps the image at its native width.
                                #[local_ref]
                                lightbox_clamp -> adw::Clamp {
                                    set_margin_top: 48,
                                    set_margin_bottom: 48,
                                    set_margin_start: 48,
                                    set_margin_end: 48,

                                    gtk::Picture {
                                        #[watch]
                                        set_paintable: model.lightbox_tex.as_ref(),
                                    },
                                },
                            },
                        },
                    },
                }
            }
        }
    }

    fn init(
        pkg: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let entry = nix_app_center_core::load_manifest()
            .entry(&pkg.attr)
            .cloned();
        let kept = entry.is_some();
        let pin = entry.as_ref().and_then(|e| e.pin.clone());
        let custom_blocks = entry.as_ref().is_some_and(|e| e.home_nix.is_some());

        let toast_overlay = adw::ToastOverlay::new();
        let stack = gtk::Stack::new();
        let carousel = ScreenshotCarousel::new();
        let carousel_widget = carousel.widget().clone();
        let star_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        let installs_label = gtk::Label::new(None);
        let ctx_bar = context_bar::container();
        let addons_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let version_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let problems_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let license_box = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let build_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let reviews_box = gtk::Box::new(gtk::Orientation::Vertical, 18);
        let dev_apps_box = gtk::Box::new(gtk::Orientation::Vertical, 6);

        // Shown once a developer app is found.
        let dev_apps_heading = gtk::Label::new(None);
        dev_apps_heading.set_xalign(0.0);
        dev_apps_heading.set_margin_top(21);
        dev_apps_heading.set_margin_bottom(6);
        dev_apps_heading.add_css_class("heading");
        let addon_tiles: FactoryVecDeque<AppTile> = FactoryVecDeque::builder()
            .launch(tile_grid())
            .forward(sender.input_sender(), |p: Package| {
                DetailMsg::OpenAddon(p.name)
            });
        let addons_heading = gtk::Label::new(Some(&t("Add-ons")));
        addons_heading.set_xalign(0.0);
        addons_heading.set_margin_bottom(6);
        addons_heading.add_css_class("heading");
        addons_box.append(&addons_heading);
        addons_box.append(addon_tiles.widget());
        let dev_tiles: FactoryVecDeque<AppTile> = FactoryVecDeque::builder()
            .launch(tile_grid())
            .forward(sender.input_sender(), DetailMsg::OpenApp);
        dev_apps_box.append(&dev_apps_heading);
        dev_apps_box.append(dev_tiles.widget());
        let similar_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let similar_heading = gtk::Label::new(Some(&t("Similar Apps")));
        similar_heading.set_xalign(0.0);
        similar_heading.set_margin_top(21);
        similar_heading.set_margin_bottom(6);
        similar_heading.add_css_class("heading");
        let similar_tiles: FactoryVecDeque<AppTile> = FactoryVecDeque::builder()
            .launch(tile_grid())
            .forward(sender.input_sender(), DetailMsg::OpenApp);
        similar_box.append(&similar_heading);
        similar_box.append(similar_tiles.widget());

        let lightbox_clamp = adw::Clamp::new();
        lightbox_clamp.set_maximum_size(i32::MAX);

        // Screenshot width: physical screen width, bounded.
        let (target_dev_w, scale) = crate::util::screen_metrics();
        let target_w = target_dev_w.clamp(1280, 3840) as u32;

        // Reuse the icon the list already loaded.
        let icon_tex = nix_app_center_core::known_icon_url(&pkg.attr)
            .and_then(|url| nix_app_center_core::cached_bytes_if_present(&url))
            .and_then(|bytes| texture_from_bytes_sized(&bytes, 128));

        let managed = nix_app_center_core::detect_layout().is_usable();
        let model = DetailModel {
            package: pkg.clone(),
            meta: None,
            loading: true,
            installed: nix_app_center_core::installed_app(&pkg.attr, None),
            managed,
            profile_name: if managed {
                None
            } else {
                nix_app_center_core::profile_elements()
                    .into_iter()
                    .find(|e| e.is_attr(&pkg.attr))
                    .map(|e| e.name)
            },
            profile_busy: false,
            kept,
            pin,
            holding: false,
            custom_blocks,
            module: None,
            declared: None,
            other: None,
            home_module: None,
            nix_versions: None,
            choose_pending: false,
            unstable: None,
            lookups: 0,
            keep_pending: false,
            consent: Default::default(),
            config_allows: false,
            icon_tex,
            size_loaded: false,
            closure_size: None,
            offered_cache: None,
            desc_expanded: false,
            desc_needs_toggle: false,
            scale,
            rating: None,
            shots: Vec::new(),
            shot_widths: Vec::new(),
            lightbox_tex: None,
            lightbox_clamp: lightbox_clamp.clone(),
            lightbox_visible: false,
            stack: stack.clone(),
            carousel,
            star_box: star_box.clone(),
            installs_label: installs_label.clone(),
            ctx_bar: ctx_bar.clone(),
            addons_box: addons_box.clone(),
            version_box: version_box.clone(),
            problems_box: problems_box.clone(),
            license_box: license_box.clone(),
            build_box: build_box.clone(),
            flag_rows: Vec::new(),
            reviews_box: reviews_box.clone(),
            dev_apps_box: dev_apps_box.clone(),
            dev_apps_heading: dev_apps_heading.clone(),
            dev_tiles,
            similar_box: similar_box.clone(),
            similar_tiles,
            addon_tiles,
            toast_overlay: toast_overlay.clone(),
        };
        let widgets = view_output!();

        let mut entry = widgets
            .actions_popover
            .child()
            .and_then(|b| b.first_child());
        while let Some(w) = entry {
            if let Some(btn) = w.downcast_ref::<gtk::Button>() {
                if let Some(label) = btn.child().and_downcast::<gtk::Label>() {
                    label.set_xalign(0.0);
                }
                let popover = widgets.actions_popover.clone();
                btn.connect_clicked(move |_| popover.popdown());
            }
            entry = w.next_sibling();
        }

        crate::util::smooth_scroll(&widgets.scroller);

        // One width for every section.
        let sg = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
        for w in [
            widgets.header_box.clone().upcast::<gtk::Widget>(),
            widgets.application_details.clone().upcast(),
            addons_box.clone().upcast(),
            ctx_bar.clone().upcast(),
            version_box.clone().upcast(),
            problems_box.clone().upcast(),
            license_box.clone().upcast(),
            reviews_box.clone().upcast(),
            dev_apps_box.clone().upcast(),
            similar_box.clone().upcast(),
        ] {
            sg.add_widget(&w);
        }
        // A hidden section hides its clamp, so no spacing is left behind.
        for section in [
            &addons_box,
            &version_box,
            &problems_box,
            &build_box,
            &dev_apps_box,
            &similar_box,
        ] {
            if let Some(clamp) = section.parent() {
                section
                    .bind_property("visible", &clamp, "visible")
                    .sync_create()
                    .build();
            }
        }
        let sg_origin = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
        sg_origin.add_widget(&widgets.box_install_remove);
        sg_origin.add_widget(&widgets.origin_btn);

        let attrs = gtk::pango::AttrList::new();
        attrs.insert(gtk::pango::AttrFloat::new_scale(0.85));
        attrs.insert(gtk::pango::AttrInt::new_weight(gtk::pango::Weight::Normal));
        widgets.origin_label.set_attributes(Some(&attrs));

        // The ready box becomes a stack page.
        let toolbar = root.child().and_downcast::<adw::ToolbarView>();
        if let Some(toolbar) = &toolbar {
            toolbar.set_content(None::<&gtk::Widget>);
            model.build_stack(&widgets.ready_page);
            toolbar.set_content(Some(&stack));
        }

        // Toast overlay between the page and its content.
        if let Some(toolbar) = root.child() {
            root.set_child(None::<&gtk::Widget>);
            model.toast_overlay.set_child(Some(&toolbar));
            root.set_child(Some(&model.toast_overlay));
        }

        let s = sender.input_sender().clone();
        let pkg_meta = pkg.clone();
        std::thread::spawn(move || {
            let meta = nix_app_center_core::cached_app_meta(&pkg_meta, target_w);
            let _ = s.send(if is_empty_meta(&meta) {
                DetailMsg::LoadFailed
            } else {
                DetailMsg::Loaded(Box::new(meta))
            });
        });

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            DetailMsg::Loaded(meta) => {
                let meta = *meta;
                self.loading = false;
                self.stack.set_visible_child_name("ready");
                let refused = meta.insecure || meta.is_free_license == Some(false);
                if refused && self.package.source.is_none() {
                    let attr = self.package.attr.clone();
                    let insecure = meta.insecure;
                    let s = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        let home = nix_app_center_core::detect_layout().home.is_some()
                            && !nix_app_center_core::load_settings().install_for_everyone;
                        let _ = s.send(DetailMsg::ConfigAllows(
                            nix_app_center_core::config_allows(&attr, home, insecure),
                        ));
                    });
                }
                if self.installed.is_none() {
                    let desktop_id = meta
                        .launchable
                        .as_deref()
                        .map(|l| l.trim_end_matches(".desktop"))
                        .or(meta.app_id.as_deref());
                    self.installed =
                        nix_app_center_core::installed_app(&self.package.attr, desktop_id);
                }

                self.rebuild_context_bar(&meta, &sender);
                self.rebuild_problems(&meta, &sender);
                if std::path::Path::new("/etc/NIXOS").exists() {
                    self.lookups += 1;
                    let attr = self.package.attr.clone();
                    let s = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        let _ = s.send(DetailMsg::ModuleLoaded(nix_app_center_core::module_for(
                            &attr,
                        )));
                    });
                }
                if nix_app_center_core::detect_layout().home.is_some() {
                    self.lookups += 1;
                    let attr = self.package.attr.clone();
                    let s = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        let _ = s.send(DetailMsg::HomeModuleLoaded(
                            nix_app_center_core::hm_module_for(&attr),
                        ));
                    });
                }
                {
                    let (attr, version) = (self.package.attr.clone(), self.package.version.clone());
                    let app_id = meta.app_id.clone();
                    let s = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        let _ = s.send(DetailMsg::OtherLoaded(other_install(
                            &attr,
                            &version,
                            app_id.as_deref(),
                        )));
                    });
                }
                if self.installed_elsewhere() {
                    let attr = self.package.attr.clone();
                    let s = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        let _ = s.send(DetailMsg::DeclaredLoaded(
                            nix_app_center_core::declared_in(&attr),
                        ));
                    });
                }
                let mut g = self.addon_tiles.guard();
                g.clear();
                for a in meta.addons.iter().take(12) {
                    // No attribute: an add-on is no package until opened.
                    let pkg = Package {
                        name: a.name.clone(),
                        description: a.summary.clone().unwrap_or_default(),
                        ..Package::default()
                    };
                    g.push_back(AppItem::new(pkg, a.icon_url.clone()));
                }
                drop(g);
                self.addons_box.set_visible(!meta.addons.is_empty());
                self.rebuild_versions(&meta, &sender);
                if let Some(current) = meta.version.clone() {
                    let attr = self.package.attr.clone();
                    let s = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        let _ = s.send(DetailMsg::UnstableLoaded(
                            nix_app_center_core::newer_in_unstable(&attr, &current),
                        ));
                    });
                }
                if self.nix_versions.is_none() {
                    let attr = self.package.attr.clone();
                    let s = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        let _ = s.send(DetailMsg::HistoryLoaded(nix_app_center_core::versions(
                            &attr,
                        )));
                    });
                }
                let s = sender.input_sender().clone();
                build_license_box(&self.license_box, &meta, &self.package, move || {
                    let _ = s.send(DetailMsg::ReportMatch);
                });
                self.rebuild_build_options(&meta, &sender);

                // Shown only when nixpkgs has one of them.
                if !meta.developer_apps.is_empty() {
                    let apps = meta.developer_apps.clone();
                    let attr = self.package.attr.clone();
                    let s = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        // Fuzzy matches may land on this attr.
                        let resolved = nix_app_center_core::resolve_dev_apps(&apps, &attr);
                        if !resolved.is_empty() {
                            let _ = s.send(DetailMsg::DevAppsResolved(resolved));
                        }
                    });
                }

                let attr = self.package.attr.clone();
                let s = sender.input_sender().clone();
                std::thread::spawn(move || {
                    let similar = nix_app_center_core::similar_apps(&attr);
                    if !similar.is_empty() {
                        let _ = s.send(DetailMsg::SimilarResolved(similar));
                    }
                });

                if meta.screenshot_urls.is_empty() {
                    self.carousel.show_fallback();
                }
                self.carousel.widget().set_visible(meta.app_id.is_some());

                let pkg = self.package.clone();
                let s = sender.input_sender().clone();
                std::thread::spawn(move || {
                    let _ = s.send(DetailMsg::SizeLoaded(nix_app_center_core::closure_size(
                        &pkg,
                    )));
                });
                if let Some(source) = self.package.source.clone() {
                    let s = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        let cache = nix_app_center_core::flake_cache(&source)
                            .filter(|c| !nix_app_center_core::cache_trusted(&c.url));
                        let _ = s.send(DetailMsg::CacheOffered(cache));
                    });
                }

                if let Some(app_id) = meta.app_id.clone() {
                    let s = sender.input_sender().clone();
                    let id = app_id.clone();
                    std::thread::spawn(move || {
                        if let Some(r) = nix_app_center_core::rating_for(&id) {
                            let _ = s.send(DetailMsg::RatingLoaded(r));
                        }
                    });
                    let s = sender.input_sender().clone();
                    let id = app_id.clone();
                    std::thread::spawn(move || {
                        if let Some(n) =
                            nix_app_center_core::flathub_installs(&id).filter(|n| *n > 0)
                        {
                            let _ = s.send(DetailMsg::InstallsLoaded(n));
                        }
                    });
                    let s = sender.input_sender().clone();
                    let version = meta.version.clone().unwrap_or_default();
                    std::thread::spawn(move || {
                        let reviews = nix_app_center_core::reviews_for(&app_id, &version);
                        if !reviews.is_empty() {
                            let _ = s.send(DetailMsg::ReviewsLoaded(reviews));
                        }
                    });
                }

                if let Some(url) = meta.icon_url.clone() {
                    let s = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        if let Some(b) = nix_app_center_core::cached_fetch_bytes(&url) {
                            let _ = s.send(DetailMsg::IconLoaded(b));
                        }
                    });
                }
                for (i, url) in meta.screenshot_urls.iter().take(4).cloned().enumerate() {
                    let caption = meta.screenshot_captions.get(i).cloned().flatten();
                    let s = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        if let Some(b) = nix_app_center_core::cached_fetch_bytes(&url) {
                            let _ = s.send(DetailMsg::ScreenshotLoaded(b, caption));
                        }
                    });
                }

                self.meta = Some(meta);
                self.desc_needs_toggle = desc_needs_toggle(&self.meta, &self.package.description);
                self.desc_expanded = false;
            }
            DetailMsg::LoadFailed => {
                self.loading = false;
                self.stack.set_visible_child_name("failed");
            }
            DetailMsg::DevAppsResolved(list) => {
                let dev = self
                    .meta
                    .as_ref()
                    .and_then(|m| m.developer.as_deref())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                self.dev_apps_heading.set_label(&if dev.is_empty() {
                    t("Other Apps")
                } else {
                    t("Other Apps by {}").replace("{}", &dev)
                });
                let mut g = self.dev_tiles.guard();
                g.clear();
                for (p, icon) in list.into_iter().take(6) {
                    g.push_back(AppItem::new(p, icon));
                }
                drop(g);
                self.dev_apps_box.set_visible(true);
            }
            DetailMsg::SimilarResolved(list) => {
                let mut g = self.similar_tiles.guard();
                g.clear();
                for (p, icon) in list.into_iter().take(6) {
                    g.push_back(AppItem::new(p, icon));
                }
                drop(g);
                self.similar_box.set_visible(true);
            }
            DetailMsg::OpenApp(pkg) => {
                let _ = sender.output(pkg);
            }
            DetailMsg::OpenAddon(name) => {
                let parent = self.package.attr.to_lowercase();
                let s = sender.input_sender().clone();
                std::thread::spawn(move || {
                    let found = addon_package(&name, &parent);
                    let _ = s.send(match found {
                        Some(pkg) => DetailMsg::OpenApp(pkg),
                        None => DetailMsg::AddonMissing(name),
                    });
                });
            }
            DetailMsg::ConfigAllows(allows) => self.config_allows = allows,
            DetailMsg::AddonMissing(name) => crate::util::toast(
                &self.toast_overlay,
                &t("{} is not in nixpkgs.").replace("{}", &name),
            ),
            DetailMsg::CacheOffered(cache) => {
                self.offered_cache = cache;
                if let Some(meta) = self.meta.clone() {
                    self.rebuild_context_bar(&meta, &sender);
                }
            }
            DetailMsg::UseCache => {
                let (Some(cache), Some(source)) =
                    (self.offered_cache.clone(), self.package.source.as_deref())
                else {
                    return;
                };
                // "github:owner/repo/rev" reads as "owner/repo".
                let flake = source.trim_start_matches("github:");
                let flake: String = flake.split('/').take(2).collect::<Vec<_>>().join("/");
                let s = sender.input_sender().clone();
                let overlay = self.toast_overlay.clone();
                crate::components::cache_dialog::present(
                    &self.toast_overlay,
                    &flake,
                    cache,
                    move |saved| match saved {
                        Ok(()) => {
                            crate::util::toast(
                                &overlay,
                                &t("Saved. Apply your configuration to use it."),
                            );
                            let _ = s.send(DetailMsg::CacheOffered(None));
                        }
                        Err(e) => crate::util::toast(&overlay, &crate::util::failed(&e)),
                    },
                );
            }
            DetailMsg::SizeLoaded(size) => {
                self.size_loaded = true;
                self.closure_size = size;
                if let Some(meta) = self.meta.clone() {
                    self.rebuild_context_bar(&meta, &sender);
                }
            }
            DetailMsg::DeclaredLoaded(declared) => {
                self.declared = declared;
                if let Some(meta) = self.meta.clone() {
                    self.rebuild_problems(&meta, &sender);
                }
            }
            DetailMsg::Consent(allow, next) => {
                self.consent.unfree |= allow.unfree;
                self.consent.insecure |= allow.insecure;
                sender.input(*next);
            }
            DetailMsg::TakeOver if !self.consented(DetailMsg::TakeOver, &sender) => {}
            DetailMsg::TakeOver => {
                let Some((file, line)) = self.declared.take() else {
                    return;
                };
                match nix_app_center_core::keep(&self.package) {
                    Ok(()) => {
                        self.kept = true;
                        self.record_consent();
                        crate::util::toast(
                            &self.toast_overlay,
                            &t("Taken over. Delete line {line} of {file}, then apply.")
                                .replace("{line}", &line.to_string())
                                .replace("{file}", &file.display().to_string()),
                        );
                    }
                    Err(e) => crate::util::toast(&self.toast_overlay, &crate::util::failed(&e)),
                }
                if let Some(meta) = self.meta.clone() {
                    self.rebuild_problems(&meta, &sender);
                }
            }
            DetailMsg::ModuleLoaded(module) => {
                self.module = module;
                self.lookup_done(&sender);
                if let Some(meta) = self.meta.clone() {
                    self.rebuild_problems(&meta, &sender);
                }
            }
            DetailMsg::SaveBuildOptions
                if !self.consented(DetailMsg::SaveBuildOptions, &sender) => {}
            DetailMsg::SaveBuildOptions => {
                let changes: Vec<(String, bool)> = self
                    .flag_rows
                    .iter()
                    .filter(|(_, default, row)| row.is_active() != *default)
                    .map(|(name, _, row)| (name.clone(), row.is_active()))
                    .collect();
                let res = nix_app_center_core::set_flags(&self.package, changes)
                    .map_err(|e| e.to_string());
                sender.input(DetailMsg::BlocksSaved(res));
            }
            DetailMsg::ToggleHold
                if self.pin.is_none() && !self.consented(DetailMsg::ToggleHold, &sender) => {}
            DetailMsg::ToggleHold => {
                if self.pin.is_some() {
                    let res = nix_app_center_core::set_pin(&self.package, None)
                        .map(|()| None)
                        .map_err(|e| e.to_string());
                    sender.input(DetailMsg::Held(res));
                    return;
                }
                self.start_hold(None, &sender);
            }
            DetailMsg::HoldAt(choice) => {
                if self.consented(DetailMsg::HoldAt(choice.clone()), &sender) {
                    self.start_hold(Some(choice), &sender);
                }
            }
            DetailMsg::OtherLoaded(other) => self.other = other,
            DetailMsg::HomeModuleLoaded(module) => {
                self.home_module = module;
                self.lookup_done(&sender);
            }
            DetailMsg::RemoveOther => {
                let Some(item) = self.other.clone() else {
                    return;
                };
                let s = sender.input_sender().clone();
                std::thread::spawn(move || {
                    let res = match item.handle.strip_prefix("nix-env:") {
                        Some(pname) => nix_app_center_core::nix_env_remove(pname),
                        None => nix_app_center_core::remove_foreign(&item),
                    };
                    let _ = s.send(DetailMsg::TriedRemoved(
                        res.map(|_| 0).map_err(|e| e.to_string()),
                    ));
                });
                self.other = None;
            }
            DetailMsg::Remove => {
                if self.kept || self.profile_name.is_some() {
                    sender.input(DetailMsg::ToggleKeep);
                    return;
                }
                if let Some(item) = &self.other {
                    if item.origin == nix_app_center_core::Origin::AppImage {
                        let files: Vec<String> =
                            nix_app_center_core::appimage_files(std::path::Path::new(&item.handle))
                                .iter()
                                .map(|f| f.display().to_string())
                                .collect();
                        let dialog = adw::AlertDialog::new(
                            Some(&t("Delete the AppImage?")),
                            Some(
                                &t("These files are deleted:\n{}").replace("{}", &files.join("\n")),
                            ),
                        );
                        dialog.add_response("cancel", &t("_Cancel"));
                        dialog.add_response("delete", &t("_Delete"));
                        dialog.set_response_appearance(
                            "delete",
                            adw::ResponseAppearance::Destructive,
                        );
                        let s = sender.input_sender().clone();
                        dialog.connect_response(Some("delete"), move |_, _| {
                            let _ = s.send(DetailMsg::RemoveOther);
                        });
                        dialog.present(Some(&self.toast_overlay));
                    } else {
                        sender.input(DetailMsg::RemoveOther);
                    }
                    return;
                }
                let attr = self.package.attr.clone();
                let s = sender.input_sender().clone();
                std::thread::spawn(move || {
                    let res = nix_app_center_core::remove_tried(&attr).map_err(|e| e.to_string());
                    let _ = s.send(DetailMsg::TriedRemoved(res));
                });
            }
            DetailMsg::TriedRemoved(res) => {
                let text = match res {
                    Ok(_) => t("{} removed.").replace("{}", &self.package.name),
                    Err(e) => crate::util::failed(&e),
                };
                crate::util::toast(&self.toast_overlay, &text);
            }
            DetailMsg::ChooseMode => {
                let offer = self.mode_offer();
                let s = sender.input_sender().clone();
                crate::components::install_options::present(
                    &self.toast_overlay,
                    offer,
                    self.mode(),
                    move |mode| {
                        let _ = s.send(DetailMsg::SetMode(mode));
                    },
                );
            }
            DetailMsg::SetMode(mode) => {
                let res =
                    nix_app_center_core::set_mode(&self.package, &mode).map_err(|e| e.to_string());
                sender.input(DetailMsg::BlocksSaved(res));
            }
            DetailMsg::UnstableLoaded(unstable) => {
                self.unstable = unstable;
                if let Some(meta) = self.meta.clone() {
                    self.rebuild_versions(&meta, &sender);
                }
            }
            DetailMsg::HistoryLoaded(choices) => {
                if std::mem::take(&mut self.choose_pending) {
                    sender.input(DetailMsg::VersionsLoaded(choices.clone()));
                }
                self.nix_versions = Some(choices);
                if let Some(meta) = self.meta.clone() {
                    self.rebuild_versions(&meta, &sender);
                }
            }
            DetailMsg::ChooseVersion => match self.nix_versions.clone() {
                Some(choices) => sender.input(DetailMsg::VersionsLoaded(choices)),
                None => {
                    self.choose_pending = true;
                    crate::util::toast(&self.toast_overlay, &t("Looking for versions…"));
                }
            },
            DetailMsg::VersionsLoaded(choices) => {
                let s = sender.input_sender().clone();
                crate::components::version_dialog::present(
                    &self.toast_overlay,
                    choices,
                    self.pin.as_ref().map(|p| p.rev.clone()),
                    self.installed.as_ref().map(|a| a.version.clone()),
                    move |pick| {
                        let _ = s.send(match pick {
                            crate::components::version_dialog::Pick::Version(c) => {
                                DetailMsg::HoldAt(c)
                            }
                            crate::components::version_dialog::Pick::Follow
                            | crate::components::version_dialog::Pick::Installed => {
                                DetailMsg::ToggleHold
                            }
                        });
                    },
                );
            }
            DetailMsg::Held(res) => {
                self.holding = false;
                match res {
                    Ok(pin) => {
                        self.record_consent();
                        self.pin = pin;
                        sender.input(DetailMsg::BlocksSaved(Ok(())));
                    }
                    Err(e) => crate::util::toast(&self.toast_overlay, &crate::util::failed(&e)),
                }
            }
            DetailMsg::ToggleDescription => {
                self.desc_expanded = !self.desc_expanded;
            }
            DetailMsg::InstallsLoaded(n) => {
                self.installs_label.set_label(
                    &gettextrs::ngettext(
                        "{} install on Flathub last month",
                        "{} installs on Flathub last month",
                        n.min(u64::from(u32::MAX)) as u32,
                    )
                    .replace("{}", &compact(n)),
                );
                self.installs_label.set_visible(true);
            }
            DetailMsg::RatingLoaded(rating) => {
                build_stars(&self.star_box, &rating);
                self.rating = Some(rating);
                self.rebuild_reviews(None);
            }
            DetailMsg::ReviewsLoaded(reviews) => {
                self.rebuild_reviews(Some(&reviews));
            }
            DetailMsg::IconLoaded(bytes) => {
                self.icon_tex = texture_from_bytes_sized(&bytes, 128);
            }
            DetailMsg::ScreenshotLoaded(bytes, caption) => {
                if let Some(tex) = texture_from_bytes(&bytes) {
                    let idx = self.shots.len();
                    let max_logical = (tex.width() / self.scale).max(1);
                    self.shots.push(tex.clone());
                    self.shot_widths.push(max_logical);

                    // Margins keep a gap; the clamp caps width.
                    let pic = gtk::Picture::for_paintable(&tex);
                    let clamp = adw::Clamp::new();
                    clamp.set_maximum_size(max_logical);
                    clamp.set_child(Some(&pic));
                    let btn = gtk::Button::builder().child(&clamp).build();
                    btn.add_css_class("flat");
                    btn.add_css_class("screenshot-button");
                    btn.set_margin_start(18);
                    btn.set_margin_end(18);
                    btn.set_margin_top(18);
                    btn.set_tooltip_text(Some(&caption.unwrap_or_else(|| t("Enlarge"))));
                    let s = sender.clone();
                    btn.connect_clicked(move |_| s.input(DetailMsg::ShowShot(idx)));
                    self.carousel.append(&btn);
                }
            }
            DetailMsg::ShowShot(idx) => {
                self.lightbox_tex = self.shots.get(idx).cloned();
                // Zoom to twice the native width.
                if let Some(w) = self.shot_widths.get(idx) {
                    self.lightbox_clamp.set_maximum_size(w.saturating_mul(2));
                }
                self.lightbox_visible = true;
            }
            DetailMsg::DismissShot => {
                self.lightbox_visible = false;
            }
            DetailMsg::ReportMatch => {
                let name = self
                    .meta
                    .as_ref()
                    .map(|m| m.name.clone())
                    .unwrap_or_default();
                let dialog = adw::AlertDialog::new(
                    Some(&t("Not the Same App?")),
                    Some(&t("Nix App Center matched the nixpkgs package “{attr}” with the Flathub app “{name}”. If they are different apps, Nix App Center stops showing Flathub data (icon, screenshots, reviews) for this package.")
                        .replace("{attr}", &self.package.attr)
                        .replace("{name}", &name)),
                );
                dialog.add_response("cancel", &t("_Cancel"));
                dialog.add_response("unmatch", &t("_Not the Same App"));
                dialog.set_response_appearance("unmatch", adw::ResponseAppearance::Destructive);
                let s = sender.input_sender().clone();
                dialog.connect_response(None, move |_, r| {
                    if r == "unmatch" {
                        let _ = s.send(DetailMsg::Unmatch);
                    }
                });
                dialog.present(Some(&self.toast_overlay));
            }
            DetailMsg::Unmatch => {
                let text = match nix_app_center_core::report_mapping(&self.package.attr, "") {
                    Ok(()) => {
                        nix_app_center_core::forget_app_meta(&self.package.attr);
                        t("Saved. Open the page again to see the package alone.")
                    }
                    Err(e) => crate::util::failed(&e),
                };
                crate::util::toast(&self.toast_overlay, &text);
            }
            DetailMsg::Open => {
                use gtk::gio::prelude::AppInfoExt;
                let launched = self
                    .installed
                    .as_ref()
                    .and_then(|a| gtk::gio::DesktopAppInfo::from_filename(&a.desktop_file))
                    .is_some_and(|app| {
                        app.launch(&[], None::<&gtk::gio::AppLaunchContext>).is_ok()
                    });
                if !launched {
                    crate::util::toast(&self.toast_overlay, &t("Could not open the app."));
                }
            }
            DetailMsg::Primary if self.is_self() => {
                crate::util::toast(&self.toast_overlay, &t("This is the app you are using."));
            }
            DetailMsg::Primary => {
                sender.input(if self.installed.is_some() {
                    DetailMsg::Open
                } else if self.cli_first() {
                    DetailMsg::Shell
                } else {
                    DetailMsg::Run
                });
            }
            DetailMsg::AltLaunch => {
                sender.input(if self.cli_first() {
                    DetailMsg::Run
                } else {
                    DetailMsg::Shell
                });
            }
            DetailMsg::Run => {
                let name = meta_name(&self.meta, &self.package.name);
                if self.meta.as_ref().map(|m| m.broken).unwrap_or(false) {
                    crate::util::toast(
                        &self.toast_overlay,
                        &t("{} is marked broken in nixpkgs. Trying anyway…").replace("{}", &name),
                    );
                } else {
                    crate::util::toast(
                        &self.toast_overlay,
                        &t("Starting {}…").replace("{}", &name),
                    );
                }
                match nix_app_center_core::run(&self.package) {
                    Ok(child) => {
                        let s = sender.input_sender().clone();
                        std::thread::spawn(move || {
                            if let Some(err) = nix_app_center_core::run_failure(child) {
                                let _ = s.send(DetailMsg::RunFailed(err));
                            }
                        });
                    }
                    Err(e) => {
                        crate::util::toast(
                            &self.toast_overlay,
                            &t("Could not start: {}").replace("{}", &crate::util::tr_err(&e)),
                        );
                    }
                }
            }
            DetailMsg::RunFailed(err) => {
                let name = meta_name(&self.meta, &self.package.name);
                crate::util::toast(
                    &self.toast_overlay,
                    &t("{name} stopped with an error: {err}")
                        .replace("{name}", &name)
                        .replace("{err}", &err),
                );
            }
            DetailMsg::ToggleKeep if self.installed_elsewhere() => {}
            DetailMsg::ToggleKeep if !self.managed => sender.input(DetailMsg::ProfileToggle),
            DetailMsg::ProfileToggle => {
                if self.profile_busy {
                    return;
                }
                self.profile_busy = true;
                let (attr, name) = (self.package.attr.clone(), self.profile_name.clone());
                crate::util::toast(
                    &self.toast_overlay,
                    &if name.is_some() {
                        t("Uninstalling…")
                    } else {
                        t("Installing…")
                    },
                );
                let s = sender.input_sender().clone();
                std::thread::spawn(move || {
                    let res = match &name {
                        Some(n) => nix_app_center_core::profile_remove(n).map(|()| None),
                        None => nix_app_center_core::profile_add(&attr).map(|()| {
                            nix_app_center_core::profile_elements()
                                .into_iter()
                                .find(|e| e.is_attr(&attr))
                                .map(|e| e.name)
                        }),
                    };
                    let _ = s.send(DetailMsg::ProfileDone(res.map_err(|e| e.to_string())));
                });
            }
            DetailMsg::ProfileDone(res) => {
                self.profile_busy = false;
                let text = match res {
                    Ok(Some(name)) => {
                        self.profile_name = Some(name);
                        t("Installed for your user.")
                    }
                    Ok(None) => {
                        self.profile_name = None;
                        t("Uninstalled.")
                    }
                    Err(e) => crate::util::failed(&e),
                };
                self.installed = nix_app_center_core::installed_app(
                    &self.package.attr,
                    self.meta.as_ref().and_then(|m| m.app_id.as_deref()),
                );
                crate::util::toast(&self.toast_overlay, &text);
            }
            DetailMsg::ToggleKeep => {
                let next = if self.kept {
                    DetailMsg::Unkeep
                } else {
                    DetailMsg::Keep
                };
                sender.input(next);
            }
            DetailMsg::Shell => match nix_app_center_core::shell(&self.package) {
                Ok(nix_app_center_core::ShellOutcome::Spawned) => crate::util::toast(
                    &self.toast_overlay,
                    &t("{} opened in a terminal…").replace("{}", &self.package.name),
                ),
                Ok(nix_app_center_core::ShellOutcome::NoTerminal) => {
                    if let Some(display) = gtk::gdk::Display::default() {
                        display
                            .clipboard()
                            .set_text(&nix_app_center_core::shell_command(
                                &self.package,
                                self.unfree(),
                            ));
                    }
                    crate::util::toast(
                        &self.toast_overlay,
                        &t("No terminal found. Command copied."),
                    );
                }
                Err(e) => crate::util::toast(
                    &self.toast_overlay,
                    &t("Could not open a shell: {}").replace("{}", &crate::util::tr_err(&e)),
                ),
            },
            DetailMsg::Keep if self.managed && self.lookups > 0 => {
                self.keep_pending = true;
                // Never wait more than a few seconds.
                let s = sender.input_sender().clone();
                gtk::glib::timeout_add_seconds_local_once(4, move || {
                    let _ = s.send(DetailMsg::KeepNow);
                });
                crate::util::toast(
                    &self.toast_overlay,
                    &t("Checking how this app can be installed…"),
                );
            }
            DetailMsg::Keep if self.managed && self.mode_offer().has_choice() => {
                let s = sender.input_sender().clone();
                let everyone = nix_app_center_core::load_settings().install_for_everyone
                    && nix_app_center_core::detect_layout().system.is_some();
                let default = if everyone {
                    nix_app_center_core::InstallMode::System
                } else {
                    nix_app_center_core::InstallMode::Home
                };
                crate::components::install_options::present_new(
                    &self.toast_overlay,
                    self.mode_offer(),
                    default,
                    move |mode| {
                        let _ = s.send(DetailMsg::KeepAs(mode));
                    },
                );
            }
            DetailMsg::KeepNow => {
                if std::mem::take(&mut self.keep_pending) {
                    self.lookups = 0;
                    sender.input(DetailMsg::Keep);
                }
            }
            DetailMsg::KeepAs(mode)
                if !self.consented(DetailMsg::KeepAs(mode.clone()), &sender) => {}
            DetailMsg::KeepAs(mode) => {
                let res = nix_app_center_core::keep(&self.package)
                    .and_then(|()| nix_app_center_core::set_mode(&self.package, &mode))
                    .map_err(|e| e.to_string());
                sender.input(DetailMsg::BlocksSaved(res));
            }
            DetailMsg::Keep if !self.consented(DetailMsg::Keep, &sender) => {}
            DetailMsg::Keep => match nix_app_center_core::keep(&self.package) {
                Ok(()) => {
                    self.kept = true;
                    self.record_consent();
                    self.prompt_apply_or_attach(&sender);
                }
                Err(e) => crate::util::toast(&self.toast_overlay, &crate::util::failed(&e)),
            },
            DetailMsg::Unkeep => match nix_app_center_core::unkeep(&self.package.attr) {
                Ok(()) => {
                    self.kept = false;
                    self.pin = None;
                    apply_toast(
                        &self.toast_overlay,
                        &sender,
                        &t("Removed from your configuration. Apply it to uninstall."),
                    );
                }
                Err(e) => crate::util::toast(&self.toast_overlay, &crate::util::failed(&e)),
            },
            DetailMsg::AdvancedEdit if self.installed_elsewhere() => {}
            DetailMsg::AdvancedEdit if !self.consented(DetailMsg::AdvancedEdit, &sender) => {}
            DetailMsg::AdvancedEdit => {
                let m = nix_app_center_core::load_manifest();
                let (home, system) = m
                    .kept
                    .iter()
                    .find(|e| e.package.attr == self.package.attr)
                    .map(|e| (e.home_nix.clone(), e.system_nix.clone()))
                    .unwrap_or((None, None));
                let layout = nix_app_center_core::detect_layout();
                let system_available = layout.system.is_some();
                // Start from the plain entry.
                let home = home.or_else(|| {
                    Some(nix_app_center_core::default_home_block(
                        &layout,
                        &self.package.attr,
                    ))
                });
                let pkg = self.package.clone();
                let s = sender.input_sender().clone();
                nix_editor::present(
                    &self.toast_overlay,
                    &self.package,
                    home,
                    system,
                    system_available,
                    move |blocks| {
                        let res = nix_app_center_core::set_blocks(&pkg, blocks.home, blocks.system)
                            .map_err(|e| e.to_string());
                        let _ = s.send(DetailMsg::BlocksSaved(res));
                    },
                );
            }
            DetailMsg::BlocksSaved(res) => match res {
                Ok(()) => {
                    self.record_consent();
                    // Editing an app keeps it.
                    self.kept = true;
                    self.custom_blocks = nix_app_center_core::load_manifest()
                        .entry(&self.package.attr)
                        .is_some_and(|e| e.home_nix.is_some());
                    if let Some(meta) = self.meta.clone() {
                        self.rebuild_problems(&meta, &sender);
                        self.rebuild_build_options(&meta, &sender);
                    }
                    self.prompt_apply_or_attach(&sender);
                }
                Err(e) => crate::util::toast(&self.toast_overlay, &crate::util::failed(&e)),
            },
            DetailMsg::ApplyConfig => match nix_app_center_core::apply_argv() {
                Some(argv) => {
                    let s = sender.input_sender().clone();
                    crate::components::apply_dialog::present(
                        &self.toast_overlay,
                        &t("Applying Configuration"),
                        vec![argv],
                        move |res| {
                            let _ = s.send(DetailMsg::Applied(res));
                        },
                    );
                }
                None => sender.input(DetailMsg::Applied(Ok(
                    nix_app_center_core::ApplyOutcome::UnknownLayout,
                ))),
            },
            DetailMsg::Applied(res) => {
                crate::util::toast(&self.toast_overlay, &crate::util::describe_apply(res));
            }
            DetailMsg::CopyName => {
                if let Some(display) = gtk::gdk::Display::default() {
                    display.clipboard().set_text(&self.package.attr);
                }
                crate::util::toast(
                    &self.toast_overlay,
                    &t("{} copied.").replace("{}", &self.package.attr),
                );
            }
            DetailMsg::CopyCommand => {
                if let Some(display) = gtk::gdk::Display::default() {
                    display
                        .clipboard()
                        .set_text(&nix_app_center_core::run_command(
                            &self.package,
                            self.unfree(),
                        ));
                }
                crate::util::toast(&self.toast_overlay, &t("Command copied."));
            }
        }
    }
}

impl DetailModel {
    /// True when the user's own configuration installs it.
    /// True when the page offers to install the app beside trying it.
    fn install_shown(&self) -> bool {
        self.installed.is_none() && !self.kept && !self.is_self()
    }

    fn installed_elsewhere(&self) -> bool {
        !self.kept && self.profile_name.is_none() && self.installed.is_some()
    }

    /// Holds the app at `choice`, else at the revision in use. Downloads in
    /// a thread.
    fn start_hold(
        &mut self,
        choice: Option<nix_app_center_core::VersionChoice>,
        sender: &ComponentSender<Self>,
    ) {
        self.holding = true;
        crate::util::toast(
            &self.toast_overlay,
            &t("Downloading nixpkgs to hold this version…"),
        );
        let pkg = self.package.clone();
        let version = self.meta.as_ref().and_then(|m| m.version.clone());
        let s = sender.input_sender().clone();
        std::thread::spawn(move || {
            let pin = match choice {
                Some(c) => nix_app_center_core::pin_at(&c.rev, Some(c.version)),
                None => nix_app_center_core::pin_current(version),
            };
            let res = pin
                .and_then(|p| nix_app_center_core::set_pin(&pkg, Some(p.clone())).map(|()| Some(p)))
                .map_err(|e| e.to_string());
            let _ = s.send(DetailMsg::Held(res));
        });
    }

    /// True when the menu offers to hold or release the app.
    fn can_hold(&self) -> bool {
        self.managed
            && !self.installed_elsewhere()
            && !self.custom_blocks
            && (self.pin.is_some() || nix_app_center_core::pinned_rev().is_some())
    }

    /// True when the app can be taken off: kept, installed with nix
    /// profile, or tried.
    fn removable(&self) -> bool {
        self.kept || self.profile_name.is_some() || self.other.is_some() || self.tried()
    }

    fn tried(&self) -> bool {
        nix_app_center_core::load_tried()
            .tried
            .iter()
            .any(|e| e.package.attr == self.package.attr)
    }

    fn remove_tooltip(&self) -> String {
        if self.kept {
            t("Take the app out of your configuration. It is uninstalled when you apply.")
        } else if self.profile_name.is_some() {
            t("Uninstall the app from your user profile.")
        } else if let Some(item) = &self.other {
            match item.origin {
                nix_app_center_core::Origin::Flatpak => t("Uninstall the Flatpak."),
                nix_app_center_core::Origin::AppImage => {
                    t("Delete the AppImage and its menu entry.")
                }
                _ => t("Uninstall the app from your nix-env profile."),
            }
        } else {
            t("Delete the tried app from the store.")
        }
    }

    fn keep_tooltip(&self) -> String {
        if self.installed_elsewhere() {
            return t("Your own configuration installs this app; Nix App Center leaves it alone.");
        }
        match (self.managed, self.kept, self.profile_name.is_some()) {
            (true, true, _) => {
                t("Take the app out of your configuration. It is uninstalled when you apply.")
            }
            (true, false, _) => {
                t("Add the app to your configuration. It is installed when you apply.")
            }
            (false, _, _) => t("Install or remove the app for your user only, with nix profile."),
        }
    }

    fn keep_label(&self) -> String {
        if self.installed_elsewhere() {
            return match self.installed.as_ref().map(|a| a.scope) {
                Some(nix_app_center_core::Scope::System) => t("In Your System Configuration"),
                _ => t("In Your User Configuration"),
            };
        }
        match (self.managed, self.kept, self.profile_name.is_some()) {
            (true, true, _) => t("_Remove from Configuration"),
            (true, false, _) => t("_Add to Configuration"),
            (false, _, true) => t("_Uninstall"),
            (false, _, false) => t("_Install for This User"),
        }
    }

    /// What nixpkgs needs allowed to build this app, and the user has not
    /// allowed yet.
    fn missing_consent(&self) -> nix_app_center_core::Allowance {
        if self.config_allows {
            return Default::default();
        }
        let entry = nix_app_center_core::load_manifest()
            .entry(&self.package.attr)
            .map(|e| (e.allow_unfree, e.allow_insecure))
            .unwrap_or_default();
        let insecure = self.meta.as_ref().is_some_and(|m| m.insecure);
        nix_app_center_core::Allowance {
            unfree: self.unfree()
                && !self.consent.unfree
                && !entry.0
                && !nix_app_center_core::load_settings().allow_all_unfree,
            insecure: insecure && !self.consent.insecure && !entry.1,
        }
    }

    /// True when `next` may go on; otherwise asks first and sends it again
    /// once allowed.
    fn consented(&self, next: DetailMsg, sender: &ComponentSender<Self>) -> bool {
        let missing = self.missing_consent();
        if missing == nix_app_center_core::Allowance::default() {
            return true;
        }
        let s = sender.input_sender().clone();
        let name = meta_name(&self.meta, &self.package.name);
        let vulnerabilities = self
            .meta
            .as_ref()
            .map(|m| m.known_vulnerabilities.join(", "))
            .unwrap_or_default();
        crate::components::consent_dialog::present(
            &self.toast_overlay,
            &name,
            missing,
            &vulnerabilities,
            move |allow| {
                let _ = s.send(DetailMsg::Consent(allow, Box::new(next)));
            },
        );
        false
    }

    /// Writes what the user allowed into the kept entry.
    fn record_consent(&self) {
        let insecure = self.meta.as_ref().is_some_and(|m| m.insecure);
        let all = nix_app_center_core::load_settings().allow_all_unfree;
        let allow = nix_app_center_core::Allowance {
            unfree: self.unfree() && (self.consent.unfree || all),
            insecure: insecure && self.consent.insecure,
        };
        if let Err(e) = nix_app_center_core::allow(&self.package.attr, allow) {
            crate::util::toast(&self.toast_overlay, &crate::util::failed(&e));
        }
    }

    /// True when the license is known to be unfree.
    fn unfree(&self) -> bool {
        self.meta.as_ref().and_then(|m| m.is_free_license) == Some(false)
    }

    /// True on the page of Nix App Center itself: running it only
    /// raises this window.
    fn is_self(&self) -> bool {
        self.package.attr == crate::util::SELF_ATTR
    }

    /// How Nix App Center installs this app; `None` when custom blocks
    /// say more.
    fn mode(&self) -> Option<nix_app_center_core::InstallMode> {
        nix_app_center_core::load_manifest()
            .entry(&self.package.attr)
            .and_then(|e| e.mode())
    }

    /// One module lookup answered; a waiting add goes on once all did.
    fn lookup_done(&mut self, sender: &ComponentSender<Self>) {
        self.lookups = self.lookups.saturating_sub(1);
        if self.lookups == 0 && std::mem::take(&mut self.keep_pending) {
            sender.input(DetailMsg::Keep);
        }
    }

    /// Where and how this app can be installed here.
    fn mode_offer(&self) -> crate::components::install_options::Offer {
        let layout = nix_app_center_core::detect_layout();
        crate::components::install_options::Offer {
            home: layout.home.is_some(),
            system: layout.system.is_some(),
            module: self
                .module
                .as_ref()
                .filter(|_| layout.system.is_some())
                .map(|o| o.name.clone()),
            home_module: self
                .home_module
                .as_ref()
                .filter(|_| layout.home.is_some())
                .map(|o| o.name.clone()),
        }
    }

    fn cli_first(&self) -> bool {
        self.meta.as_ref().is_some_and(|m| m.app_id.is_none())
    }

    /// Mounts the spinner, ready and failed pages.
    fn build_stack(&self, ready: &gtk::Box) {
        let spinner = adw::StatusPage::new();
        spinner.set_paintable(Some(&adw::SpinnerPaintable::new(Some(&self.stack))));
        spinner.set_title(&t("Loading App Details"));
        self.stack.add_named(&spinner, Some("spinner"));

        self.stack.add_named(ready, Some("ready"));

        let failed = adw::StatusPage::new();
        failed.set_icon_name(Some("dialog-error-symbolic"));
        failed.set_title(&t("Unable to Show App Details"));
        failed.set_description(Some(&t("No metadata could be retrieved for this package.")));
        self.stack.add_named(&failed, Some("failed"));

        self.stack.set_visible_child_name("spinner");
    }

    fn rebuild_context_bar(&self, meta: &AppMeta, sender: &ComponentSender<Self>) {
        let offered =
            self.offered_cache.is_some() && self.size_loaded && self.closure_size.is_none();
        let tiles = build_context_tiles(meta, self.size_loaded, self.closure_size, offered);
        if offered {
            let s = sender.input_sender().clone();
            tiles[0].connect_clicked(move |_| {
                let _ = s.send(DetailMsg::UseCache);
            });
        }
        context_bar::fill(&self.ctx_bar, tiles);
    }

    /// The version section, with its version choice when the app can be held.
    fn rebuild_versions(&self, meta: &AppMeta, sender: &ComponentSender<Self>) {
        // The rail shows up to six versions; the dialog, the rest.
        let shown = self.nix_versions.as_deref().unwrap_or_default().len();
        let rail_covers = (2..=6).contains(&shown);
        let on_choose = (self.can_hold() && !self.holding && !rail_covers).then(|| {
            let s = sender.input_sender().clone();
            Box::new(move || {
                let _ = s.send(DetailMsg::ChooseVersion);
            }) as Box<dyn Fn()>
        });
        let unstable = self
            .unstable
            .clone()
            .filter(|_| self.can_hold() && !self.holding)
            .map(|choice| {
                let s = sender.input_sender().clone();
                let version = choice.version.clone();
                (
                    version,
                    Box::new(move || {
                        let _ = s.send(DetailMsg::HoldAt(choice.clone()));
                    }) as Box<dyn Fn()>,
                )
            });
        build_version_history(
            &self.version_box,
            meta,
            meta.version.as_deref(),
            self.nix_versions.as_deref().unwrap_or_default(),
            self.installed.as_ref().map(|a| a.version.as_str()) == meta.version.as_deref(),
            VersionActions {
                choose: on_choose,
                unstable,
            },
            self.toast_overlay.clone().upcast(),
        );
        let pick = (self.can_hold() && !self.holding).then(|| {
            let s = sender.input_sender().clone();
            std::rc::Rc::new(move |c: nix_app_center_core::VersionChoice| {
                let _ = s.send(DetailMsg::HoldAt(c));
            }) as std::rc::Rc<dyn Fn(nix_app_center_core::VersionChoice)>
        });
        if let Some(rail) = version_rail(
            self.nix_versions.as_deref().unwrap_or_default(),
            self.installed.as_ref().map(|a| a.version.as_str()),
            self.pin.as_ref().map(|p| p.rev.as_str()),
            meta.version.as_deref(),
            pick,
        ) {
            self.version_box.prepend(&rail);
            self.version_box.set_visible(true);
        }
        // Only for what Nix App Center writes or would write.
        let ours = self.kept || self.installed.is_none();
        if let Some((file, line)) = ours
            .then(|| nix_app_center_core::written_line(&self.package))
            .flatten()
        {
            self.version_box.append(&written_card(&file, &line));
            self.version_box.set_visible(true);
        }
    }

    fn rebuild_problems(&self, meta: &AppMeta, sender: &ComponentSender<Self>) {
        self.rebuild_versions(meta, sender);
        while let Some(c) = self.problems_box.first_child() {
            self.problems_box.remove(&c);
        }
        if let Some(bar) =
            infobox::problems(meta.broken, meta.insecure, &meta.known_vulnerabilities)
        {
            self.problems_box.append(&bar);
        }
        if let Some(pin) = &self.pin {
            let s = sender.input_sender().clone();
            self.problems_box.append(&infobox::held(pin, move || {
                let _ = s.send(DetailMsg::ToggleHold);
            }));
        }
        if let (Some(app), Some(nixpkgs), None) =
            (&self.installed, meta.version.as_deref(), &self.pin)
        {
            // An older one only waits for an apply.
            if !app.version.is_empty()
                && app.version != nixpkgs
                && !nix_app_center_core::version_newer(nixpkgs, &app.version)
            {
                self.problems_box
                    .append(&infobox::changed(&app.version, nixpkgs));
            }
        }
        if let Some((file, line)) = self.declared.as_ref().filter(|_| !self.kept) {
            let s = sender.input_sender().clone();
            self.problems_box
                .append(&infobox::declared(file, *line, move || {
                    let _ = s.send(DetailMsg::TakeOver);
                }));
        }
        self.problems_box
            .set_visible(self.problems_box.first_child().is_some());
    }

    /// The build options section: a switch per recipe flag. Only where Nix App
    /// Center writes the configuration.
    fn rebuild_build_options(&mut self, meta: &AppMeta, sender: &ComponentSender<Self>) {
        while let Some(c) = self.build_box.first_child() {
            self.build_box.remove(&c);
        }
        self.flag_rows.clear();
        let entry = nix_app_center_core::load_manifest()
            .kept
            .into_iter()
            .find(|e| e.package.attr == self.package.attr);
        let editable = self.managed
            && !self.installed_elsewhere()
            && entry.as_ref().is_none_or(|e| e.home_nix.is_none());
        if meta.build_flags.is_empty() || !editable {
            self.build_box.set_visible(false);
            return;
        }
        let saved = entry.map(|e| e.flags).unwrap_or_default();

        let expander = adw::ExpanderRow::builder()
            .title(esc(&t("Build Options")))
            .subtitle(esc(&t(
                "Changing an option builds the app on your computer, which can take a long time.",
            )))
            .build();
        expander.add_prefix(&gtk::Image::from_icon_name("emblem-system-symbolic"));
        for flag in &meta.build_flags {
            let active = saved
                .iter()
                .find(|(n, _)| *n == flag.name)
                .map_or(flag.default, |(_, v)| *v);
            let row = adw::SwitchRow::builder()
                .title(esc(&flag.name))
                .subtitle(esc(&if flag.default {
                    t("On by default")
                } else {
                    t("Off by default")
                }))
                .active(active)
                .build();
            expander.add_row(&row);
            self.flag_rows.push((flag.name.clone(), flag.default, row));
        }
        let save = adw::ButtonRow::builder()
            .title(t("_Save Build Options"))
            .use_underline(true)
            .build();
        save.connect_activated({
            let s = sender.input_sender().clone();
            move |_| {
                let _ = s.send(DetailMsg::SaveBuildOptions);
            }
        });
        expander.add_row(&save);

        let list = crate::util::boxed_list();
        list.append(&expander);
        self.build_box.append(&list);
        self.build_box.set_visible(true);
    }

    /// The ratings section; the rating and the reviews arrive apart.
    fn rebuild_reviews(&self, reviews: Option<&[Review]>) {
        match self.rating.filter(|r| r.total > 0) {
            Some(rating) => build_reviews(
                &self.reviews_box,
                &rating,
                reviews,
                self.meta
                    .as_ref()
                    .and_then(|m| Some((m.app_id.clone()?, m.version.clone().unwrap_or_default()))),
                &self.toast_overlay,
            ),
            None => self.reviews_box.set_visible(false),
        }
    }
}

/// Header stars and review count.
fn build_stars(container: &gtk::Box, rating: &Rating) {
    while let Some(c) = container.first_child() {
        container.remove(&c);
    }
    let stars = stars_widget(rating.stars, 16);
    stars.set_halign(gtk::Align::Start);
    stars.set_valign(gtk::Align::Center);
    container.append(&stars);

    let count = gtk::Label::new(Some(&format!("({})", rating.total)));
    count.set_margin_start(5);
    count.set_halign(gtk::Align::Start);
    count.set_valign(gtk::Align::Center);
    count.add_css_class("dim-label");
    container.append(&count);

    container.set_visible(true);
}

/// The ratings section: histogram and write button, featured review and
/// the full list.
fn build_reviews(
    container: &gtk::Box,
    rating: &Rating,
    reviews: Option<&[Review]>,
    app: Option<(String, String)>,
    overlay: &adw::ToastOverlay,
) {
    while let Some(c) = container.first_child() {
        container.remove(&c);
    }

    let title = gtk::Label::new(Some(&t("Ratings & Reviews")));
    title.set_xalign(0.0);
    title.set_halign(gtk::Align::Start);
    title.set_valign(gtk::Align::Start);
    title.set_hexpand(true);
    title.add_css_class("title-2");
    container.append(&title);

    let inner = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    inner.set_homogeneous(true);

    let left = crate::util::boxed_list();
    let hist_row = gtk::ListBoxRow::new();
    hist_row.set_activatable(false);
    hist_row.set_selectable(false);
    let hist_clamp = adw::Clamp::new();
    hist_clamp.set_halign(gtk::Align::Start);
    hist_clamp.set_maximum_size(500);
    hist_clamp.set_tightening_threshold(500);
    hist_clamp.set_valign(gtk::Align::Center);
    hist_clamp.set_child(Some(&review_histogram::histogram(rating)));
    hist_row.set_child(Some(&hist_clamp));
    left.append(&hist_row);

    let write = adw::ButtonRow::new();
    write.set_title(&t("_Write a Review"));
    write.set_use_underline(true);
    write.set_end_icon_name(Some("go-next-symbolic"));
    match app {
        Some((app_id, version)) => {
            let overlay = overlay.clone();
            write.connect_activated(move |row| {
                let overlay = overlay.clone();
                crate::components::details::review_dialog::present(
                    row,
                    app_id.clone(),
                    version.clone(),
                    move |res| {
                        let text = match res {
                            Ok(()) => t("Thanks, your review was sent."),
                            Err(e) => crate::util::failed(&e),
                        };
                        crate::util::toast(&overlay, &text);
                    },
                );
            });
        }
        None => write.set_sensitive(false),
    }
    left.append(&write);
    inner.append(&left);

    let right = crate::util::boxed_list();
    if let Some(featured) = reviews.and_then(nix_app_center_core::featured_review) {
        right.append(&review_row::row(featured));
    }
    let all = adw::ButtonRow::new();
    all.set_title(&t("All Reviews"));
    all.set_end_icon_name(Some("go-next-symbolic"));
    match reviews.filter(|r| !r.is_empty()) {
        Some(list) => {
            let list = list.to_vec();
            let parent = container.clone();
            all.connect_activated(move |_| show_reviews_dialog(&list, &parent));
        }
        None => all.set_sensitive(false),
    }
    right.append(&all);
    inner.append(&right);

    container.append(&inner);
    container.set_visible(true);
}

/// Dialog listing every review, best first.
fn show_reviews_dialog(reviews: &[Review], parent: &impl IsA<gtk::Widget>) {
    let list = crate::util::boxed_list();
    let mut sorted: Vec<&Review> = reviews.iter().collect();
    sorted.sort_by_key(|r| std::cmp::Reverse(r.score));
    for r in sorted {
        list.append(&review_row::row(r));
    }
    present_dialog(&t("All Reviews"), &list, 560, 640, parent);
}

/// A dialog with a header bar and a scrolled, clamped `content`.
fn present_dialog(
    title: &str,
    child: &impl IsA<gtk::Widget>,
    width: i32,
    height: i32,
    parent: &impl IsA<gtk::Widget>,
) {
    let c = adw::Clamp::new();
    c.set_maximum_size(600);
    c.set_margin_top(12);
    c.set_margin_bottom(12);
    c.set_margin_start(12);
    c.set_margin_end(12);
    c.set_child(Some(child));

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_child(Some(&c));

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    toolbar.set_content(Some(&scroller));

    let dialog = adw::Dialog::new();
    dialog.set_title(title);
    dialog.set_content_width(width);
    dialog.set_content_height(height);
    dialog.set_child(Some(&toolbar));
    dialog.present(Some(parent));
}

/// The four context tiles: download size, safety (nixpkgs problems, else
/// not sandboxed), hardware, age rating.
fn build_context_tiles(
    meta: &AppMeta,
    size_loaded: bool,
    closure_size: Option<u64>,
    cache_offered: bool,
) -> [gtk::Button; 4] {
    let (storage_val, storage_desc) = if !size_loaded {
        ("…".into(), t("Computing size…"))
    } else if let Some(bytes) = closure_size {
        (
            gtk::glib::format_size(bytes).to_string(),
            t("Total download including dependencies"),
        )
    } else if cache_offered {
        (
            "?".into(),
            t("Needs a local build, or its flake's binary cache"),
        )
    } else {
        ("?".into(), t("Needs a local build"))
    };
    let storage = context_bar::tile(
        Content::Text(&storage_val),
        "grey",
        &t("Download Size"),
        &storage_desc,
    );

    let safety_tile = if meta.broken {
        context_bar::tile(
            Content::Icon("app-safety-unsafe-symbolic"),
            "red",
            &t("Broken"),
            &t("Marked broken in nixpkgs: running it will probably fail"),
        )
    } else if meta.insecure || !meta.known_vulnerabilities.is_empty() {
        let d = if meta.known_vulnerabilities.is_empty() {
            t("Marked insecure in nixpkgs")
        } else {
            t("Known vulnerabilities: {}").replace("{}", &meta.known_vulnerabilities.join(", "))
        };
        context_bar::tile(
            Content::Icon("app-safety-unsafe-symbolic"),
            "red",
            &t("Vulnerable"),
            &d,
        )
    } else {
        let (color, desc) = match meta.is_free_license {
            Some(true) => ("grey", t("Free software with your full user rights")),
            Some(false) => ("orange", t("Proprietary, with your full user rights")),
            None => ("grey", t("Runs with your full user rights")),
        };
        context_bar::tile(
            Content::Icon("app-safety-unknown-symbolic"),
            color,
            &t("Not Sandboxed"),
            &desc,
        )
    };

    let hardware = context_bar::tile(
        Content::Icon("video-display-symbolic"),
        "grey",
        &t("Desktop Only"),
        &t("Works on desktops and laptops"),
    );

    let age = match &meta.age_label {
        Some(label) => {
            let desc = if meta.age_descriptions.is_empty() {
                t("No inappropriate content")
            } else {
                let d: Vec<String> = meta
                    .age_descriptions
                    .iter()
                    .map(|d| t(d.as_str()))
                    .collect();
                d.join("; ")
            };
            context_bar::tile(
                Content::Text(label),
                age_color(label),
                &t("Age Rating"),
                &desc,
            )
        }
        None => context_bar::tile(
            Content::Text("?"),
            "grey",
            &t("Age Rating"),
            &t("No age rating information"),
        ),
    };
    // Every app says the same here, or nothing is known.
    hardware.set_visible(false);
    age.set_visible(meta.age_label.is_some());

    [storage, safety_tile, hardware, age]
}

/// CSS tint of an age lozenge.
fn age_color(label: &str) -> &'static str {
    let n: u32 = label.trim_end_matches('+').parse().unwrap_or(0);
    if n >= 18 {
        "details-rating-18"
    } else if n >= 15 {
        "details-rating-15"
    } else if n >= 12 {
        "details-rating-12"
    } else if n >= 5 {
        "details-rating-5"
    } else {
        "details-rating-0"
    }
}

/// What the version section offers besides the history.
struct VersionActions {
    /// Opens the version choice.
    choose: Option<Box<dyn Fn()>>,
    /// A newer version in unstable, and installing it.
    unstable: Option<(String, Box<dyn Fn()>)>,
}

/// The last versions nixpkgs shipped, oldest to newest, as stops on a
/// line: filled when prebuilt, the running, held and channel ones named.
/// Picking one holds the app there.
fn version_rail(
    history: &[nix_app_center_core::VersionChoice],
    running: Option<&str>,
    held_rev: Option<&str>,
    channel: Option<&str>,
    pick: Option<std::rc::Rc<dyn Fn(nix_app_center_core::VersionChoice)>>,
) -> Option<gtk::Box> {
    const SHOWN: usize = 6;
    let mut stops: Vec<&nix_app_center_core::VersionChoice> = history.iter().take(SHOWN).collect();
    if stops.len() < 2 {
        return None;
    }
    stops.reverse();
    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.add_css_class("card");
    card.add_css_class("version-rail");
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let title = gtk::Label::new(Some(&t("Recent Versions")));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    title.set_hexpand(true);
    head.append(&title);
    // The legend only helps when both kinds show.
    if stops.iter().any(|c| c.cached) && stops.iter().any(|c| !c.cached) {
        head.append(&crate::util::dim_label(&t(
            "Filled: ready to download. Hollow: builds on your machine.",
        )));
    }
    card.append(&head);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    row.set_homogeneous(true);
    let last = stops.len() - 1;
    for (i, choice) in stops.into_iter().enumerate() {
        let stop = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let version = gtk::Label::new(Some(&choice.version));
        version.add_css_class("heading");
        version.set_ellipsize(gtk::pango::EllipsizeMode::End);
        stop.append(&version);
        stop.append(&crate::util::dim_label(&choice.date));
        let dot = gtk::DrawingArea::new();
        dot.set_content_height(22);
        let (cached, mine) = (choice.cached, running == Some(choice.version.as_str()));
        dot.set_draw_func(move |area, cr, w, h| {
            let (w, h) = (f64::from(w), f64::from(h));
            let fg = area.color();
            cr.set_source_rgba(
                f64::from(fg.red()),
                f64::from(fg.green()),
                f64::from(fg.blue()),
                0.2,
            );
            cr.set_line_width(2.0);
            cr.move_to(if i == 0 { w / 2.0 } else { 0.0 }, h / 2.0);
            cr.line_to(if i == last { w / 2.0 } else { w }, h / 2.0);
            let _ = cr.stroke();
            let r = if mine { 9.0 } else { 6.0 };
            cr.arc(w / 2.0, h / 2.0, r, 0.0, std::f64::consts::TAU);
            if mine {
                cr.set_source_rgb(0.18, 0.62, 0.42);
            } else {
                cr.set_source_rgb(0.32, 0.47, 0.76);
            }
            cr.set_line_width(3.0);
            let _ = cr.stroke_preserve();
            if cached && !mine {
                let _ = cr.fill();
            } else {
                cr.set_source_rgb(1.0, 1.0, 1.0);
                let _ = cr.fill();
            }
        });
        stop.append(&dot);
        let tag = if held_rev == Some(choice.rev.as_str()) {
            Some((t("Held"), "warning"))
        } else if mine {
            Some((t("You run this"), "success"))
        } else if channel == Some(choice.version.as_str()) {
            Some((t("In your channel"), "accent"))
        } else {
            None
        };
        if let Some((text, tone)) = tag {
            let l = gtk::Label::new(Some(&text));
            l.add_css_class("caption-heading");
            l.add_css_class(tone);
            stop.append(&l);
        }
        match &pick {
            Some(pick) => {
                let button = gtk::Button::builder()
                    .child(&stop)
                    .css_classes(["flat"])
                    .build();
                button.set_tooltip_text(Some(
                    &t("Hold the app at {}").replace("{}", &choice.version),
                ));
                let (pick, choice) = (pick.clone(), choice.clone());
                button.connect_clicked(move |_| pick(choice.clone()));
                row.append(&button);
            }
            None => row.append(&stop),
        }
    }
    card.append(&row);
    Some(card)
}

/// The list item Nix App Center writes for the app, and in which file.
fn written_card(file: &str, line: &str) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
    card.add_css_class("card");
    card.add_css_class("written-card");
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let title = gtk::Label::new(Some(&t("What Nix App Center Writes")));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    title.set_hexpand(true);
    head.append(&title);
    head.append(&crate::util::dim_label(file));
    card.append(&head);
    let code = gtk::Label::new(Some(line));
    code.add_css_class("monospace");
    code.set_xalign(0.0);
    code.set_wrap(true);
    code.set_selectable(true);
    card.append(&code);
    card
}

/// The nixpkgs release (else the latest) and the full history button.
fn build_version_history(
    container: &gtk::Box,
    meta: &AppMeta,
    nix_version: Option<&str>,
    history: &[nix_app_center_core::VersionChoice],
    installed: bool,
    actions: VersionActions,
    parent: gtk::Widget,
) {
    let VersionActions {
        choose: on_choose,
        unstable,
    } = actions;
    let badge = nix_version.map(|_| {
        if installed {
            crate::i18n::pgettext("version badge", "Installed")
        } else {
            t("Available")
        }
    });
    while let Some(c) = container.first_child() {
        container.remove(&c);
    }
    let releases = match nix_version {
        Some(v) => nix_app_center_core::nix_releases(&meta.releases, v, history),
        None => meta.releases.clone(),
    };
    let Some(latest) = releases.first() else {
        container.set_visible(false);
        return;
    };
    let list = crate::util::boxed_list();
    list.append(&version_history_row::row(
        &latest.version,
        latest.timestamp,
        latest.description.as_deref(),
        badge.as_deref(),
        latest.url.as_deref(),
    ));

    if releases.len() > 1 {
        let more = adw::ButtonRow::new();
        more.set_title(&t("Release Notes"));
        more.set_end_icon_name(Some("go-next-symbolic"));

        more.connect_activated(move |_| {
            let list = crate::util::boxed_list();
            for (i, r) in releases.iter().enumerate() {
                list.append(&version_history_row::row(
                    &r.version,
                    r.timestamp,
                    r.description.as_deref(),
                    badge.as_deref().filter(|_| i == 0),
                    r.url.as_deref(),
                ));
            }
            present_dialog(&t("Release Notes"), &list, 480, 560, &parent);
        });
        list.append(&more);
    }
    if let Some((version, on_install)) = unstable {
        let row = adw::ActionRow::builder()
            .title(esc(&t("Version {} in Unstable").replace("{}", &version)))
            .subtitle(esc(&t("Newer than your configuration's nixpkgs. Installing it holds the app at that revision.")))
            .build();
        let install = gtk::Button::with_mnemonic(&t("_Install"));
        install.set_valign(gtk::Align::Center);
        install.add_css_class("pill");
        install.connect_clicked(move |_| on_install());
        row.add_suffix(&install);
        list.append(&row);
    }
    if let Some(on_choose) = on_choose {
        let choose = adw::ButtonRow::new();
        choose.set_title(&t("Choose a Version…"));
        choose.set_end_icon_name(Some("go-next-symbolic"));
        choose.set_tooltip_text(Some(&t(
            "Keep the installed version, or pick an earlier one.",
        )));
        choose.connect_activated(move |_| on_choose());
        list.append(&choose);
    }

    container.append(&list);
    container.set_visible(true);
}

/// License card and what Nix knows on the left, web links on the right.
fn build_license_box(
    container: &gtk::Box,
    meta: &AppMeta,
    pkg: &Package,
    on_wrong_app: impl Fn() + 'static,
) {
    while let Some(c) = container.first_child() {
        container.remove(&c);
    }
    container.set_homogeneous(true);

    let get_involved = meta.help.clone().or_else(|| meta.homepage.clone());
    let tile = if meta.is_free_license == Some(true) {
        license_tile::community(meta.license.as_deref(), get_involved)
    } else {
        license_tile::proprietary(meta.license.as_deref(), meta.is_free_license)
    };
    let left = gtk::Box::new(gtk::Orientation::Vertical, 12);
    left.set_valign(gtk::Align::Start);
    left.append(&tile);
    container.append(&left);

    let links = [
        (
            t("_Project Website"),
            "webpage-symbolic",
            meta.homepage.clone(),
        ),
        (t("_Donate"), "donate-symbolic", meta.donation.clone()),
        (
            t("Contribute _Translations"),
            "translations-symbolic",
            meta.translate.clone(),
        ),
        (
            t("_Report an Issue"),
            "computer-fail-symbolic",
            meta.bugtracker.clone(),
        ),
        (t("_Help"), "help-link-symbolic", meta.help.clone()),
        (
            t("Package _Recipe"),
            "document-edit-symbolic",
            meta.source_url.clone(),
        ),
        (
            t("Download _Page"),
            "folder-download-symbolic",
            meta.download_page.clone(),
        ),
    ];
    let present: Vec<_> = links
        .into_iter()
        .filter_map(|(label, icon, url)| {
            url.filter(|u| !u.trim().is_empty())
                .map(|u| (label, icon, u))
        })
        .collect();

    let web = crate::util::boxed_list();
    for (label, icon, url) in present {
        web.append(&link_row(&label, icon, &url));
    }
    {
        let list = crate::util::boxed_list();
        // A recipe position means maintainers are known.
        if meta.source_url.is_some() {
            list.append(&maintainers_row(meta));
        }
        for row in [commands_row(meta), opens_row(meta)].into_iter().flatten() {
            list.append(&row);
        }
        list.append(&by_hand_row(pkg));
        wiki_row(&list, meta, pkg);
        if meta.app_id.is_some() {
            let row = adw::ActionRow::builder()
                .title(esc(&t("Wrong App?")))
                .subtitle(esc(&t(
                    "This page shows another app's name, icon or pictures",
                )))
                .activatable(true)
                .build();
            row.add_prefix(&gtk::Image::from_icon_name("dialog-question-symbolic"));
            row.connect_activated(move |_| on_wrong_app());
            list.append(&row);
        }
        left.append(&list);
    }
    if web.first_child().is_some() {
        container.append(&web);
    } else {
        container.set_homogeneous(false);
    }
}

/// `105082` as `105K`.
fn compact(n: u64) -> String {
    match n {
        0..=9_999 => n.to_string(),
        10_000..=999_999 => format!("{}K", n / 1000),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}

fn info_row(title: &str, subtitle: &str, icon: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(esc(title))
        .subtitle(esc(subtitle))
        .subtitle_selectable(true)
        .build();
    row.add_prefix(&gtk::Image::from_icon_name(icon));
    row
}

/// The commands the package puts in `PATH`.
fn commands_row(meta: &AppMeta) -> Option<adw::ActionRow> {
    (!meta.binaries.is_empty()).then(|| {
        info_row(
            &t("Commands"),
            &meta.binaries.join(", "),
            "utilities-terminal-symbolic",
        )
    })
}

/// File types the app opens: names when few, else families.
fn opens_row(meta: &AppMeta) -> Option<adw::ActionRow> {
    let types = &meta.mediatypes;
    if types.is_empty() {
        return None;
    }
    let text = if types.len() <= 6 {
        types
            .iter()
            .map(|m| gtk::gio::content_type_get_description(m).to_string())
            .collect::<Vec<_>>()
            .join(", ")
    } else {
        let mut families: Vec<String> = Vec::new();
        for m in types {
            let family = match m.split('/').next().unwrap_or("") {
                "video" => t("Video"),
                "audio" => t("Audio"),
                "image" => t("Images"),
                "text" => t("Text"),
                _ => t("Other files"),
            };
            if !families.contains(&family) {
                families.push(family);
            }
        }
        format!(
            "{} · {}",
            families.join(", "),
            crate::util::plural("{} file type", "{} file types", types.len() as i64)
        )
    };
    Some(info_row(&t("Opens"), &text, "document-open-symbolic"))
}

/// The package's nixpkgs maintainers; an orphan is shown as such.
fn maintainers_row(meta: &AppMeta) -> adw::ActionRow {
    let people: Vec<String> = meta
        .maintainers
        .iter()
        .cloned()
        .chain(meta.teams.iter().map(|t| format!("{t} team")))
        .collect();
    let row = adw::ActionRow::builder()
        .title(t("nixpkgs Maintainers"))
        .subtitle(esc(&if people.is_empty() {
            t("Nobody maintains this package in nixpkgs.")
        } else {
            people.join(", ")
        }))
        .subtitle_selectable(true)
        .build();
    row.add_prefix(&gtk::Image::from_icon_name(if people.is_empty() {
        "dialog-warning-symbolic"
    } else {
        "system-users-symbolic"
    }));
    row
}

fn link_row(label: &str, icon: &str, url: &str) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.set_title(label);
    row.set_use_underline(true);
    row.set_tooltip_text(Some(url));
    row.set_activatable(true);
    row.add_prefix(&gtk::Image::from_icon_name(icon));
    row.add_suffix(&gtk::Image::from_icon_name("external-link-symbolic"));
    let url = url.to_string();
    row.connect_activated(move |_| {
        crate::util::open_uri(&url);
    });
    row
}

/// The grid of the add-ons and other apps sections.
fn tile_grid() -> gtk::FlowBox {
    let flow = gtk::FlowBox::new();
    flow.set_homogeneous(true);
    flow.set_column_spacing(14);
    flow.set_row_spacing(14);
    flow.set_min_children_per_line(1);
    flow.set_max_children_per_line(3);
    flow.set_hexpand(true);
    flow.set_valign(gtk::Align::Start);
    flow.set_selection_mode(gtk::SelectionMode::None);
    flow
}

fn meta_name(meta: &Option<AppMeta>, fallback: &str) -> String {
    meta.as_ref()
        .map(|x| x.name.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn meta_description(meta: &Option<AppMeta>, fallback: &str) -> String {
    meta.as_ref()
        .and_then(|x| x.description.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| {
            if fallback.is_empty() {
                t("No description.")
            } else {
                fallback.to_string()
            }
        })
}

/// Length past which the description collapses.
const DESC_COLLAPSE_CHARS: usize = 300;

fn desc_needs_toggle(meta: &Option<AppMeta>, fallback: &str) -> bool {
    meta_description(meta, fallback).chars().count() > DESC_COLLAPSE_CHARS
}

/// The description, cut on a word when collapsed.
fn desc_display(meta: &Option<AppMeta>, fallback: &str, expanded: bool) -> String {
    let full = meta_description(meta, fallback);
    if expanded || full.chars().count() <= DESC_COLLAPSE_CHARS {
        return full;
    }
    let mut end = full
        .char_indices()
        .nth(DESC_COLLAPSE_CHARS)
        .map(|(i, _)| i)
        .unwrap_or(full.len());
    if let Some(sp) = full[..end].rfind(char::is_whitespace) {
        end = sp;
    }
    format!("{}…", full[..end].trim_end())
}

/// True when the listing has nothing to show.
fn is_empty_meta(meta: &AppMeta) -> bool {
    meta.summary.is_none() && meta.description.is_none() && meta.version.is_none()
}

/// A Flatpak, AppImage or nix-env install of the package. Blocking.
fn other_install(
    attr: &str,
    version: &str,
    app_id: Option<&str>,
) -> Option<nix_app_center_core::Installed> {
    let pname = attr.rsplit('.').next().unwrap_or(attr);
    if nix_app_center_core::nix_env_names()
        .iter()
        .any(|n| n == pname)
    {
        return Some(nix_app_center_core::Installed {
            names: vec![pname.to_lowercase()],
            version: String::new(),
            origin: nix_app_center_core::Origin::Home,
            module: false,
            handle: format!("nix-env:{pname}"),
        });
    }
    let index: Vec<_> = nix_app_center_core::installed_index()
        .into_iter()
        .filter(|e| {
            matches!(
                e.origin,
                nix_app_center_core::Origin::Flatpak | nix_app_center_core::Origin::AppImage
            )
        })
        .collect();
    nix_app_center_core::find_installed(&index, attr, version, app_id).cloned()
}

/// The nixpkgs package of an add-on of `parent`: a search on its name,
/// preferring packages of the parent's set (gimpPlugins for gimp). Blocking.
fn addon_package(name: &str, parent: &str) -> Option<Package> {
    let found = nix_app_center_core::search(name);
    let of_parent =
        |p: &&Package| p.attr.to_lowercase().starts_with(parent) && p.attr.contains('.');
    found.iter().find(of_parent).or(found.first()).cloned()
}

/// The commands installing the package without Nix App Center.
fn by_hand_row(pkg: &Package) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(esc(&t("Install by Hand")))
        .subtitle(esc(&t("The lines to write yourself")))
        .activatable(true)
        .build();
    row.add_prefix(&gtk::Image::from_icon_name("utilities-terminal-symbolic"));
    row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    let pkg = pkg.clone();
    row.connect_activated(move |row| {
        let installable = nix_app_center_core::installable(&pkg);
        let attr = &pkg.attr;
        let list = crate::util::boxed_list();
        for (title, line) in [
            (
                t("NixOS Configuration"),
                format!("environment.systemPackages = [ pkgs.{attr} ];"),
            ),
            (
                t("Home Manager"),
                format!("home.packages = [ pkgs.{attr} ];"),
            ),
            (t("nix profile"), format!("nix profile add {installable}")),
            (t("Temporary Shell"), format!("nix shell {installable}")),
        ] {
            let r = adw::ActionRow::builder()
                .title(esc(&title))
                .subtitle(esc(&line))
                .subtitle_selectable(true)
                .build();
            r.add_css_class("property");
            let copy = gtk::Button::from_icon_name("edit-copy-symbolic");
            copy.add_css_class("flat");
            copy.set_valign(gtk::Align::Center);
            copy.set_tooltip_text(Some(&t("Copy")));
            copy.connect_clicked(move |_| crate::util::copy_to_clipboard(&line));
            r.add_suffix(&copy);
            list.append(&r);
        }
        present_dialog(&t("Install by Hand"), &list, 560, 420, row);
    });
    row
}

/// A NixOS Wiki link, appended once the wiki confirms the page exists.
fn wiki_row(list: &gtk::ListBox, meta: &AppMeta, pkg: &Package) {
    let title = meta_name(&Some(meta.clone()), &pkg.name).replace(' ', "_");
    let url = format!("https://wiki.nixos.org/wiki/{title}");
    let list = list.clone();
    gtk::glib::spawn_future_local(async move {
        let check = url.clone();
        let found = gtk::gio::spawn_blocking(move || nix_app_center_core::url_exists(&check))
            .await
            .unwrap_or(false);
        if found {
            list.append(&link_row(&t("NixOS _Wiki"), "help-link-symbolic", &url));
        }
    });
}

/// The origin as shown: nixpkgs, a flake input, or owner/repo of a flake
/// added in Preferences.
fn origin_name(source: Option<&str>) -> String {
    match source {
        None => "nixpkgs".into(),
        Some(s) => match s.split_once(':') {
            Some((_, rest)) => rest.split('/').take(2).collect::<Vec<_>>().join("/"),
            None => s.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_color_matches_gnome_rating_classes() {
        assert_eq!(age_color("18+"), "details-rating-18");
        assert_eq!(age_color("15"), "details-rating-15");
        assert_eq!(age_color("12"), "details-rating-12");
        assert_eq!(age_color("5"), "details-rating-5");
        assert_eq!(age_color("0"), "details-rating-0");
    }

    #[test]
    fn desc_display_truncates_on_word_boundary() {
        let long = "word ".repeat(200);
        let out = desc_display(&None, &long, false);
        assert!(out.ends_with('…'));
        assert!(out.chars().count() <= DESC_COLLAPSE_CHARS + 1);
        // Never cut in the middle of a word.
        assert!(out.trim_end_matches('…').ends_with("word"));
    }

    #[test]
    fn desc_display_expanded_returns_full_text() {
        let long = "word ".repeat(200);
        assert_eq!(desc_display(&None, &long, true), long);
    }

    #[test]
    fn desc_display_leaves_short_text_alone() {
        assert_eq!(desc_display(&None, "short", false), "short");
        assert_eq!(desc_display(&None, "", false), "No description.");
    }

    #[test]
    fn desc_needs_toggle_only_past_threshold() {
        assert!(!desc_needs_toggle(&None, &"a".repeat(DESC_COLLAPSE_CHARS)));
        assert!(desc_needs_toggle(
            &None,
            &"a".repeat(DESC_COLLAPSE_CHARS + 1)
        ));
    }

    /// Checks the page's widget tree. Needs a display: run with `--ignored`.
    #[test]
    #[ignore = "needs a GTK display"]
    fn widget_tree_matches_gnome_ui() {
        gtk::init().expect("gtk::init");

        let pkg = Package {
            attr: "hello".into(),
            name: "hello".into(),
            version: "2.12".into(),
            description: "Demo program".into(),
            source: None,
        };
        let ctrl = <DetailModel as relm4::Component>::builder().launch(pkg);
        let widgets = ctrl.widgets();

        // GNOME's wide header spacing.
        assert_eq!(widgets.header_box.spacing(), 24, "box_details_header");
        // `application_details`: summary ↔ description.
        assert_eq!(widgets.application_details.spacing(), 12);
        // The split button, centered.
        assert_eq!(widgets.box_install_remove.halign(), gtk::Align::Center);

        // Starts on the spinner page.
        let stack = &ctrl.model().stack;
        for name in ["spinner", "ready", "failed"] {
            assert!(
                stack.child_by_name(name).is_some(),
                "page \"{name}\" missing"
            );
        }
        assert_eq!(stack.visible_child_name().as_deref(), Some("spinner"));

        // No screenshot yet: fallback page.
        assert_eq!(
            ctrl.model()
                .carousel
                .widget()
                .visible_child_name()
                .as_deref(),
            Some("fallback")
        );

        // `box_details`: spacing 18, valign start, `.details-page` class.
        let body = widgets
            .scroller
            .child()
            .and_downcast::<gtk::Viewport>()
            .and_then(|v| v.child())
            .and_downcast::<gtk::Box>()
            .expect("body");
        assert!(body.has_css_class("details-page"));
        assert_eq!(body.spacing(), 18);
        assert_eq!(body.valign(), gtk::Align::Start);

        // Every section is clamped except the carousel.
        let mut clamps = 0;
        let mut child = body.first_child();
        while let Some(w) = child {
            if let Some(c) = w.downcast_ref::<adw::Clamp>() {
                assert_eq!(c.maximum_size(), CLAMP_MAX);
                assert_eq!(c.tightening_threshold(), CLAMP_TIGHTEN);
                assert_eq!(c.margin_start(), 12);
                assert_eq!(c.margin_end(), 12);
                clamps += 1;
            }
            child = w.next_sibling();
        }
        assert_eq!(clamps, 10, "10 clamped sections expected");
    }
}
