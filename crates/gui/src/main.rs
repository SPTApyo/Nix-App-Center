//! Nix App Center GUI: the relm4 and libadwaita front end.

mod app;
mod components;
mod i18n;
mod search_provider;
mod ui;
mod util;
mod views;

use app::{AppModel, AppMsg};
use gtk::prelude::*;
use relm4::RelmApp;

fn main() -> std::process::ExitCode {
    i18n::init();
    if nix_app_center_core::is_root() {
        eprintln!("{}", nix_app_center_core::ROOT_REFUSAL);
        return std::process::ExitCode::FAILURE;
    }
    let app = RelmApp::new("io.github.sptapyo.NixAppCenter");
    let main_app = relm4::main_application();
    main_app.set_flags(gtk::gio::ApplicationFlags::HANDLES_OPEN);
    main_app.connect_startup(|app| search_provider::register(app.upcast_ref()));
    main_app.connect_open(open_links);
    app.run::<AppModel>(());
    std::process::ExitCode::SUCCESS
}

/// Opens the app page of each `nixpkg://ATTR` link, as nixsoftware.org
/// sends; an installer (.deb, .rpm, AppImage) searches its app instead,
/// since nixpkgs or Flathub usually has it ready for NixOS.
fn open_links(app: &gtk::Application, files: &[gtk::gio::File], _hint: &str) {
    app.activate();
    let Some(tx) = search_provider::APP_SENDER.get() else {
        return;
    };
    if let Some(name) = files
        .iter()
        .find_map(|f| nix_app_center_core::installer_name(&f.basename()?.to_string_lossy()))
    {
        let _ = tx.send(AppMsg::Search(name));
    }
    for pkg in files
        .iter()
        .filter_map(|f| nix_app_center_core::Package::from_uri(&f.uri()))
    {
        let _ = tx.send(AppMsg::OpenDetail(pkg));
    }
}
