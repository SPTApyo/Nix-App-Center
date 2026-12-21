//! The window: header, tabs, search, and navigation to category and
//! details pages.

use adw::prelude::*;
use nix_app_center_core::Package;
use relm4::prelude::*;

use crate::components::{AppList, AppListInput};
use crate::i18n::t;
use crate::ui::{self, space, Kind};
use crate::util::AppItem;
use crate::views::home::{HomeMsg, HomeOutput};
use crate::views::installed::InstalledMsg;
use crate::views::storage::StorageMsg;
use crate::views::updates::{UpdatesMsg, UpdatesOutput};
use crate::views::{
    CategoryModel, DetailModel, HomeModel, InstalledModel, StorageModel, UpdatesModel,
};

/// App stylesheet.
const APP_CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/style.css"));

pub struct AppModel {
    // Controllers kept alive with their widgets.
    _home: Controller<HomeModel>,
    results: Controller<AppList>,
    _installed: Controller<InstalledModel>,
    _updates: Controller<UpdatesModel>,
    _storage: Controller<StorageModel>,
    #[cfg(feature = "dev-gallery")]
    _gallery: Controller<crate::views::gallery::GalleryModel>,
    stack: gtk::Stack,          // home / results (Explore tab)
    view_stack: adw::ViewStack, // Explore / Installed / Updates
    /// The count of pending updates beside Updates in the sidebar.
    updates_count: gtk::Label,
    nav: adw::NavigationView, // "main" root + pushed pages
    search_entry: gtk::SearchEntry,
    /// The query whose results show; older answers are dropped.
    query: String,
    details: Vec<Controller<DetailModel>>,
    categories: Vec<Controller<CategoryModel>>,
}

#[derive(Debug)]
pub enum AppMsg {
    Search(String),
    SearchDone(String, Vec<nix_app_center_core::SearchResult>),
    LocateDone(String, Vec<Package>),
    OptionsDone(String, Vec<nix_app_center_core::NixOption>),
    FileTypesDone(String, Vec<Package>),
    Home(HomeOutput),
    OpenCategory(&'static [&'static str], &'static str),
    OpenDetail(Package),
    /// A page was popped: release its controller.
    PagePopped,
    GoHome,
    Updates(UpdatesOutput),
    /// Opens a top-level tab by its name.
    ShowTab(String),
}

#[relm4::component(pub)]
impl SimpleComponent for AppModel {
    type Init = ();
    type Input = AppMsg;
    type Output = ();

    view! {
        adw::ApplicationWindow {
            set_title: Some("Nix App Center"),
            set_default_width: 1200,
            set_default_height: 720,
        }
    }

    fn init(
        _: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        nix_app_center_core::init_appstream_db();

        let css = gtk::CssProvider::new();
        css.load_from_data(&(crate::ui::tokens::css() + APP_CSS));
        gtk::style_context_add_provider_for_display(
            &gtk::gdk::Display::default().unwrap(),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        follow_dark_mode(css);

        // Bundled icons: installed next to bin, or the source tree.
        if let Some(display) = gtk::gdk::Display::default() {
            let theme = gtk::IconTheme::for_display(&display);
            if let Some(out) = std::env::current_exe()
                .ok()
                .and_then(|exe| Some(exe.parent()?.parent()?.to_path_buf()))
            {
                theme.add_search_path(out.join("share/nix-app-center/icons"));
            }
            theme.add_search_path(concat!(env!("CARGO_MANIFEST_DIR"), "/data/icons"));
        }
        gtk::Window::set_default_icon_name("io.github.sptapyo.NixAppCenter");

        let home = HomeModel::builder()
            .launch(())
            .forward(sender.input_sender(), AppMsg::Home);
        let results = AppList::builder()
            .launch(())
            .forward(sender.input_sender(), AppMsg::OpenDetail);
        let installed = InstalledModel::builder()
            .launch(())
            .forward(sender.input_sender(), AppMsg::OpenDetail);
        let updates = UpdatesModel::builder()
            .launch(())
            .forward(sender.input_sender(), AppMsg::Updates);
        let storage = StorageModel::builder().launch(()).detach();

        #[cfg(feature = "dev-gallery")]
        let gallery = crate::views::gallery::GalleryModel::builder()
            .launch(())
            .forward(sender.input_sender(), |out| match out {
                crate::views::gallery::GalleryOutput::Search(q) => AppMsg::Search(q),
                crate::views::gallery::GalleryOutput::OpenDetail(p) => AppMsg::OpenDetail(p),
                crate::views::gallery::GalleryOutput::Category(c, l) => AppMsg::OpenCategory(c, l),
            });

        let view_stack = adw::ViewStack::new();
        let header = adw::HeaderBar::new();

        let menu = gtk::gio::Menu::new();
        menu.append(Some(&t("_Welcome Tour")), Some("win.welcome"));
        menu.append(Some(&t("_Keyboard Shortcuts")), Some("win.shortcuts"));
        menu.append(Some(&t("_Preferences")), Some("win.preferences"));
        menu.append(Some(&t("_About Nix App Center")), Some("win.about"));
        let menu_btn = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .menu_model(&menu)
            .primary(true)
            .tooltip_text(t("Main Menu"))
            .build();
        // Apply sits at the foot of the sidebar, on every page.
        let apply = ui::action(&t("_Apply Changes"), Kind::Suggested);
        apply.set_tooltip_text(Some(&t(
            "Your configuration changed: rebuild it to install or remove the apps.",
        )));
        apply.set_visible(nix_app_center_core::apply_pending());
        apply.set_margin_start(space::S);
        apply.set_margin_end(space::S);
        apply.set_margin_bottom(space::S);
        apply.connect_clicked(crate::components::apply_dialog::apply_now);
        crate::components::apply_dialog::guard(&apply);
        gtk::glib::timeout_add_seconds_local(2, {
            let apply = apply.clone();
            move || {
                let pending = nix_app_center_core::apply_pending();
                let show = pending && !crate::components::apply_dialog::is_running();
                if show && !apply.is_visible() {
                    apply.set_tooltip_text(Some(&pending_text()));
                }
                apply.set_visible(show);
                gtk::glib::ControlFlow::Continue
            }
        });
        let progress = crate::components::apply_dialog::indicator();
        progress.set_margin_start(space::XS);
        progress.set_margin_end(space::XS);
        progress.set_margin_bottom(space::XS);
        let prefs = gtk::gio::SimpleAction::new("preferences", None);
        prefs.connect_activate({
            let win = root.clone();
            move |_, _| crate::views::preferences::present(&win)
        });
        root.add_action(&prefs);
        let system = gtk::gio::SimpleAction::new("system-settings", None);
        system.connect_activate({
            let win = root.clone();
            move |_, _| crate::views::system_settings::present(&win)
        });
        root.add_action(&system);
        let welcome = gtk::gio::SimpleAction::new("welcome", None);
        welcome.connect_activate({
            let win = root.clone();
            move |_, _| crate::components::welcome::present(&win)
        });
        root.add_action(&welcome);
        let about = gtk::gio::SimpleAction::new("about", None);
        about.connect_activate({
            let win = root.clone();
            move |_, _| about_dialog().present(Some(&win))
        });
        root.add_action(&about);
        let app = relm4::main_application();
        app.set_accels_for_action("win.preferences", &["<Control>comma"]);
        let show_tab = gtk::gio::SimpleAction::new("show-tab", Some(gtk::glib::VariantTy::STRING));
        show_tab.connect_activate({
            let sender = sender.clone();
            move |_, tab| {
                if let Some(tab) = tab.and_then(|v| v.str()) {
                    sender.input(AppMsg::ShowTab(tab.to_string()));
                }
            }
        });
        app.add_action(&show_tab);
        let show_task = gtk::gio::SimpleAction::new("show-task", None);
        show_task.connect_activate({
            let win = root.clone();
            move |_, _| {
                win.present();
                crate::components::apply_dialog::show_last();
            }
        });
        app.add_action(&show_task);
        for (i, tab) in ["explorer", "installed", "updates", "history", "storage"]
            .iter()
            .enumerate()
        {
            let accel = format!("<Control>{}", i + 1);
            app.set_accels_for_action(&format!("app.show-tab::{tab}"), &[accel.as_str()]);
        }
        let shortcuts = gtk::gio::SimpleAction::new("shortcuts", None);
        shortcuts.connect_activate({
            let win = root.clone();
            move |_, _| shortcuts_dialog().present(Some(&win))
        });
        root.add_action(&shortcuts);
        app.set_accels_for_action("win.shortcuts", &["<Control>question"]);

        let page_title = adw::WindowTitle::new("", "");
        header.set_title_widget(Some(&page_title));

        // One search field, at the top of the sidebar on every page.
        let search_entry = gtk::SearchEntry::builder()
            .placeholder_text(t("Search"))
            .tooltip_text(t("Search apps, or a command like ffmpeg"))
            .search_delay(250)
            .margin_start(space::S)
            .margin_end(space::S)
            .margin_bottom(space::XS)
            .build();
        // Type-to-search from anywhere in the window.
        search_entry.set_key_capture_widget(Some(&root));
        app.set_accels_for_action("win.search", &["<Control>f"]);
        let quit = gtk::gio::SimpleAction::new("quit", None);
        quit.connect_activate({
            let win = root.clone();
            move |_, _| win.close()
        });
        root.add_action(&quit);
        app.set_accels_for_action("win.quit", &["<Control>q"]);

        // Results follow the typing; an empty field goes home.
        search_entry.connect_search_changed({
            let sender = sender.clone();
            move |e| {
                let q = e.text().trim().to_string();
                if q.is_empty() {
                    sender.input(AppMsg::GoHome);
                } else if q.chars().count() >= 2 {
                    sender.input(AppMsg::Search(q));
                }
            }
        });
        search_entry.connect_stop_search(|e| e.set_text(""));

        let stack = gtk::Stack::builder()
            .transition_type(gtk::StackTransitionType::Crossfade)
            .transition_duration(150)
            .build();
        stack.add_named(home.widget(), Some("home"));
        stack.add_named(results.widget(), Some("results"));
        stack.set_visible_child_name("home");
        // Explore, with the configuration panel on its right.
        let explore = adw::OverlaySplitView::builder()
            .sidebar_position(gtk::PackType::End)
            .sidebar(&crate::components::config_panel::build())
            .content(&stack)
            .min_sidebar_width(280.0)
            .max_sidebar_width(320.0)
            .build();
        view_stack.add_titled(&explore, Some("explorer"), &t("Explore"));
        view_stack.add_titled(installed.widget(), Some("installed"), &t("Installed"));
        view_stack.add_titled(updates.widget(), Some("updates"), &t("Updates"));
        view_stack.add_titled(
            &crate::views::history::page(),
            Some("history"),
            &t("History"),
        );
        view_stack.add_titled(storage.widget(), Some("storage"), &t("Storage"));

        #[cfg(feature = "dev-gallery")]
        view_stack.add_titled(gallery.widget(), Some("gallery"), "Gallery");

        view_stack.connect_visible_child_notify({
            let si = installed.sender().clone();
            let su = updates.sender().clone();
            let ss = storage.sender().clone();
            move |vs| match vs.visible_child_name().as_deref() {
                Some("installed") => {
                    let _ = si.send(InstalledMsg::Reload);
                }
                Some("updates") => {
                    let _ = su.send(UpdatesMsg::Reload);
                }
                Some("storage") => {
                    let _ = ss.send(StorageMsg::Reload);
                }
                _ => {}
            }
        });

        let toolbar_view = adw::ToolbarView::new();
        toolbar_view.add_top_bar(&header);
        toolbar_view.set_content(Some(&view_stack));

        // The pages in a sidebar; it folds away on narrow windows.
        let mut pages = vec![
            ("explorer", t("Explore"), "software-explore-symbolic"),
            ("installed", t("Installed"), "software-installed-symbolic"),
            ("updates", t("Updates"), "software-updates-symbolic"),
            ("history", t("History"), "document-open-recent-symbolic"),
            ("storage", t("Storage"), "drive-harddisk-symbolic"),
        ];
        if cfg!(feature = "dev-gallery") {
            pages.push((
                "gallery",
                "Gallery".into(),
                "applications-engineering-symbolic",
            ));
        }
        let sidebar = crate::components::nav_sidebar::build(&view_stack, &pages);
        // What belongs to the whole app stays here, beside every page.
        let sidebar_header = adw::HeaderBar::new();
        sidebar_header.set_show_end_title_buttons(false);
        let app_title = adw::WindowTitle::new("Nix App Center", &t("Beta"));
        app_title.set_tooltip_text(Some(&t(
            "Nix App Center is still young: report what goes wrong.",
        )));
        sidebar_header.set_title_widget(Some(&app_title));
        sidebar_header.pack_end(&menu_btn);
        let sidebar_view = adw::ToolbarView::new();
        sidebar_view.add_top_bar(&sidebar_header);
        sidebar_view.add_top_bar(&search_entry);
        sidebar_view.set_content(Some(&sidebar.widget));
        sidebar_view.add_bottom_bar(&progress);
        sidebar_view.add_bottom_bar(&apply);
        // Pages open beside the sidebar, which stays.
        let nav = adw::NavigationView::new();
        let root_page = adw::NavigationPage::builder()
            .title("Nix App Center")
            .tag("main")
            .child(&toolbar_view)
            .build();
        nav.add(&root_page);
        // A click on the current page leaves an open details page.
        sidebar.list.connect_row_activated({
            let nav = nav.clone();
            move |_, _| {
                nav.pop_to_tag("main");
            }
        });
        let split = adw::OverlaySplitView::builder()
            .sidebar(&sidebar_view)
            .content(&nav)
            .min_sidebar_width(200.0)
            .max_sidebar_width(240.0)
            .build();
        let show_sidebar = gtk::ToggleButton::builder()
            .icon_name("sidebar-show-symbolic")
            .tooltip_text(t("Show Pages"))
            .build();
        split
            .bind_property("collapsed", &show_sidebar, "visible")
            .sync_create()
            .build();
        split
            .bind_property("show-sidebar", &show_sidebar, "active")
            .sync_create()
            .bidirectional()
            .build();
        header.pack_start(&show_sidebar);
        let search = gtk::gio::SimpleAction::new("search", None);
        search.connect_activate({
            let (split, se) = (split.clone(), search_entry.clone());
            move |_, _| {
                split.set_show_sidebar(true);
                se.grab_focus();
            }
        });
        root.add_action(&search);
        let show_config = gtk::ToggleButton::builder()
            .icon_name("sidebar-show-right-symbolic")
            .tooltip_text(t("Your Configuration"))
            .build();
        explore
            .bind_property("show-sidebar", &show_config, "active")
            .sync_create()
            .bidirectional()
            .build();
        header.pack_end(&show_config);
        let config_button = {
            let show_config = show_config.clone();
            move |vs: &adw::ViewStack| {
                let on_explore = vs.visible_child_name().as_deref() == Some("explorer");
                show_config.set_visible(on_explore);
            }
        };
        config_button(&view_stack);
        view_stack.connect_visible_child_notify(config_button);
        // One breakpoint applies at a time: the narrow one folds both.
        let medium = adw::Breakpoint::new(
            adw::BreakpointCondition::parse("max-width: 1060sp").expect("a valid condition"),
        );
        medium.add_setter(&explore, "collapsed", Some(&true.to_value()));
        root.add_breakpoint(medium);
        let narrow = adw::Breakpoint::new(
            adw::BreakpointCondition::parse("max-width: 760sp").expect("a valid condition"),
        );
        narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
        narrow.add_setter(&explore, "collapsed", Some(&true.to_value()));
        root.add_breakpoint(narrow);
        let set_title = {
            let page_title = page_title.clone();
            move |vs: &adw::ViewStack| {
                let title = vs
                    .visible_child()
                    .and_then(|c| vs.page(&c).title())
                    .unwrap_or_default();
                page_title.set_title(&title);
            }
        };
        set_title(&view_stack);
        view_stack.connect_visible_child_notify(set_title);

        // Release controllers of popped pages.
        nav.connect_popped({
            let sender = sender.clone();
            move |_, _| sender.input(AppMsg::PagePopped)
        });

        let settings = nix_app_center_core::load_settings();
        if !settings.onboarded {
            let win = root.clone();
            gtk::glib::idle_add_local_once(move || crate::components::welcome::present(&win));
        }
        let now = nix_app_center_core::now_unix();
        // A metered connection waits for one that is not.
        let metered = gtk::gio::NetworkMonitor::default().is_network_metered();
        if settings.auto_check_updates
            && !metered
            && now.saturating_sub(settings.last_update_check) > 86_400
        {
            let su = updates.sender().clone();
            gtk::glib::timeout_add_seconds_local_once(30, move || {
                let _ = su.send(UpdatesMsg::Background);
            });
        } else if settings.auto_check_updates && !metered {
            // Checked already today: again, quietly, for Your Channel.
            let su = updates.sender().clone();
            gtk::glib::timeout_add_seconds_local_once(8, move || {
                let _ = su.send(UpdatesMsg::Refresh);
            });
        }

        let model = AppModel {
            _home: home,
            results,
            _installed: installed,
            _updates: updates,
            _storage: storage,
            #[cfg(feature = "dev-gallery")]
            _gallery: gallery,
            stack: stack.clone(),
            view_stack: view_stack.clone(),
            updates_count: sidebar.updates_count.clone(),
            nav: nav.clone(),
            search_entry: search_entry.clone(),
            query: String::new(),
            details: Vec::new(),
            categories: Vec::new(),
        };

        let widgets = view_output!();
        root.set_content(Some(&split));
        let _ = crate::search_provider::APP_SENDER.set(sender.input_sender().clone());

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            AppMsg::Search(query) => {
                let query = query.trim().to_string();
                let showing = self.stack.visible_child_name().as_deref() == Some("results");
                if query.is_empty() || (query == self.query && showing) {
                    return;
                }
                self.nav.pop_to_tag("main");
                self.view_stack.set_visible_child_name("explorer");
                if self.search_entry.text().trim() != query {
                    self.search_entry.set_text(&query);
                    self.search_entry.set_position(-1);
                }
                self.query = query.clone();
                self.results.emit(AppListInput::SetLoading);
                self.stack.set_visible_child_name("results");
                let s = sender.input_sender().clone();
                let s2 = sender.input_sender().clone();
                let q = query.clone();
                let q2 = query.clone();
                std::thread::spawn(move || {
                    let found = nix_app_center_core::search_apps(&q);
                    let _ = s.send(AppMsg::SearchDone(q, found));
                });
                std::thread::spawn(move || {
                    let _ = s2.send(AppMsg::LocateDone(
                        q2.clone(),
                        nix_app_center_core::locate_binary(&q2),
                    ));
                });
                let s4 = sender.input_sender().clone();
                let q4 = query.clone();
                std::thread::spawn(move || {
                    let apps = nix_app_center_core::apps_for_file_type(&q4, 6)
                        .into_iter()
                        .map(|(p, _)| p)
                        .collect();
                    let _ = s4.send(AppMsg::FileTypesDone(q4, apps));
                });
                let layout = nix_app_center_core::detect_layout();
                let (system, home) = (layout.system.is_some(), layout.home.is_some());
                if system || home {
                    let s3 = sender.input_sender().clone();
                    std::thread::spawn(move || {
                        let mut found = Vec::new();
                        if system {
                            found.extend(nix_app_center_core::search_options(&query, 6));
                        }
                        found.extend(nix_app_center_core::search_flake_modules(&query, 3));
                        if home {
                            found.extend(nix_app_center_core::search_hm_options(&query, 4));
                        }
                        found.retain(|o| {
                            o.type_ != nix_app_center_core::FLAKE_MODULE
                                || (o.home && home)
                                || (!o.home && system)
                        });
                        let _ = s3.send(AppMsg::OptionsDone(query, found));
                    });
                }
            }
            AppMsg::SearchDone(query, _) | AppMsg::OptionsDone(query, _) if query != self.query => {
            }
            AppMsg::LocateDone(query, _) | AppMsg::FileTypesDone(query, _)
                if query != self.query => {}
            AppMsg::SearchDone(_, items) => {
                let attrs: Vec<String> = items
                    .iter()
                    .filter(|r| r.package.source.is_none())
                    .map(|r| r.package.attr.clone())
                    .collect();
                let list = self.results.sender().clone();
                std::thread::spawn(move || {
                    let _ = list.send(AppListInput::SetMeta(nix_app_center_core::results_meta(
                        &attrs,
                    )));
                });
                let items = items.into_iter().map(AppItem::from_search).collect();
                self.results.emit(AppListInput::Set(items));
            }
            AppMsg::LocateDone(query, packages) => {
                self.results.emit(AppListInput::SetLocate(query, packages));
            }
            AppMsg::FileTypesDone(query, packages) => {
                self.results
                    .emit(AppListInput::SetFileTypes(query, packages));
            }
            AppMsg::OptionsDone(_, options) => {
                self.results.emit(AppListInput::SetOptions(options));
            }
            AppMsg::Home(HomeOutput::Category(cats, label)) => {
                sender.input(AppMsg::OpenCategory(cats, label));
            }
            AppMsg::Home(HomeOutput::Open(pkg)) => {
                sender.input(AppMsg::OpenDetail(pkg));
            }
            AppMsg::OpenCategory(cats, label) => {
                let controller = CategoryModel::builder()
                    .launch((cats, label.to_string()))
                    .forward(sender.input_sender(), AppMsg::OpenDetail);
                self.nav.push(controller.widget());
                self.categories.push(controller);
            }
            AppMsg::OpenDetail(pkg) => {
                // Forwarded: a details page may open another app.
                let controller = DetailModel::builder()
                    .launch(pkg)
                    .forward(sender.input_sender(), AppMsg::OpenDetail);
                self.nav.push(controller.widget());
                self.details.push(controller);
            }
            AppMsg::PagePopped => {
                // Popped pages have no parent.
                self.details.retain(|c| c.widget().parent().is_some());
                self.categories.retain(|c| c.widget().parent().is_some());
                // A details page may have kept or removed an app.
                self._installed.emit(InstalledMsg::Reload);
            }
            AppMsg::Updates(UpdatesOutput::Pending {
                count,
                notify,
                apps,
            }) => {
                self._home.emit(HomeMsg::Channel(apps));
                self.updates_count.set_text(&count.to_string());
                self.updates_count.set_visible(count > 0);
                if notify {
                    let mut s = nix_app_center_core::load_settings();
                    s.last_update_check = nix_app_center_core::now_unix();
                    let _ = nix_app_center_core::save_settings(&s);
                }
                if notify && count > 0 {
                    let n = gtk::gio::Notification::new(&t("Updates Available"));
                    n.set_body(Some(&crate::util::plural(
                        "{} app can be updated.",
                        "{} apps can be updated.",
                        count as i64,
                    )));
                    n.set_default_action("app.show-tab::updates");
                    relm4::main_application().send_notification(Some("updates"), &n);
                }
            }
            AppMsg::ShowTab(tab) => {
                self.nav.pop_to_tag("main");
                self.view_stack.set_visible_child_name(&tab);
                relm4::main_application().activate();
            }
            AppMsg::GoHome => {
                self.nav.pop_to_tag("main");
                self.details.clear();
                self.categories.clear();
                self.stack.set_visible_child_name("home");
                self.query.clear();
            }
        }
    }
}

/// The keyboard shortcuts, as GNOME apps list them.
fn shortcuts_dialog() -> adw::Dialog {
    let item = |title: String, accel: &str| {
        format!(
            r#"<child><object class="AdwShortcutsItem"><property name="title">{}</property><property name="accelerator">{}</property></object></child>"#,
            crate::util::esc(&title),
            crate::util::esc(accel)
        )
    };
    let section = |title: String, items: Vec<String>| {
        format!(
            r#"<child><object class="AdwShortcutsSection"><property name="title">{}</property>{}</object></child>"#,
            crate::util::esc(&title),
            items.concat()
        )
    };
    let xml = format!(
        r#"<interface><object class="AdwShortcutsDialog" id="dialog">{}{}</object></interface>"#,
        section(
            t("General"),
            vec![
                item(t("Search"), "<Control>f"),
                item(t("Preferences"), "<Control>comma"),
                item(t("Keyboard Shortcuts"), "<Control>question"),
                item(t("Quit"), "<Control>q"),
            ]
        ),
        section(
            t("Navigation"),
            vec![
                item(t("Explore"), "<Control>1"),
                item(t("Installed"), "<Control>2"),
                item(t("Updates"), "<Control>3"),
                item(t("History"), "<Control>4"),
                item(t("Storage"), "<Control>5"),
                item(t("Go Back"), "<Alt>Left"),
                item(t("Underlined letter of a button"), "Alt_L"),
            ]
        ),
    );
    gtk::Builder::from_string(&xml)
        .object("dialog")
        .expect("the shortcuts dialog is valid")
}

fn about_dialog() -> adw::AboutDialog {
    let d = adw::AboutDialog::builder()
        .application_name("Nix App Center")
        .application_icon("io.github.sptapyo.NixAppCenter")
        .developer_name("SPTApyo")
        .version(env!("CARGO_PKG_VERSION"))
        .website("https://github.com/SPTApyo/nix-app-center")
        .issue_url("https://github.com/SPTApyo/nix-app-center/issues")
        .license_type(gtk::License::Gpl30)
        .copyright("© 2026 SPTApyo")
        .build();
    // Credit both artworks of the icon.
    d.add_legal_section(
        &t("Icon"),
        Some(
            "Bag: GNOME Software authors (GPL-2.0-or-later). Snowflake: NixOS artwork (CC-BY-4.0).",
        ),
        gtk::License::Custom,
        None,
    );
    let credits = t("translator-credits");
    if credits != "translator-credits" {
        d.set_translator_credits(&credits);
    }
    d
}

/// The Apply button's tooltip: what the next apply adds and removes.
fn pending_text() -> String {
    let base = t("Your configuration changed: rebuild it to install or remove the apps.");
    let Some((added, removed)) = nix_app_center_core::pending_changes() else {
        return base;
    };
    let mut lines = vec![base];
    if !added.is_empty() {
        lines.push(t("Adds: {}").replace("{}", &added.join(", ")));
    }
    if !removed.is_empty() {
        lines.push(t("Removes: {}").replace("{}", &removed.join(", ")));
    }
    lines.join("\n")
}

/// Turns the dark media queries of `css` on with dark mode: GTK does it only
/// for its own theme.
fn follow_dark_mode(css: gtk::CssProvider) {
    const SCHEME: &str = "prefers-color-scheme";
    let Some(schemes) = css
        .find_property(SCHEME)
        .and_then(|p| gtk::glib::EnumClass::with_type(p.value_type()))
    else {
        return;
    };
    let follow = move |style: &adw::StyleManager| {
        let name = if style.is_dark() { "dark" } else { "light" };
        if let Some(scheme) = schemes.to_value_by_nick(name) {
            css.set_property_from_value(SCHEME, &scheme);
        }
    };
    let style = adw::StyleManager::default();
    follow(&style);
    style.connect_dark_notify(follow);
}
