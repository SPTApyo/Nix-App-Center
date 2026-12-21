//! The versions section: the one Nix gives with its notes, a newer one in
//! unstable, and the last earlier ones.

use std::rc::Rc;

use adw::prelude::*;
use nix_app_center_core::{Release, VersionChoice};

use super::version_history_row::{row, Version};
use crate::i18n::{pgettext, t};
use crate::ui::{self, Kind, Size, Tone};
use crate::util::{long_date, long_day, lowercase_first};

/// Earlier versions on the page; the version choice has them all.
const EARLIER: usize = 3;
/// Lines of notes on the page; the release notes have them all.
const NOTES: i32 = 6;

/// What is known of an app's versions.
pub struct Versions<'a> {
    /// Newest first, from the one Nix gives.
    pub releases: Vec<Release>,
    /// The version of the user's nixpkgs.
    pub channel: Option<&'a str>,
    /// What nixpkgs shipped, newest first.
    pub history: &'a [VersionChoice],
    pub running: Option<&'a str>,
    pub held_rev: Option<&'a str>,
    pub unstable: Option<&'a VersionChoice>,
}

/// What the user can do when the app can be held.
pub struct Actions {
    pub hold: Rc<dyn Fn(VersionChoice)>,
    pub choose: Rc<dyn Fn()>,
}

/// The date of `choice`, and whether it is prebuilt.
pub fn origin(choice: &VersionChoice) -> String {
    let source = if choice.cached {
        t("Ready to download")
    } else {
        t("Builds on your computer")
    };
    format!("{}, {}", long_day(&choice.date), lowercase_first(&source))
}

/// The section; `None` when no version is known.
pub fn section(versions: Versions, actions: Option<Actions>) -> Option<gtk::Box> {
    let latest = versions.releases.first()?;
    let list = ui::boxed_list();
    if let (Some(choice), Some(actions)) = (versions.unstable, &actions) {
        list.append(&row(Version {
            number: &choice.version,
            detail: t("Newer than your configuration's nixpkgs. Installing it holds the app at that revision."),
            badge: Some((t("Unstable"), Tone::Neutral)),
            action: Some(hold_button(&t("_Install"), choice, actions)),
            ..Version::default()
        }));
    }
    let badge = versions.channel.map(|channel| {
        if versions.running == Some(channel) {
            (pgettext("version badge", "Installed"), Tone::Success)
        } else {
            (t("Available"), Tone::Neutral)
        }
    });
    list.append(&row(Version {
        number: &latest.version,
        detail: long_date(latest.timestamp),
        badge: badge.clone(),
        notes: latest.description.as_deref(),
        lines: Some(NOTES),
        url: latest.url.as_deref(),
        action: None,
    }));
    for choice in earlier(versions.history, versions.channel) {
        let badge = if versions.held_rev == Some(choice.rev.as_str()) {
            Some((t("Held"), Tone::Warning))
        } else if versions.running == Some(choice.version.as_str()) {
            Some((pgettext("version badge", "Installed"), Tone::Success))
        } else {
            None
        };
        let action = actions
            .as_ref()
            .filter(|_| badge.is_none())
            .map(|actions| hold_button(&t("_Use"), choice, actions));
        list.append(&row(Version {
            number: &choice.version,
            detail: origin(choice),
            badge,
            action,
            ..Version::default()
        }));
    }
    if let Some(actions) = actions {
        let choose = adw::ButtonRow::new();
        choose.set_title(&t("Choose a Version…"));
        choose.set_end_icon_name(Some("go-next-symbolic"));
        choose.set_tooltip_text(Some(&t(
            "Keep the installed version, or pick an earlier one.",
        )));
        choose.connect_activated(move |_| (actions.choose)());
        list.append(&choose);
    }

    let notes = (versions.releases.len() > 1 || latest.description.is_some())
        .then(|| notes_button(versions.releases, badge));
    Some(ui::section(&t("Versions"), None, notes.as_ref(), &list))
}

/// The versions of `history` before the one of `channel`.
fn earlier<'a>(
    history: &'a [VersionChoice],
    channel: Option<&'a str>,
) -> impl Iterator<Item = &'a VersionChoice> {
    history
        .iter()
        .filter(move |c| channel.is_some_and(|v| nix_app_center_core::version_newer(v, &c.version)))
        .take(EARLIER)
}

fn hold_button(label: &str, choice: &VersionChoice, actions: &Actions) -> gtk::Button {
    let button = ui::row_button(label, Kind::Plain);
    button.set_tooltip_text(Some(
        &t("Hold the app at {}").replace("{}", &choice.version),
    ));
    let (hold, choice) = (actions.hold.clone(), choice.clone());
    button.connect_clicked(move |_| hold(choice.clone()));
    button
}

/// Opens the notes of every release.
fn notes_button(releases: Vec<Release>, badge: Option<(String, Tone)>) -> gtk::Button {
    let button = ui::row_button(&t("Release Notes"), Kind::Flat);
    button.connect_clicked(move |button| {
        let list = ui::boxed_list();
        for (i, release) in releases.iter().enumerate() {
            list.append(&row(Version {
                number: &release.version,
                detail: long_date(release.timestamp),
                badge: badge.clone().filter(|_| i == 0),
                notes: release.description.as_deref(),
                url: release.url.as_deref(),
                ..Version::default()
            }));
        }
        ui::dialog(&t("Release Notes"), Size::Form, &list).present(Some(button));
    });
    button
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn earlier_versions_start_after_the_channel_one() {
        let choice = |version: &str| VersionChoice {
            version: version.into(),
            rev: String::new(),
            date: "2026-11-26".into(),
            cached: true,
        };
        let history = ["5.0", "4.2", "4.1", "4.0", "3.9", "3.8"].map(choice);
        let shown = |channel| {
            earlier(&history, channel)
                .map(|c| c.version.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(shown(Some("4.2")), ["4.1", "4.0", "3.9"]);
        assert_eq!(shown(Some("3.8")), [""; 0]);
        assert_eq!(shown(None), [""; 0]);
    }
}
