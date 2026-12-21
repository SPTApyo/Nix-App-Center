//! Development gallery (`dev-gallery` feature): the parts of the design
//! system, real searches and details pages for every kind of app, and the
//! home page.

use adw::prelude::*;
use nix_app_center_core::Package;
use relm4::prelude::*;

use crate::ui::{self, Kind, Notice, Tone, icon, space, width};
use crate::views::home::{HomeModel, HomeOutput};

/// (label, query, what to check).
const SEARCH_SCENARIOS: &[(&str, &str, &str)] = &[
    (
        "App with icon + rating",
        "firefox",
        "“Applications” section, icon, stars, clickable",
    ),
    (
        "Recognized / unrecognized mix",
        "editor",
        "“Applications” (with icons) AND “Other Packages”",
    ),
    (
        "Package set filter",
        "aeson",
        "A “haskellPackages” dropdown shows up",
    ),
    (
        "Provides a command",
        "rg",
        "“Provides the rg command” section (nix-locate)",
    ),
    ("No results", "zzqxnonexistent", "“No Results” page"),
];

/// (label, attr, what to check).
const DETAIL_SCENARIOS: &[(&str, &str, &str)] = &[
    (
        "Full listing",
        "steam",
        "Screenshots; Add-ons = NON clickable grid; Other apps = CLICKABLE grid; age tile; proprietary license",
    ),
    (
        "Free software + reviews",
        "firefox",
        "“Free Software” tile; review histogram; version history",
    ),
    (
        "Plain runnable Nix",
        "ripgrep",
        "Little metadata; Run button; no screenshots",
    ),
    (
        "Keep-only / no metadata",
        "zlib",
        "No mainProgram; “No metadata” card",
    ),
    // python27 is marked insecure.
    (
        "Vulnerable (insecure)",
        "python27",
        "Red “Vulnerable” tile + problems banner",
    ),
];

pub struct GalleryModel {
    _home: Controller<HomeModel>,
}

#[derive(Debug)]
pub enum GalleryMsg {
    /// A tile of the embedded home, for the parent.
    Open(Package),
    /// A category card of the embedded home, for the parent.
    Category(&'static [&'static str], &'static str),
}

#[derive(Debug)]
pub enum GalleryOutput {
    /// Runs a real prefilled search (AppMsg::Search).
    Search(String),
    /// Opens the real details page of an attr (AppMsg::OpenDetail).
    OpenDetail(Package),
    /// Opens a category page (AppMsg::OpenCategory) from the embedded home.
    Category(&'static [&'static str], &'static str),
}

#[relm4::component(pub)]
impl SimpleComponent for GalleryModel {
    type Init = ();
    type Input = GalleryMsg;
    type Output = GalleryOutput;

    view! {
        #[root]
        gtk::ScrolledWindow {
            set_vexpand: true,
            set_hscrollbar_policy: gtk::PolicyType::Never,
        }
    }

    fn init(
        _: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let home = HomeModel::builder()
            .launch(())
            .forward(sender.input_sender(), |o| match o {
                HomeOutput::Open(p) => GalleryMsg::Open(p),
                HomeOutput::Category(c, l) => GalleryMsg::Category(c, l),
            });

        let content = build_index(&sender, home.widget());

        ui::fill_page(&root, width::TILES, &content);

        let model = GalleryModel { _home: home };
        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            GalleryMsg::Open(p) => {
                let _ = sender.output(GalleryOutput::OpenDetail(p));
            }
            GalleryMsg::Category(c, l) => {
                let _ = sender.output(GalleryOutput::Category(c, l));
            }
        }
    }
}

/// Every part of the design system, side by side.
fn components() -> gtk::Box {
    let flow = |widgets: Vec<gtk::Widget>| {
        let flow = ui::mini_grid();
        flow.set_max_children_per_line(8);
        for w in &widgets {
            flow.append(w);
        }
        flow
    };
    let page = gtk::Box::new(gtk::Orientation::Vertical, space::S);

    let kinds = [
        ("_Suggested", Kind::Suggested),
        ("_Plain", Kind::Plain),
        ("_Flat", Kind::Flat),
        ("_Destructive", Kind::Destructive),
    ];
    let mut buttons: Vec<gtk::Widget> = Vec::new();
    buttons.extend(
        kinds
            .iter()
            .map(|(l, k)| ui::action(l, *k).upcast::<gtk::Widget>()),
    );
    buttons.extend(
        kinds
            .iter()
            .map(|(l, k)| ui::row_button(l, *k).upcast::<gtk::Widget>()),
    );
    buttons.push(ui::icon_label("view-refresh-symbolic", "_Check Again").upcast());
    buttons.push(ui::icon_button("user-trash-symbolic", "Remove").upcast());
    page.append(&ui::heading("Buttons"));
    page.append(&flow(buttons));

    let mut badges: Vec<gtk::Widget> = [Tone::Neutral, Tone::Accent, Tone::Success, Tone::Warning]
        .iter()
        .map(|tone| ui::badge("Badge", *tone).upcast())
        .collect();
    badges.push(ui::stars(3.5, icon::SYMBOL).upcast());
    page.append(&ui::heading("Badges and Stars"));
    page.append(&flow(badges));

    let icons: Vec<gtk::Widget> = [icon::ROW, icon::TILE, icon::BANNER, icon::HERO]
        .iter()
        .map(|px| {
            ui::AppIcon::new(&Package::from_attr("gimp"), *px)
                .widget()
                .clone()
                .upcast()
        })
        .collect();
    page.append(&ui::heading("App Icons"));
    page.append(&flow(icons));

    page.append(&ui::heading("Cards"));
    let glyph = gtk::Image::from_icon_name("computer-symbolic");
    glyph.set_pixel_size(icon::ROW);
    page.append(&ui::mini_card(&glyph, "Mini Card", "1.0 → 1.1", "success"));
    let action = ui::action("_Fix It", Kind::Plain);
    page.append(&ui::notice(Notice::Info, "Notice", "What to know.", None));
    page.append(&ui::notice(
        Notice::Warning,
        "Warning",
        "What is wrong, and how to fix it.",
        Some(&action),
    ));
    page.append(&ui::code_block(
        "environment.systemPackages = [ pkgs.gimp ];",
    ));

    page.append(&ui::heading("Loading"));
    page.append(&ui::skeleton_list(2));

    ui::section("Components", Some("docs/design-system.md"), None, &page)
}

/// The gallery: search, details and home sections.
fn build_index(
    sender: &ComponentSender<GalleryModel>,
    home_widget: &gtk::ScrolledWindow,
) -> gtk::Box {
    let content = gtk::Box::new(gtk::Orientation::Vertical, space::L);

    content.append(&components());

    content.append(&ui::section_title("Search"));
    let search_list = ui::boxed_list();
    for (label, query, expected) in SEARCH_SCENARIOS {
        let row = scenario_row(label, expected);
        let s = sender.clone();
        let q = query.to_string();
        row.connect_activated(move |_| {
            let _ = s.output(GalleryOutput::Search(q.clone()));
        });
        search_list.append(&row);
    }
    content.append(&search_list);

    content.append(&ui::section_title("Details"));
    let detail_list = ui::boxed_list();
    for (label, attr, expected) in DETAIL_SCENARIOS {
        let row = scenario_row(label, expected);
        let s = sender.clone();
        let attr = attr.to_string();
        row.connect_activated(move |_| {
            let _ = s.output(GalleryOutput::OpenDetail(Package::from_attr(attr.clone())));
        });
        detail_list.append(&row);
    }
    content.append(&detail_list);

    content.append(&ui::section_title("Dialogs"));
    let dialog_list = ui::boxed_list();
    let row = scenario_row(
        "Binary cache consent",
        "Names the flake, its server and key; Use Cache is suggested",
    );
    row.connect_activated(|row| {
        let cache = nix_app_center_core::Cache {
            url: "https://nix-gaming.cachix.org".into(),
            keys: vec![
                "nix-gaming.cachix.org-1:nbjlureqMbRAxR1gJ/f3hxemL9svXaZF/Ees8vCUUs4=".into(),
            ],
        };
        crate::components::cache_dialog::present(row, "fufexan/nix-gaming", cache, |_| {});
    });
    dialog_list.append(&row);
    content.append(&dialog_list);

    content.append(&ui::section_title("Apply"));
    let apply_list = ui::boxed_list();
    let row = scenario_row(
        "Review before applying",
        "Summary, kernel and every-user banners, kept apps first, sizes; nothing runs",
    );
    row.connect_activated(|row| {
        let set = nix_app_center_core::ChangeSet {
            changes: nix_app_center_core::parse_changes(
                "firefox: 131.0 → 132.0, 5.2 MiB\nsteam: ∅ → 1.0.0.85, 3.1 MiB\n\
                 vlc: 3.0.21 → ∅, -45.0 MiB\nglibc: 2.40-36 → 2.40-66, 1.0 MiB\n\
                 libfoo: -12.0 KiB\nlinux: 6.12.1 → 6.12.4, 2.0 MiB\n",
            ),
            reboot: true,
            system: true,
        };
        crate::components::apply_dialog::present_review(row, &set);
    });
    apply_list.append(&row);
    let row = scenario_row(
        "Failed build: removed options and a required file",
        "Each failed NixOS check with its file and hint; the missing file offered",
    );
    row.connect_activated(|row| {
        let log = "error:\n       Failed assertions:\n       - The option definition `services.scx' in `/nix/store/x-source/modules/kernel.nix' no longer has any effect; please remove it.\n       Please migrate to services.scx-loader instead.\n\n       - The option definition `boot.initrd.verbose' in `/nix/store/x-source/modules/initrd.nix' no longer has any effect; please remove it.\n       Scripted stage 1 has been removed.\nUnfortunately, we cannot download file CiscoPacketTracer_900_Ubuntu_64bit.deb automatically.\nPlease go to https://www.netacad.com/resources/lab-downloads to download it yourself\n  nix-store --add-fixed sha256 CiscoPacketTracer_900_Ubuntu_64bit.deb";
        let step = ["sh", "-c", "printf '%s\\n' \"$0\" >&2; exit 1", log].map(String::from);
        crate::components::apply_dialog::present(
            row,
            "Switching to NixOS 26.11",
            vec![step.to_vec()],
            |_| {},
        );
    });
    apply_list.append(&row);
    content.append(&apply_list);

    content.append(&ui::section_title("Updates"));
    let updates_list = ui::boxed_list();
    let row = scenario_row(
        "Switch to the next NixOS release",
        "flake.nix diff, stateVersion warning, release notes link; Switch does nothing here",
    );
    row.connect_activated(|row| {
        let original = "nixpkgs.url = \"github:NixOS/nixpkgs/nixos-26.05\";\nhome-manager.url = \"github:nix-community/home-manager/release-26.05\";\n";
        let plan = nix_app_center_core::ReleasePlan {
            release: "26.11".into(),
            edit: Some(nix_app_center_core::ReleaseEdit {
                file: "/etc/nixos/flake.nix".into(),
                original: original.into(),
                patched: original.replace("26.05", "26.11"),
                lock: Vec::new(),
            }),
            diff: "nixpkgs.url: nixos-26.05 → nixos-26.11\nhome-manager.url: release-26.05 → release-26.11\n".into(),
            steps: Vec::new(),
        };
        crate::views::updates::release_dialog(row, plan, |_| {});
    });
    updates_list.append(&row);
    content.append(&updates_list);

    content.append(&ui::section_title("Home"));
    let note =
        ui::dim_label("Icon states to check: loading (shimmer), colored fallback, real icon.");
    content.append(&note);
    // Fixed height: avoids two nested scrollers.
    home_widget.set_vexpand(false);
    home_widget.set_height_request(700);
    content.append(home_widget);

    content
}

/// A scenario: its label and what to check.
fn scenario_row(label: &str, expected: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(label)
        .subtitle(expected)
        .activatable(true)
        .build();
    row.set_subtitle_lines(0); // do not truncate the expected behavior
    row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    row
}
