//! Infobars of the details page: nixpkgs problems, and the NixOS module
//! that sets an app up.

use crate::i18n::t;
use crate::ui::{Kind, Notice, action, notice};
use gtk::prelude::*;

/// The broken or insecure infobar; `None` when nixpkgs reports nothing.
pub fn problems(broken: bool, insecure: bool, vulnerabilities: &[String]) -> Option<gtk::Box> {
    if broken {
        return Some(notice(
            Notice::Warning,
            &t("Broken Package"),
            &t("nixpkgs marks this package as broken: running it will probably fail."),
            None,
        ));
    }
    if insecure || !vulnerabilities.is_empty() {
        let detail = if vulnerabilities.is_empty() {
            t("This package is marked insecure in nixpkgs.")
        } else {
            t("This package is marked insecure in nixpkgs ({}).")
                .replace("{}", &vulnerabilities.join(", "))
        };
        return Some(notice(
            Notice::Warning,
            &t("Known Vulnerabilities"),
            &detail,
            None,
        ));
    }
    None
}

/// Days after which a hold is called out more strongly.
const LONG_HOLD_DAYS: u64 = 30;

/// The held version infobar, with a button releasing the hold.
pub fn held(pin: &nix_app_center_core::Pin, on_release: impl Fn() + 'static) -> gtk::Box {
    let days = nix_app_center_core::now_unix().saturating_sub(pin.since) / 86_400;
    let heading = if days >= LONG_HOLD_DAYS {
        crate::util::plural("Held for {} day", "Held for {} days", days as i64)
    } else {
        t("Held Version")
    };
    let template = match pin.version {
        Some(_) => t(
            "This app stays at version {version} from nixpkgs {rev}, held {age}. It gets no security updates until you release it.",
        ),
        None => t(
            "This app stays at nixpkgs {rev}, held {age}. It gets no security updates until you release it.",
        ),
    };
    let text = template
        .replace("{version}", pin.version.as_deref().unwrap_or_default())
        .replace("{rev}", pin.rev.get(..7).unwrap_or(&pin.rev))
        .replace(
            "{age}",
            &crate::util::format_relative(pin.since as i64).to_lowercase(),
        );
    let release = action(&t("_Release"), Kind::Plain);
    release.set_tooltip_text(Some(&t("Let the app follow your configuration again.")));
    release.connect_clicked(move |_| on_release());
    notice(Notice::Warning, &heading, &text, Some(&release))
}

/// The app comes from the user's own files: where, and how to hand it over.
pub fn declared(
    file: &std::path::Path,
    line: usize,
    on_take_over: impl Fn() + 'static,
) -> gtk::Box {
    let take = action(&t("_Take Over"), Kind::Plain);
    take.set_tooltip_text(Some(&t(
        "Add the app to the files of Nix App Center. Your own line stays until you delete it.",
    )));
    take.connect_clicked(move |_| on_take_over());
    notice(
        Notice::Info,
        &t("In Your Configuration"),
        &t("{file}, line {line}. Nix App Center leaves your files alone. Take the app over to manage it here, then delete that line.")
            .replace("{file}", &file.display().to_string())
            .replace("{line}", &line.to_string()),
        Some(&take),
    )
}

/// The installed version is not the one of nixpkgs: an overlay or another
/// source changed it, so updates leave it alone.
pub fn changed(installed: &str, nixpkgs: &str) -> gtk::Box {
    notice(
        Notice::Info,
        &t("Changed by Your Configuration"),
        &t("Version {installed} is installed, nixpkgs has {nixpkgs}. Your configuration changes this app, for example with an overlay, so Updates leaves it alone.")
            .replace("{installed}", installed)
            .replace("{nixpkgs}", nixpkgs),
        None,
    )
}
