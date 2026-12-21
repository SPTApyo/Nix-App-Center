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

/// A texture from image bytes. Main thread only.
pub fn texture_from_bytes(data: &[u8]) -> Option<gtk::gdk::Texture> {
    let pixbuf = gtk::gdk_pixbuf::Pixbuf::from_read(std::io::Cursor::new(data.to_vec())).ok()?;
    Some(gtk::gdk::Texture::for_pixbuf(&pixbuf))
}

/// A texture scaled to `px`×`px`, so tiles keep their size.
pub fn texture_from_bytes_sized(data: &[u8], px: i32) -> Option<gtk::gdk::Texture> {
    let pixbuf = gtk::gdk_pixbuf::Pixbuf::from_read(std::io::Cursor::new(data.to_vec())).ok()?;
    let scaled = pixbuf
        .scale_simple(px, px, gtk::gdk_pixbuf::InterpType::Bilinear)
        .unwrap_or(pixbuf);
    Some(gtk::gdk::Texture::for_pixbuf(&scaled))
}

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

fn skeleton_box(w: i32, h: i32) -> gtk::Box {
    let b = gtk::Box::builder()
        .width_request(w)
        .height_request(h)
        .build();
    b.add_css_class("skeleton");
    b
}

/// Placeholder row with the exact layout of `PackageRow`.
fn skeleton_row() -> gtk::Box {
    let text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .valign(gtk::Align::Center)
        .spacing(6)
        .hexpand(true)
        .build();
    text.append(&skeleton_box(180, 15));
    text.append(&skeleton_box(260, 12));

    let row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(14)
        .margin_top(10)
        .margin_bottom(10)
        .margin_start(12)
        .margin_end(12)
        .build();
    row.append(&skeleton_box(64, 64));
    row.append(&text);
    row
}

/// Placeholder tile with the exact layout of `AppTile`.
pub fn skeleton_tile() -> gtk::Box {
    let text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .valign(gtk::Align::Center)
        .hexpand(true)
        .spacing(6)
        .build();
    text.append(&skeleton_box(90, 16));
    text.append(&skeleton_box(120, 13));
    text.append(&skeleton_box(80, 13));

    let inner = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(14)
        .margin_top(17)
        .margin_bottom(17)
        .margin_start(17)
        .margin_end(17)
        .build();
    inner.append(&skeleton_box(64, 64));
    inner.append(&text);

    let tile = gtk::Box::builder()
        .width_request(190)
        .hexpand(true)
        .halign(gtk::Align::Fill)
        .valign(gtk::Align::Start)
        .build();
    tile.add_css_class("card");
    tile.append(&inner);
    tile
}

/// `n` placeholder rows.
pub fn skeleton_list(n: usize) -> gtk::ListBox {
    let lb = boxed_list();
    for _ in 0..n {
        lb.append(&skeleton_row());
    }
    lb
}

/// `n` placeholder tiles.
pub fn skeleton_grid(n: usize) -> gtk::FlowBox {
    let f = gtk::FlowBox::builder()
        .homogeneous(true)
        .column_spacing(14)
        .row_spacing(14)
        .min_children_per_line(1)
        .max_children_per_line(3)
        .selection_mode(gtk::SelectionMode::None)
        .hexpand(true)
        .valign(gtk::Align::Start)
        .build();
    for _ in 0..n {
        f.append(&skeleton_tile());
    }
    f
}

/// Icon state: loading, generic or real.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IconState {
    Loading,
    Generic,
    Real,
}

/// (physical width, scale) of the primary screen; (1920, 1) without one.
pub(crate) fn screen_metrics() -> (i32, i32) {
    if let Some(display) = gtk::gdk::Display::default() {
        if let Some(obj) = display.monitors().item(0) {
            if let Ok(m) = obj.downcast::<gtk::gdk::Monitor>() {
                let scale = m.scale_factor().max(1);
                let w = m.geometry().width().max(1);
                return (w * scale, scale);
            }
        }
    }
    (1920, 1)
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
    adw::prelude::ActionRowExt::add_prefix(&row, &row_icon(info.icon().as_ref()));
    Some(row)
}

/// 32 px row icon; a generic tile when the icon theme lacks `icon`.
pub fn row_icon(icon: Option<&gtk::gio::Icon>) -> gtk::Widget {
    use gtk::prelude::*;
    match icon.filter(|i| has_icon(i)) {
        Some(i) => {
            let img = gtk::Image::from_gicon(i);
            img.set_pixel_size(32);
            img.upcast()
        }
        None => fallback_tile("package-x-generic-symbolic", "kind-generic", 32),
    }
}

/// Whether `icon` can be drawn: a named icon may be missing from the theme.
pub fn has_icon(icon: &gtk::gio::Icon) -> bool {
    use gtk::prelude::*;
    !icon.is::<gtk::gio::ThemedIcon>()
        || gtk::gdk::Display::default()
            .is_some_and(|d| gtk::IconTheme::for_display(&d).has_gicon(icon))
}

/// Five stars, filled up to the rounded `stars`.
pub fn stars_widget(stars: f32, size: i32) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    b.add_css_class("app-stars");
    let filled = stars.round().clamp(0.0, 5.0) as i32;
    for i in 0..5 {
        let img = gtk::Image::from_icon_name("starred-symbolic");
        img.set_pixel_size(size);
        img.add_css_class(if i < filled { "star-on" } else { "star-off" });
        b.append(&img);
    }
    b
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

/// Glyph and color class of a package without AppStream icon, by family.
pub fn fallback_icon(pkg: &Package) -> (&'static str, &'static str) {
    use nix_app_center_core::IconKind::*;
    match pkg.icon_kind() {
        Game => ("applications-games-symbolic", "kind-game"),
        Audio => ("audio-x-generic-symbolic", "kind-audio"),
        Video => ("video-x-generic-symbolic", "kind-video"),
        Graphics => ("applications-graphics-symbolic", "kind-graphics"),
        Office => ("x-office-document-symbolic", "kind-office"),
        Development => ("applications-engineering-symbolic", "kind-development"),
        Terminal => ("utilities-terminal-symbolic", "kind-terminal"),
        Internet => ("web-browser-symbolic", "kind-internet"),
        Security => ("security-high-symbolic", "kind-security"),
        Science => ("applications-science-symbolic", "kind-science"),
        Education => ("accessories-dictionary-symbolic", "kind-education"),
        System => ("emblem-system-symbolic", "kind-system"),
        Font => ("font-x-generic-symbolic", "kind-font"),
        Theme => ("preferences-desktop-appearance-symbolic", "kind-theme"),
        Library => ("application-x-addon-symbolic", "kind-library"),
        Generic => ("package-x-generic-symbolic", "kind-generic"),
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

/// The app's boxed list: rounded card of rows, no selection.
pub fn boxed_list() -> gtk::ListBox {
    use gtk::prelude::WidgetExt;
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    list.set_valign(gtk::Align::Start);
    list
}

/// Wrapped, dimmed text, left aligned.
pub fn dim_label(text: &str) -> gtk::Label {
    use gtk::prelude::WidgetExt;
    let l = gtk::Label::new(Some(text));
    l.add_css_class("dim-label");
    l.set_wrap(true);
    l.set_xalign(0.0);
    l
}

/// A page section: title, optional explanation, then the content.
pub fn section(
    title: &str,
    subtitle: Option<&str>,
    child: &impl gtk::prelude::IsA<gtk::Widget>,
) -> gtk::Box {
    use gtk::prelude::{BoxExt, WidgetExt};
    let sec = gtk::Box::new(gtk::Orientation::Vertical, 12);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let titles = gtk::Box::new(gtk::Orientation::Vertical, 2);
    titles.set_hexpand(true);
    let h = gtk::Label::new(Some(title));
    h.add_css_class("title-2");
    h.set_xalign(0.0);
    titles.append(&h);
    if let Some(s) = subtitle {
        titles.append(&dim_label(s));
    }
    head.append(&titles);
    sec.append(&head);
    sec.append(child);
    sec
}

/// Small fallback tile for list rows, `px` square.
pub fn fallback_badge(pkg: &Package, px: i32) -> gtk::Widget {
    let (icon, class) = fallback_icon(pkg);
    fallback_tile(icon, class, px)
}

/// A colored tile with `icon`, standing in for a missing app icon.
fn fallback_tile(icon: &str, class: &str, px: i32) -> gtk::Widget {
    use gtk::prelude::*;
    let tile = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    tile.set_size_request(px, px);
    tile.set_valign(gtk::Align::Center);
    tile.set_halign(gtk::Align::Start);
    tile.set_hexpand(false);
    tile.add_css_class("fallback-tile");
    tile.add_css_class("small");
    tile.add_css_class(class);
    let glyph = gtk::Image::from_icon_name(icon);
    glyph.set_pixel_size(px * 5 / 8);
    glyph.set_size_request(px, px);
    glyph.add_css_class("fallback-glyph");
    tile.append(&glyph);
    tile.upcast()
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
}

/// The attribute of Nix App Center itself in nixpkgs.
pub const SELF_ATTR: &str = "nix-app-center";

thread_local! {
    static INSTALLED: std::cell::RefCell<Option<(std::time::Instant, Vec<nix_app_center_core::Installed>)>> =
        const { std::cell::RefCell::new(None) };
}

thread_local! {
    /// Live pills and what they show, refreshed after an apply.
    static PILLS: std::cell::RefCell<Vec<(gtk::glib::WeakRef<gtk::Box>, Package)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The installed pill of `pkg`, kept up to date by `refresh_installed`.
pub fn live_pill(pkg: &Package) -> gtk::Box {
    let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    slot.set_valign(gtk::Align::Center);
    slot.append(&installed_pill(installed(pkg).as_ref(), true));
    PILLS.with_borrow_mut(|p| p.push((slot.downgrade(), pkg.clone())));
    slot
}

/// Reads the machine again and redraws every pill: after an apply.
pub fn refresh_installed() {
    INSTALLED.with_borrow_mut(|c| *c = None);
    PILLS.with_borrow_mut(|pills| {
        pills.retain(|(slot, pkg)| {
            let Some(slot) = slot.upgrade() else {
                return false;
            };
            while let Some(c) = slot.first_child() {
                slot.remove(&c);
            }
            slot.append(&installed_pill(installed(pkg).as_ref(), true));
            true
        });
    });
}

/// How the package is installed, if it is; read every 5 s at most.
pub fn installed(pkg: &Package) -> Option<nix_app_center_core::Installed> {
    if pkg.attr.is_empty() {
        return None;
    }
    INSTALLED.with_borrow_mut(|cache| {
        if cache
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() > std::time::Duration::from_secs(5))
        {
            *cache = Some((
                std::time::Instant::now(),
                nix_app_center_core::installed_index(),
            ));
        }
        let (_, index) = cache.as_ref()?;
        nix_app_center_core::find_installed(index, &pkg.attr, &pkg.version, None).cloned()
    })
}

/// The installed pill: a green check when `check`, where the app is
/// installed, then whether as a module or a package. Hidden when the app is
/// not installed.
pub fn installed_pill(item: Option<&nix_app_center_core::Installed>, check: bool) -> gtk::Box {
    use nix_app_center_core::Origin;
    let pill = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    pill.add_css_class("installed-pill");
    pill.set_valign(gtk::Align::Center);
    pill.set_visible(item.is_some());
    let Some(item) = item else {
        return pill;
    };
    let (where_icon, where_text) = match item.origin {
        Origin::System => (
            "installed-system-symbolic",
            t("Installed on the system, for every user"),
        ),
        Origin::Home => ("installed-home-symbolic", t("Installed in your home")),
        Origin::Flatpak => ("installed-flatpak-symbolic", t("Installed with Flatpak")),
        Origin::AppImage => ("installed-appimage-symbolic", t("Installed as an AppImage")),
    };
    let how = match item.origin {
        Origin::Flatpak | Origin::AppImage => None,
        _ if item.module => Some((
            "installed-module-symbolic",
            t("through a module, with what it sets up around the app"),
        )),
        _ => Some(("installed-package-symbolic", t("as a package"))),
    };
    let mut icons = vec![(where_icon, "installed-kind")];
    if check {
        icons.insert(0, ("installed-check-symbolic", "installed-check"));
    }
    if let Some((icon, _)) = how {
        icons.push((icon, "installed-kind"));
    }
    for (icon, class) in icons {
        let image = gtk::Image::from_icon_name(icon);
        // The icons are drawn on this grid.
        image.set_pixel_size(16);
        image.add_css_class(class);
        pill.append(&image);
    }
    pill.set_tooltip_text(Some(&match how {
        Some((_, how_text)) => format!("{where_text}, {how_text}"),
        None => where_text,
    }));
    pill
}
