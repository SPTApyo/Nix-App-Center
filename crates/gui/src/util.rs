//! Helpers shared by views and components.

use crate::i18n::t;
use gettextrs::ngettext;
use nix_app_center_core::Package;

/// Shows `text` as a toast.
pub fn toast(overlay: &adw::ToastOverlay, text: &str) {
    overlay.add_toast(adw::Toast::new(text));
}

/// Opens a web `uri` in the default app. Links come from outside, so other
/// schemes (file:, custom handlers) are refused.
pub fn open_uri(uri: &str) {
    let scheme = uri.split_once(':').map(|(s, _)| s.to_ascii_lowercase());
    if !matches!(scheme.as_deref(), Some("http" | "https")) {
        return;
    }
    let _ = gtk::gio::AppInfo::launch_default_for_uri(uri, None::<&gtk::gio::AppLaunchContext>);
}

/// Puts `text` on the clipboard.
pub fn copy_to_clipboard(text: &str) {
    if let Some(display) = gtk::gdk::Display::default() {
        display.clipboard().set_text(text);
    }
}

/// The message for an apply result. Copies the command when it could not run.
pub fn describe_apply(res: Result<nix_app_center_core::ApplyOutcome, String>) -> String {
    use nix_app_center_core::ApplyOutcome::*;
    match res {
        Ok(Done(line)) if line.is_empty() => t("Configuration applied."),
        Ok(Done(line)) => t("Configuration applied: {}").replace("{}", &line),
        Ok(Launched) => t("Applying in a terminal. Follow the build there."),
        Ok(NoTerminal(argv)) => {
            copy_to_clipboard(&argv.join(" "));
            t("No terminal found. The apply command was copied.")
        }
        Ok(UnknownLayout) => {
            t("Nix App Center cannot find your Nix configuration. Nothing was applied.")
        }
        Ok(Cancelled) => t("Stopped: the running system was kept as it is."),
        Err(e) => match nix_app_center_core::refusal(&e) {
            Some(nix_app_center_core::Refusal::Unfree(name)) => t(
                "{} is now proprietary and was not allowed. Open its page to allow it, then apply again.",
            )
            .replace("{}", &name),
            Some(nix_app_center_core::Refusal::Insecure(name)) => t(
                "nixpkgs now marks {} as insecure. Open its page to allow it or remove it, then apply again.",
            )
            .replace("{}", &name),
            None => failed(e),
        },
    }
}

/// `e` for display, translated when the core marked it.
pub fn tr_err(e: impl std::fmt::Display) -> String {
    let s = e.to_string();
    // gettext("") returns the catalog header.
    if s.is_empty() {
        s
    } else {
        t(&s)
    }
}

/// "Failed: <error>", translated.
pub fn failed(e: impl std::fmt::Display) -> String {
    t("Failed: {}").replace("{}", &tr_err(e))
}

use crate::ui;
use adw::prelude::*;
use std::cell::Cell;
use std::rc::Rc;

/// Animates mouse wheel scrolling with a spring; touchpads keep theirs.
pub fn smooth_scroll(scroller: &gtk::ScrolledWindow) {
    let vadj = scroller.vadjustment();

    let cb = adw::CallbackAnimationTarget::new({
        let vadj = vadj.clone();
        move |v| vadj.set_value(v)
    });
    // Critically damped: no bounce.
    let params = adw::SpringParams::new(1.0, 1.0, 400.0);
    let anim = adw::SpringAnimation::new(scroller, 0.0, 0.0, params, cb);
    anim.set_clamp(true); // never overshoot the bounds
    anim.set_epsilon(0.1);

    let target = Rc::new(Cell::new(0f64));
    let ctrl = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    ctrl.connect_scroll(move |c, _dx, dy| {
        if let Some(ev) = c.current_event() {
            if let Some(dev) = ev.device() {
                if dev.source() != gtk::gdk::InputSource::Mouse {
                    return gtk::glib::Propagation::Proceed;
                }
            }
        }

        let page = vadj.page_size();
        let max = (vadj.upper() - page).max(vadj.lower());
        // Chain from the target while animating.
        let playing = anim.state() == adw::AnimationState::Playing;
        let base = if playing { target.get() } else { vadj.value() };
        let step = (page * 0.16).clamp(48.0, 180.0); // a few lines per step
        let to = (base + dy * step).clamp(vadj.lower(), max);

        target.set(to);
        anim.set_value_from(vadj.value());
        anim.set_value_to(to);
        anim.play();
        gtk::glib::Propagation::Stop
    });
    scroller.add_controller(ctrl);
}

/// Width of the primary screen in pixels; 1920 without one.
pub(crate) fn screen_width() -> i32 {
    if let Some(display) = gtk::gdk::Display::default() {
        if let Some(obj) = display.monitors().item(0) {
            if let Ok(m) = obj.downcast::<gtk::gdk::Monitor>() {
                return m.geometry().width().max(1) * m.scale_factor().max(1);
            }
        }
    }
    1920
}

/// `s` escaped for Pango markup.
pub fn esc(s: &str) -> String {
    gtk::glib::markup_escape_text(s).to_string()
}

/// A row for a profile app, from its desktop file; `None` when hidden.
pub fn desktop_row(desktop_file: &std::path::Path, subtitle: &str) -> Option<adw::ActionRow> {
    use gtk::gio::prelude::AppInfoExt;
    let info = gtk::gio::DesktopAppInfo::from_filename(desktop_file)?;
    if !info.should_show() {
        return None;
    }
    let row = adw::ActionRow::builder()
        .title(esc(&info.name()))
        .subtitle(esc(subtitle))
        .build();
    adw::prelude::ActionRowExt::add_prefix(
        &row,
        &ui::theme_icon(info.icon().as_ref(), ui::icon::ROW),
    );
    Some(row)
}

/// The day of `ts` in full ("26 November 2026"); empty for 0.
pub fn long_date(ts: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    gtk::glib::DateTime::from_unix_local(ts).map_or_else(|_| String::new(), in_full)
}

/// `day` (`YYYY-MM-DD`) in full, or as it is.
pub fn long_day(day: &str) -> String {
    gtk::glib::DateTime::from_iso8601(&format!("{day}T00:00:00Z"), None)
        .map_or_else(|_| day.to_string(), in_full)
}

fn in_full(date: gtk::glib::DateTime) -> String {
    date.format("%-d %B %Y")
        .map_or_else(|_| String::new(), Into::into)
}

/// Age of `ts` ("Today", "2 weeks ago"); empty for 0.
pub fn format_relative(ts: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let offset = gtk::glib::DateTime::now_local()
        .map(|d| d.utc_offset().as_seconds())
        .unwrap_or(0);
    format_relative_from(ts, now, offset)
}

/// Counts calendar days in the zone `offset` seconds from UTC: last
/// night at 23:00 is yesterday, even two hours later.
fn format_relative_from(ts: i64, now: i64, offset: i64) -> String {
    if ts <= 0 {
        return String::new();
    }
    let day = |t: i64| (t + offset).div_euclid(86_400);
    let days = (day(now) - day(ts)).max(0);
    match days {
        0 => t("Today"),
        1 => t("Yesterday"),
        2..=6 => plural("{} day ago", "{} days ago", days),
        7..=29 => plural("{} week ago", "{} weeks ago", days / 7),
        30..=364 => plural("{} month ago", "{} months ago", days / 30),
        _ => plural("{} year ago", "{} years ago", days / 365),
    }
}

/// `s` with its first letter in lower case, to follow a comma.
pub fn lowercase_first(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_lowercase().chain(chars).collect())
}

/// `ngettext` with the count substituted for `{}`.
pub fn plural(one: &str, many: &str, n: i64) -> String {
    ngettext(one, many, n.clamp(0, u32::MAX as i64) as u32).replace("{}", &n.to_string())
}

#[cfg(test)]
mod tests {
    use super::format_relative_from;

    /// Arbitrary `now`; `ts` is moved N days back.
    fn ago(days: i64) -> String {
        const NOW: i64 = 1_800_000_000;
        format_relative_from(NOW - days * 86_400, NOW, 0)
    }

    #[test]
    fn relative_dates_at_boundaries() {
        assert_eq!(ago(0), "Today");
        assert_eq!(ago(1), "Yesterday");
        assert_eq!(ago(6), "6 days ago");
        assert_eq!(ago(7), "1 week ago");
        assert_eq!(ago(13), "1 week ago");
        assert_eq!(ago(14), "2 weeks ago");
        assert_eq!(ago(29), "4 weeks ago");
        assert_eq!(ago(30), "1 month ago");
        assert_eq!(ago(60), "2 months ago");
        assert_eq!(ago(365), "1 year ago");
        assert_eq!(ago(730), "2 years ago");
    }

    #[test]
    fn unknown_timestamp_is_empty() {
        assert_eq!(format_relative_from(0, 1_800_000_000, 0), "");
        assert_eq!(format_relative_from(-5, 1_800_000_000, 0), "");
    }

    #[test]
    fn last_night_is_yesterday() {
        // 02:09 the next day at UTC+1: under 24 hours, but another day.
        let midnight = 1_800_057_600 - 3_600;
        assert_eq!(
            format_relative_from(midnight - 39 * 60, midnight + 129 * 60, 3_600),
            "Yesterday"
        );
    }

    #[test]
    fn future_timestamp_is_today() {
        // Future dates do not go negative.
        assert_eq!(
            format_relative_from(1_900_000_000, 1_800_000_000, 0),
            "Today"
        );
    }

    #[test]
    fn app_item_from_search_preserves_recognized_without_icon() {
        // Recognized apps without icon stay applications.
        let r = nix_app_center_core::SearchResult {
            package: nix_app_center_core::Package::from_attr("gedit"),
            icon_url: None,
            rating: None,
            recognized: true,
        };
        let item = super::AppItem::from_search(r);
        assert!(item.recognized);
        assert!(item.icon_url.is_none());
    }
}

/// Makes a widget outside lists fade in, `index` steps after the page shows.
/// Rows of boxed lists and grid items get it from the stylesheet already.
pub fn appear(widget: &impl gtk::prelude::IsA<gtk::Widget>, index: usize) {
    use gtk::prelude::WidgetExt;
    const DELAYS: [&str; 12] = [
        "appear-0",
        "appear-1",
        "appear-2",
        "appear-3",
        "appear-4",
        "appear-5",
        "appear-6",
        "appear-7",
        "appear-8",
        "appear-9",
        "appear-10",
        "appear-11",
    ];
    widget.add_css_class("appear");
    widget.add_css_class(DELAYS[index.min(DELAYS.len() - 1)]);
}

/// An app shown in a list or grid: package, Flathub icon and rating.
#[derive(Debug, Clone)]
pub struct AppItem {
    pub package: Package,
    pub icon_url: Option<String>,
    pub rating: Option<nix_app_center_core::Rating>,
    /// Matched to an AppStream entry, even without an icon.
    pub recognized: bool,
}

impl AppItem {
    pub fn new(package: Package, icon_url: Option<String>) -> Self {
        // Grid items come from Flathub: icon means recognized.
        let recognized = icon_url.is_some();
        Self {
            package,
            icon_url,
            rating: None,
            recognized,
        }
    }

    pub fn from_search(r: nix_app_center_core::SearchResult) -> Self {
        Self {
            package: r.package,
            icon_url: r.icon_url,
            rating: r.rating,
            recognized: r.recognized,
        }
    }

    /// The app's icon, `px` square, loading when it has one.
    pub fn icon(&self, px: i32) -> ui::AppIcon {
        let icon = ui::AppIcon::new(&self.package, px);
        if let Some(url) = &self.icon_url {
            nix_app_center_core::remember_icon_url(&self.package.attr, url);
            icon.load(url.clone());
        }
        icon
    }
}

/// The attribute of Nix App Center itself in nixpkgs.
pub const SELF_ATTR: &str = "nix-app-center";
