//! Storage tab: a pie chart of the store by category, the generations, the
//! apps by size, home folders, and the clean-ups. Refreshed at most once a
//! minute.

use std::time::{Duration, Instant};

use adw::prelude::*;
use nix_app_center_core::{Category, HomeDir, HomeKind, StorageReport};
use relm4::prelude::*;

use crate::i18n::t;
use crate::ui::{self, Kind, space, width};
use crate::util::{self, esc};

const RELOAD_AFTER: Duration = Duration::from_secs(60);
/// The color dot of a legend line.
const SWATCH: i32 = 14;

pub struct StorageModel {
    report: Option<Result<StorageReport, String>>,
    /// Home folders, measured separately.
    home: Option<Vec<HomeDir>>,
    /// Outcome of the last cache clean-up.
    status: Option<String>,
    loaded_at: Option<Instant>,
    loading: bool,
    /// The store deduplicates by itself: no button for it.
    optimised: bool,
    content: gtk::Box,
    home_slot: gtk::Box,
}

#[derive(Debug)]
pub enum StorageMsg {
    /// Tab entered.
    Reload,
    Refresh,
    Loaded(Result<StorageReport, String>),
    /// The last report, shown while a new one is measured.
    Cached(StorageReport),
    /// Runs clean-up steps in the build log dialog.
    Clean(Vec<Vec<String>>),
    Cleaned,
    HomeLoaded(Vec<HomeDir>),
    /// Deletes this cache folder, once confirmed.
    ClearCache(HomeDir),
    CacheCleared(Result<(), String>),
    /// Whether the store deduplicates by itself.
    Optimised(bool),
}

#[relm4::component(pub)]
impl SimpleComponent for StorageModel {
    type Init = ();
    type Input = StorageMsg;
    type Output = ();

    view! {
        #[root]
        gtk::ScrolledWindow {}
    }

    fn init(
        _: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let content = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(space::L)
            .build();
        let model = StorageModel {
            report: None,
            home: None,
            status: None,
            loaded_at: None,
            loading: false,
            optimised: true,
            content: content.clone(),
            home_slot: gtk::Box::new(gtk::Orientation::Vertical, 0),
        };
        let widgets = view_output!();
        ui::fill_page(&root, width::PAGE, &content);
        model.rebuild(&sender);
        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            StorageMsg::Reload => {
                if self.loaded_at.is_none_or(|at| at.elapsed() > RELOAD_AFTER) {
                    sender.input(StorageMsg::Refresh);
                }
            }
            StorageMsg::Refresh => {
                if self.loading {
                    return;
                }
                self.loading = true;
                self.rebuild(&sender);
                let s = sender.input_sender().clone();
                let first = self.report.is_none();
                std::thread::spawn(move || {
                    if let Some(last) = first
                        .then(nix_app_center_core::last_storage_report)
                        .flatten()
                    {
                        let _ = s.send(StorageMsg::Cached(last));
                    }
                    let optimised = nix_app_center_core::auto_optimise_on();
                    let _ = s.send(StorageMsg::Optimised(optimised));
                    let res = nix_app_center_core::storage_report().map_err(|e| e.to_string());
                    let _ = s.send(StorageMsg::Loaded(res));
                });
                let s = sender.input_sender().clone();
                std::thread::spawn(move || {
                    let _ = s.send(StorageMsg::HomeLoaded(nix_app_center_core::home_usage()));
                });
            }
            StorageMsg::HomeLoaded(dirs) => {
                self.home = Some(dirs);
                self.fill_home(&sender);
            }
            StorageMsg::ClearCache(dir) => {
                let s = sender.input_sender().clone();
                std::thread::spawn(move || {
                    let res = nix_app_center_core::clear_cache(&dir).map_err(|e| e.to_string());
                    let _ = s.send(StorageMsg::CacheCleared(res));
                });
            }
            StorageMsg::CacheCleared(res) => {
                self.status = Some(match res {
                    Ok(()) => t("Cache cleared."),
                    Err(e) => crate::util::failed(&e),
                });
                self.rebuild(&sender);
                let s = sender.input_sender().clone();
                std::thread::spawn(move || {
                    let _ = s.send(StorageMsg::HomeLoaded(nix_app_center_core::home_usage()));
                });
            }
            StorageMsg::Cached(last) => {
                if self.report.is_none() {
                    self.report = Some(Ok(last));
                    self.rebuild(&sender);
                }
            }
            StorageMsg::Loaded(res) => {
                self.loading = false;
                self.loaded_at = Some(Instant::now());
                if self.report.is_some() {
                    self.content.add_css_class("settled");
                }
                self.report = Some(res);
                self.rebuild(&sender);
            }
            StorageMsg::Clean(steps) => {
                let s = sender.input_sender().clone();
                crate::components::apply_dialog::present(
                    &self.content,
                    &t("Cleaning Up"),
                    steps,
                    move |_| {
                        let _ = s.send(StorageMsg::Cleaned);
                    },
                );
            }
            StorageMsg::Optimised(on) => self.optimised = on,
            StorageMsg::Cleaned => {
                self.loaded_at = None;
                sender.input(StorageMsg::Refresh);
            }
        }
    }
}

/// Color, title and explanation of each category.
fn category_info(c: Category) -> (&'static str, String, String) {
    match c {
        Category::System => (
            "#3584e4",
            t("System"),
            t("What your system configuration installs"),
        ),
        Category::User => (
            "#2ec27e",
            t("User"),
            t("Your user packages and Home Manager"),
        ),
        Category::Running => (
            "#ff7800",
            t("In Use"),
            t("Kept by programs running right now"),
        ),
        Category::OldGenerations => (
            "#9141ac",
            t("Old Generations"),
            t("Kept so you can roll back"),
        ),
        Category::Development => (
            "#f6d32d",
            t("Development"),
            t("Dev shells, build results, and build inputs Nix keeps"),
        ),
        Category::TriedApps => (
            "#33c7de",
            t("Tried Apps"),
            t("Apps you ran with Nix App Center"),
        ),
        Category::Garbage => ("#9a9996", t("Garbage"), t("Nothing uses it anymore")),
    }
}

/// Loading placeholder shaped like the page.
fn storage_skeleton() -> gtk::Box {
    let bar = |w: i32, h: i32| {
        let b = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        b.set_size_request(w, h);
        b.set_halign(gtk::Align::Start);
        b.add_css_class("skeleton");
        b
    };
    let page = gtk::Box::new(gtk::Orientation::Vertical, space::L);

    let head = gtk::Box::new(gtk::Orientation::Vertical, space::XS);
    head.append(&bar(140, 24));
    head.append(&bar(300, 14));
    page.append(&head);

    let disc = bar(200, 200);
    disc.add_css_class("round");
    disc.set_valign(gtk::Align::Center);
    let legend = gtk::Box::new(gtk::Orientation::Vertical, space::S);
    legend.set_hexpand(true);
    legend.set_valign(gtk::Align::Center);
    for w in [90, 70, 80, 100, 60, 75] {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, space::XS);
        let dot = bar(SWATCH, SWATCH);
        dot.add_css_class("round");
        line.append(&dot);
        line.append(&bar(w, 14));
        legend.append(&line);
    }
    let card = ui::card(gtk::Orientation::Horizontal, space::L);
    card.append(&disc);
    card.append(&legend);
    page.append(&card);

    for rows in [2, 1] {
        let sec = gtk::Box::new(gtk::Orientation::Vertical, space::S);
        sec.append(&bar(180, 24));
        sec.append(&ui::skeleton_list(rows));
        page.append(&sec);
    }
    page
}

fn rgb(hex: &str) -> (f64, f64, f64) {
    let c = |i: usize| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0)) / 255.0;
    (c(1), c(3), c(5))
}

fn size(bytes: u64) -> String {
    gtk::glib::format_size(bytes).to_string()
}

impl StorageModel {
    fn rebuild(&self, sender: &ComponentSender<Self>) {
        ui::clear(&self.content);
        let report = match (&self.report, self.loading) {
            (None, _) | (Some(Err(_)), true) => {
                self.content.append(&storage_skeleton());
                return;
            }
            (Some(Err(e)), false) => {
                self.content.append(&ui::dim_label(&util::failed(e)));
                return;
            }
            (Some(Ok(r)), _) => r,
        };
        if let Some(status) = &self.status {
            self.content.append(&ui::dim_label(status));
        }
        let sections = [
            overview(report, self.loading, sender),
            self.cleanups(report, sender),
        ];
        for (i, sec) in sections.iter().enumerate() {
            util::appear(sec, i * 2);
            self.content.append(sec);
        }
        self.content.append(&self.home_slot);
        self.fill_home(sender);
    }

    /// Fills the home section alone, so the rest keeps its animations.
    fn fill_home(&self, sender: &ComponentSender<Self>) {
        ui::clear(&self.home_slot);
        let (Some(dirs), Some(Ok(report))) = (&self.home, &self.report) else {
            return;
        };
        if dirs.is_empty() {
            return;
        }
        let sec = home_files(dirs, report, sender);
        util::appear(&sec, 0);
        self.home_slot.append(&sec);
    }

    fn cleanups(&self, r: &StorageReport, sender: &ComponentSender<Self>) -> gtk::Box {
        let of = |c: Category| {
            r.categories
                .iter()
                .find(|(k, _)| *k == c)
                .map_or(0, |x| x.1)
        };
        let list = ui::boxed_list();
        let unused = of(Category::Garbage) + of(Category::TriedApps);
        let garbage = adw::ActionRow::builder()
            .title(t("Empty Garbage"))
            .subtitle(esc(&if unused == 0 {
                t("Nothing to delete right now.")
            } else {
                t("{} that nothing uses anymore. Safe to delete.").replace("{}", &size(unused))
            }))
            .build();
        garbage.set_tooltip_text(Some(&t(
            "Runs the Nix garbage collector: deletes store paths nothing uses.",
        )));
        let clean = button(&t("_Clean"), false, {
            let s = sender.input_sender().clone();
            move || {
                let _ = s.send(StorageMsg::Clean(vec![vec![
                    "nix-store".into(),
                    "--gc".into(),
                ]]));
            }
        });
        clean.set_visible(unused > 0);
        garbage.add_suffix(&clean);
        list.append(&garbage);

        let old = adw::ActionRow::builder()
            .title(t("Delete Old Generations"))
            .subtitle(esc(&t("About {}, and you can no longer roll back to them. The boot menu follows at the next rebuild.").replace("{}", &size(of(Category::OldGenerations)))))
            .build();
        old.set_tooltip_text(Some(&t(
            "Deletes the old generations: you can no longer boot or roll back to them.",
        )));
        let history = ui::row_button(&t("_History"), Kind::Flat);
        history.set_tooltip_text(Some(&t("See the generations in History")));
        history.set_action_name(Some("app.show-tab"));
        history.set_action_target_value(Some(&"history".to_variant()));
        old.add_suffix(&history);
        old.add_suffix(&button(&t("_Delete…"), true, {
            let s = sender.input_sender().clone();
            let parent = self.content.clone();
            move || confirm_delete_generations(&parent, s.clone())
        }));
        list.append(&old);

        if !self.optimised {
            let dedupe = adw::ActionRow::builder()
                .title(t("Deduplicate Files"))
                .subtitle(t("Replaces identical files in the store with links to a single copy. Can take a long time on a big store."))
                .build();
            dedupe.add_suffix(&button(&t("De_duplicate"), false, {
                let s = sender.input_sender().clone();
                move || {
                    let _ = s.send(StorageMsg::Clean(vec![
                        nix_app_center_core::optimise_command(),
                    ]));
                }
            }));
            list.append(&dedupe);
        }
        ui::section(&t("Free Up Space"), None, None, &list)
    }
}

/// What keeps an app in the store, and the chain from the system to it.
/// Finds what keeps `paths` in the store, then explains it.
pub(crate) fn explain(parent: &impl IsA<gtk::Widget>, name: String, paths: Vec<String>) {
    let parent = parent.clone().upcast::<gtk::Widget>();
    gtk::glib::spawn_future_local(async move {
        let found = gtk::gio::spawn_blocking(move || {
            paths
                .first()
                .map(|p| nix_app_center_core::why(p))
                .unwrap_or_default()
        })
        .await;
        if let Ok((keepers, chain)) = found {
            why_dialog(&parent, &name, &keepers, &chain);
        }
    });
}

fn why_dialog(
    parent: &gtk::Widget,
    name: &str,
    keepers: &[nix_app_center_core::Keeper],
    chain: &[String],
) {
    use nix_app_center_core::Keeper;
    // "(3, 5)" for a few, "(38 to 64)" for many.
    let numbers = |n: &[u32]| match n {
        [first, _, _, _, ..] => t(" ({first} to {last})")
            .replace("{first}", &first.to_string())
            .replace("{last}", &n[n.len() - 1].to_string()),
        _ => format!(
            " ({})",
            n.iter()
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    let mut lines: Vec<String> = keepers
        .iter()
        .map(|k| match k {
            Keeper::System(n) => {
                util::plural(
                    "{} system generation",
                    "{} system generations",
                    n.len() as i64,
                ) + &numbers(n)
            }
            Keeper::HomeManager(n) => {
                util::plural(
                    "{} Home Manager generation",
                    "{} Home Manager generations",
                    n.len() as i64,
                ) + &numbers(n)
            }
            Keeper::CurrentSystem => t("The system running now"),
            Keeper::BootedSystem => t("The system the computer started with"),
            Keeper::CurrentHome => t("Your Home Manager setup"),
            Keeper::UserProfile => t("Your user profile"),
            Keeper::Running => t("A program running now"),
            Keeper::Other(link) => link.clone(),
        })
        .map(|l| format!("• {l}"))
        .collect();
    if lines.is_empty() {
        lines.push(t("Nothing keeps it anymore: the next clean-up deletes it."));
    } else {
        lines.insert(0, t("Kept by:"));
    }
    if chain.len() > 1 {
        lines.push(String::new());
        lines.push(t("Used by the running system through:"));
        lines.push(chain.join(" → "));
    }
    let dialog = adw::AlertDialog::new(
        Some(&t("Why Is {} Here?").replace("{}", name)),
        Some(&lines.join("\n")),
    );
    dialog.add_response("close", &t("_Close"));
    dialog.present(Some(parent));
}

/// Totals, the pie chart and its legend.
fn overview(
    r: &StorageReport,
    measuring: bool,
    sender: &ComponentSender<StorageModel>,
) -> gtk::Box {
    let slices: Vec<(Category, u64)> = r
        .categories
        .iter()
        .copied()
        .filter(|(_, s)| *s > 0)
        .collect();
    let total: u64 = slices.iter().map(|s| s.1).sum();

    let pie = gtk::DrawingArea::new();
    pie.set_content_width(200);
    pie.set_content_height(200);
    pie.set_valign(gtk::Align::Center);
    let parts = slices.clone();
    // Share of the circle drawn, swept once per session.
    static SWEPT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let swept = SWEPT.load(std::sync::atomic::Ordering::Relaxed);
    let progress = std::rc::Rc::new(std::cell::Cell::new(if swept { 1.0 } else { 0.0 }));
    let drawn = progress.clone();
    pie.set_draw_func(move |_, cr, w, h| {
        let (cx, cy) = (f64::from(w) / 2.0, f64::from(h) / 2.0);
        let radius = cx.min(cy) - 2.0;
        let mut angle = -std::f64::consts::FRAC_PI_2;
        for (cat, bytes) in &parts {
            let sweep = *bytes as f64 / total.max(1) as f64 * std::f64::consts::TAU * drawn.get();
            let (r, g, b) = rgb(category_info(*cat).0);
            cr.set_source_rgb(r, g, b);
            cr.move_to(cx, cy);
            cr.arc(cx, cy, radius, angle, angle + sweep);
            cr.close_path();
            let _ = cr.fill();
            angle += sweep;
        }
        cr.set_operator(gtk::cairo::Operator::Clear);
        cr.arc(cx, cy, radius * 0.55, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();
    });

    let target = adw::CallbackAnimationTarget::new({
        let (pie, progress) = (pie.clone(), progress.clone());
        move |v| {
            progress.set(v);
            pie.queue_draw();
        }
    });
    let sweep = adw::TimedAnimation::new(&pie, 0.0, 1.0, 600, target);
    sweep.set_easing(adw::Easing::EaseOutCubic);
    // Unmapped widgets skip animations.
    pie.connect_map(move |_| {
        if !SWEPT.swap(true, std::sync::atomic::Ordering::Relaxed) {
            sweep.play();
        }
    });

    let legend = gtk::Box::new(gtk::Orientation::Vertical, space::XS);
    legend.set_hexpand(true);
    legend.set_valign(gtk::Align::Center);
    for (i, (cat, bytes)) in slices.iter().enumerate() {
        let (color, title, desc) = category_info(*cat);
        let swatch = gtk::DrawingArea::new();
        swatch.set_content_width(SWATCH);
        swatch.set_content_height(SWATCH);
        swatch.set_valign(gtk::Align::Center);
        let (r, g, b) = rgb(color);
        swatch.set_draw_func(move |_, cr, w, h| {
            cr.set_source_rgb(r, g, b);
            cr.arc(
                f64::from(w) / 2.0,
                f64::from(h) / 2.0,
                f64::from(w.min(h)) / 2.0,
                0.0,
                std::f64::consts::TAU,
            );
            let _ = cr.fill();
        });
        let name = ui::heading(&title);
        let amount = gtk::Label::new(Some(&format!(
            "{} ({:.0} %)",
            size(*bytes),
            *bytes as f64 * 100.0 / total.max(1) as f64
        )));
        amount.add_css_class("dim-label");
        amount.add_css_class("numeric");
        amount.set_hexpand(true);
        amount.set_xalign(1.0);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, space::XS);
        top.append(&swatch);
        top.append(&name);
        top.append(&amount);
        let d = ui::dim_label(&desc);
        d.add_css_class("caption");
        d.set_margin_start(SWATCH + space::XS);
        let entry = gtk::Box::new(gtk::Orientation::Vertical, 0);
        entry.append(&top);
        entry.append(&d);
        util::appear(&entry, i + 2);
        legend.append(&entry);
    }

    let chart = ui::card(gtk::Orientation::Horizontal, space::L);
    chart.append(&pie);
    chart.append(&legend);

    let summary = t("{store} in {paths} store paths, before hard link sharing. The disk has {free} free of {disk}.")
        .replace("{store}", &size(r.store_size))
        .replace("{paths}", &r.store_paths.to_string())
        .replace("{free}", &size(r.disk_free))
        .replace("{disk}", &size(r.disk_size));
    let refresh = ui::icon_label("view-refresh-symbolic", &t("Measure Again"));
    if measuring {
        // The sizes shown are the last measured ones.
        let busy = gtk::Box::new(gtk::Orientation::Horizontal, space::XS);
        busy.append(&adw::Spinner::new());
        busy.append(&gtk::Label::new(Some(&t("Measure Again"))));
        refresh.set_child(Some(&busy));
        refresh.set_sensitive(false);
    }
    refresh.connect_clicked({
        let s = sender.input_sender().clone();
        move |_| {
            let _ = s.send(StorageMsg::Refresh);
        }
    });
    ui::section(&t("Nix Store"), Some(&summary), Some(&refresh), &chart)
}

/// The biggest home folders; caches can be cleared.
fn home_files(
    dirs: &[HomeDir],
    report: &StorageReport,
    sender: &ComponentSender<StorageModel>,
) -> gtk::Box {
    let list = ui::boxed_list();
    let total: u64 = dirs.iter().map(|d| d.size).sum();
    for d in dirs.iter().take(15) {
        let (kind, icon) = match d.kind {
            HomeKind::Cache => (t("Cache"), "edit-clear-all-symbolic"),
            HomeKind::Data => (t("Data"), "folder-symbolic"),
            HomeKind::Config => (t("Settings"), "emblem-system-symbolic"),
        };
        let owner = report
            .apps
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(&d.name))
            .map(|a| format!(", {}", t("used by {}").replace("{}", &a.name)))
            .unwrap_or_default();
        let row = adw::ActionRow::builder()
            .title(esc(&d.name))
            .subtitle(esc(&format!("{kind}, {}{owner}", size(d.size))))
            .tooltip_text(d.path.display().to_string())
            .build();
        row.add_prefix(&gtk::Image::from_icon_name(icon));
        if d.kind == HomeKind::Cache {
            let dir = d.clone();
            let s = sender.input_sender().clone();
            let parent = list.clone();
            row.add_suffix(&button(&t("Clear…"), false, move || {
                confirm_clear(&parent, dir.clone(), s.clone())
            }));
        }
        list.append(&row);
    }
    ui::section(
        &t("Your Files"),
        Some(&t("Folders apps keep in your home: {} in all. A cache is rebuilt when needed; data and settings are yours, Nix App Center never deletes them.").replace("{}", &size(total))),
        None,
        &list,
    )
}

fn confirm_clear(parent: &gtk::ListBox, dir: HomeDir, s: relm4::Sender<StorageMsg>) {
    let dialog = adw::AlertDialog::new(
        Some(&t("Clear the “{}” Cache?").replace("{}", &dir.name)),
        Some(
            &t("This frees {}. The app rebuilds what it needs; close it first if it is running.")
                .replace("{}", &size(dir.size)),
        ),
    );
    dialog.add_response("cancel", &t("_Cancel"));
    dialog.add_response("clear", &t("C_lear"));
    dialog.set_response_appearance("clear", adw::ResponseAppearance::Destructive);
    dialog.connect_response(None, move |_, r| {
        if r == "clear" {
            let _ = s.send(StorageMsg::ClearCache(dir.clone()));
        }
    });
    dialog.present(Some(parent));
}

fn confirm_delete_generations(parent: &gtk::Box, s: relm4::Sender<StorageMsg>) {
    let dialog = adw::AlertDialog::new(
        Some(&t("Delete Old Generations?")),
        Some(&t(
            "You will not be able to roll back to them. The current system and your current user setup stay.",
        )),
    );
    dialog.add_response("cancel", &t("_Cancel"));
    dialog.add_response("delete", &t("_Delete"));
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.connect_response(None, move |_, response| {
        if response == "delete" {
            // Root only reaches its own and the system's profiles; the
            // user step deletes generations only, root then collects once.
            let _ = s.send(StorageMsg::Clean(vec![
                vec![
                    "sh".into(),
                    "-c".into(),
                    r#"for p in "${XDG_STATE_HOME:-$HOME/.local/state}"/nix/profiles/* /nix/var/nix/profiles/per-user/"$USER"/*; do case "$p" in *-link) continue ;; esac; [ -e "$p" ] || continue; nix-env -p "$p" --delete-generations old || exit 1; done"#.into(),
                ],
                vec![
                    "sudo".into(),
                    "nix-collect-garbage".into(),
                    "--delete-old".into(),
                ],
            ]));
        }
    });
    dialog.present(Some(parent));
}

fn button(label: &str, destructive: bool, on_click: impl Fn() + 'static) -> gtk::Button {
    let kind = if destructive {
        Kind::Destructive
    } else {
        Kind::Plain
    };
    let b = ui::row_button(label, kind);
    b.connect_clicked(move |_| on_click());
    crate::components::apply_dialog::guard(&b);
    b
}
