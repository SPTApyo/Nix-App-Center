//! The History page: the generations as a tree, newest first, each with
//! what it changed. Picking one shows what switching to it changes; the
//! switch goes through the usual confirmation and progress dialog while
//! the "You are here" marker slides to it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use nix_app_center_core::HistoryPoint;

use crate::i18n::t;

/// Horizontal room before the first lane, for the marker's label.
const PAD: f64 = 118.0;
/// Distance between two lanes.
const LANE: f64 = 26.0;
/// Height of a node's centre in its row, level with the row's heading.
const NODE_Y: f64 = 22.0;
const NODE_R: f64 = 8.0;
/// Diameter of the "You are here" ring.
const RING: i32 = 30;

/// One row of the drawn tree: its node's lane, the lanes coming from
/// above, those ending in its node, and those going on below.
#[derive(Debug, Clone, PartialEq)]
struct Lanes {
    col: usize,
    above: Vec<bool>,
    joins: Vec<usize>,
    below: Vec<bool>,
}

/// The lanes of `points` (number, parent), newest first, as a git graph
/// draws them: a branch keeps its lane until it meets its parent.
fn lanes(points: &[(u32, Option<u32>)]) -> Vec<Lanes> {
    let mut open: Vec<Option<u32>> = Vec::new();
    points
        .iter()
        .map(|&(n, parent)| {
            let above = open.iter().map(Option::is_some).collect();
            let joins: Vec<usize> = (0..open.len()).filter(|&i| open[i] == Some(n)).collect();
            let col = joins
                .first()
                .copied()
                .or_else(|| open.iter().position(Option::is_none))
                .unwrap_or(open.len());
            if col == open.len() {
                open.push(None);
            }
            for &j in &joins {
                open[j] = None;
            }
            open[col] = parent;
            let below = open.iter().map(Option::is_some).collect();
            Lanes {
                col,
                above,
                joins,
                below,
            }
        })
        .collect()
}

fn lane_x(lane: usize) -> f64 {
    PAD + lane as f64 * LANE
}

/// What a generation shows: an app or part of the system that changed.
pub(crate) struct Card {
    pub(crate) icon: Option<gtk::gio::Icon>,
    pub(crate) icon_name: &'static str,
    pub(crate) name: String,
    pub(crate) detail: String,
    /// CSS class of the detail: success, error or dim-label.
    pub(crate) tone: &'static str,
}

/// The installed apps, by lowercase name, with their desktop file.
pub(crate) fn desktop_files() -> HashMap<String, PathBuf> {
    nix_app_center_core::profile_apps()
        .into_iter()
        .map(|a| (a.pname.to_lowercase(), a.desktop_file))
        .collect()
}

pub(crate) fn app_card(
    attr: &str,
    detail: String,
    tone: &'static str,
    apps: &HashMap<String, PathBuf>,
) -> Card {
    use gtk::gio::prelude::AppInfoExt;
    let name = attr.rsplit('.').next().unwrap_or(attr);
    let info = apps
        .get(&name.to_lowercase())
        .and_then(gtk::gio::DesktopAppInfo::from_filename);
    Card {
        icon: info.as_ref().and_then(|i| i.icon()),
        icon_name: "application-x-executable-symbolic",
        name: info.map_or_else(|| name.to_string(), |i| i.name().to_string()),
        detail,
        tone,
    }
}

/// What changes from `from` to `to`: apps added and removed, the kernel,
/// the NixOS version.
fn changes(from: &HistoryPoint, to: &HistoryPoint, apps: &HashMap<String, PathBuf>) -> Vec<Card> {
    let mut cards = Vec::new();
    // Apps with a menu entry, read from both generations.
    let diff = nix_app_center_core::apps_diff(&from.apps, &to.apps);
    let entry = |a: &nix_app_center_core::ProfileApp, detail: String, tone| {
        use gtk::gio::prelude::AppInfoExt;
        let info = gtk::gio::DesktopAppInfo::from_filename(&a.desktop_file);
        Card {
            icon: info.as_ref().and_then(AppInfoExt::icon),
            icon_name: "application-x-executable-symbolic",
            name: info.map_or_else(|| a.pname.clone(), |i| i.name().to_string()),
            detail,
            tone,
        }
    };
    cards.extend(diff.added.iter().map(|a| entry(a, t("added"), "success")));
    cards.extend(diff.removed.iter().map(|a| entry(a, t("removed"), "error")));
    cards.extend(
        diff.updated
            .iter()
            .map(|(b, a)| entry(a, format!("{} → {}", b.version, a.version), "dim-label")),
    );
    // Then what Nix App Center kept without a menu entry: tools.
    if let (Some(before), Some(after)) = (&from.kept, &to.kept) {
        let seen = |attr: &str| {
            let name = attr.rsplit('.').next().unwrap_or(attr).to_lowercase();
            from.apps
                .iter()
                .chain(&to.apps)
                .any(|a| a.pname.to_lowercase() == name)
        };
        let (added, removed) = nix_app_center_core::kept_diff(before, after);
        cards.extend(
            added
                .iter()
                .filter(|a| !seen(a))
                .map(|a| app_card(a, t("added"), "success", apps)),
        );
        cards.extend(
            removed
                .iter()
                .filter(|a| !seen(a))
                .map(|a| app_card(a, t("removed"), "error", apps)),
        );
    }
    if let (Some(a), Some(b)) = (&from.kernel, &to.kernel) {
        if a != b {
            cards.push(Card {
                icon: None,
                icon_name: "computer-symbolic",
                name: t("Linux kernel"),
                detail: format!("{} → {}", version_of(a), version_of(b)),
                tone: "dim-label",
            });
        }
    }
    if let (Some(a), Some(b)) = (&from.version, &to.version) {
        if a != b {
            cards.push(Card {
                icon: None,
                icon_name: "emblem-system-symbolic",
                name: t("NixOS"),
                detail: format!("{} → {}", short_version(a), short_version(b)),
                tone: "dim-label",
            });
        }
    }
    cards
}

/// `6.12.4` for `linux-6.12.4`.
fn version_of(kernel: &str) -> &str {
    kernel.strip_prefix("linux-").unwrap_or(kernel)
}

/// `26.05.20261101` for `26.05.20261101.abc1234 (Yarara)`.
fn short_version(version: &str) -> String {
    let first = version.split_whitespace().next().unwrap_or(version);
    first.split('.').take(3).collect::<Vec<_>>().join(".")
}

pub(crate) fn card_widget(card: &Card) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    b.add_css_class("history-card");
    let image = match card.icon.as_ref().filter(|i| crate::util::has_icon(i)) {
        Some(icon) => gtk::Image::from_gicon(icon),
        None => gtk::Image::from_icon_name(card.icon_name),
    };
    image.set_pixel_size(24);
    image.set_valign(gtk::Align::Center);
    b.append(&image);
    let text = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let name = gtk::Label::new(Some(&card.name));
    name.set_xalign(0.0);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    name.add_css_class("heading");
    let detail = gtk::Label::new(Some(&card.detail));
    detail.set_xalign(0.0);
    detail.set_ellipsize(gtk::pango::EllipsizeMode::End);
    detail.add_css_class("caption");
    detail.add_css_class(card.tone);
    text.append(&name);
    text.append(&detail);
    b.append(&text);
    b
}

/// The page's state, shared by its handlers.
#[derive(Clone)]
struct Page {
    root: gtk::Box,
    list: gtk::ListBox,
    overlay: gtk::Overlay,
    marker: gtk::Box,
    /// The marker's ring: its centre goes on the node.
    ring: gtk::Box,
    detail: gtk::Box,
    logs: gtk::Button,
    points: Rc<RefCell<Vec<HistoryPoint>>>,
    /// The installed apps, read with the points.
    apps: Rc<RefCell<HashMap<String, PathBuf>>>,
    /// Each row's generation, lane and drawn piece of the tree.
    rows: Rc<RefCell<Vec<(u32, usize, gtk::DrawingArea)>>>,
    /// The marker goes from the first generation to the second; the third
    /// is how far it is, from 0 to 1.
    slide: Rc<RefCell<(u32, u32, f64)>>,
}

/// The History page.
pub fn page() -> gtk::Widget {
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::Single)
        .build();
    list.add_css_class("history-tree");
    let marker = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    marker.set_can_target(false);
    let here = gtk::Label::new(Some(&t("You are here")));
    here.add_css_class("history-here-label");
    let ring = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    ring.add_css_class("history-here");
    ring.set_size_request(RING, RING);
    ring.set_valign(gtk::Align::Center);
    marker.append(&here);
    marker.append(&ring);
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&list));
    overlay.add_overlay(&marker);

    // The window title names the page already.
    let intro = crate::util::dim_label(&t(
        "Each apply keeps the version before it. Go back to one if something broke; cleaning old generations in Storage removes them from here.",
    ));
    intro.set_hexpand(true);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    head.append(&intro);
    let logs = gtk::Button::with_mnemonic(&t("_Logs"));
    logs.add_css_class("flat");
    logs.set_tooltip_text(Some(&t(
        "The logs of the last applies, updates and other tasks",
    )));
    logs.connect_clicked(crate::components::apply_dialog::present_logs);
    head.append(&logs);

    let column = gtk::Box::new(gtk::Orientation::Vertical, 12);
    column.set_margin_top(24);
    column.set_margin_bottom(24);
    column.set_margin_start(24);
    column.set_margin_end(24);
    column.append(&head);
    column.append(&overlay);
    let scroller = gtk::ScrolledWindow::builder()
        .child(&column)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .hexpand(true)
        .vexpand(true)
        .build();

    let detail = gtk::Box::new(gtk::Orientation::Vertical, 14);
    detail.add_css_class("history-detail");
    detail.set_width_request(320);
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root.append(&scroller);
    root.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    root.append(&detail);

    let page = Page {
        root: root.clone(),
        list,
        overlay,
        marker,
        ring,
        detail,
        logs,
        points: Rc::default(),
        apps: Rc::default(),
        rows: Rc::default(),
        slide: Rc::new(RefCell::new((0, 0, 1.0))),
    };
    page.overlay.connect_get_child_position({
        let page = page.clone();
        move |_, child| {
            (child == &page.marker)
                .then(|| page.marker_rect())
                .flatten()
        }
    });
    page.list.connect_row_selected({
        let page = page.clone();
        move |_, row| {
            if let Some(row) = row {
                page.show_detail(row.index());
            }
        }
    });
    // Read again each time the page shows: an apply may have run.
    root.connect_map({
        let page = page.clone();
        move |_| page.reload()
    });
    root.upcast()
}

impl Page {
    /// Reads the generations off the main thread, then shows them.
    fn reload(&self) {
        let page = self.clone();
        gtk::glib::spawn_future_local(async move {
            let read = || {
                let logs = !nix_app_center_core::task_logs().is_empty();
                (logs, nix_app_center_core::history(), desktop_files())
            };
            if let Ok((logs, points, apps)) = gtk::gio::spawn_blocking(read).await {
                page.show(logs, points, apps);
            }
        });
    }

    fn show(&self, logs: bool, points: Vec<HistoryPoint>, apps: HashMap<String, PathBuf>) {
        self.logs.set_visible(logs);
        // Nothing changed: keep the rows and the selection.
        let built = self.list.row_at_index(0).is_some();
        if built && *self.points.borrow() == points && *self.apps.borrow() == apps {
            return;
        }
        *self.apps.borrow_mut() = apps;
        while let Some(row) = self.list.row_at_index(0) {
            self.list.remove(&row);
        }
        self.rows.borrow_mut().clear();
        if points.len() < 2 {
            self.marker.set_visible(false);
            self.list.append(
                &adw::StatusPage::builder()
                    .icon_name("document-open-recent-symbolic")
                    .title(t("No History Yet"))
                    .description(t("Each apply keeps the version before it. Go back to one if something broke; cleaning old generations in Storage removes them from here."))
                    .build(),
            );
            *self.points.borrow_mut() = points;
            self.clear_detail();
            return;
        }
        let pairs: Vec<(u32, Option<u32>)> = points.iter().map(|p| (p.number, p.parent)).collect();
        let lanes = lanes(&pairs);
        let width = lanes
            .iter()
            .map(|l| l.below.len().max(l.above.len()))
            .max()
            .unwrap_or(1);
        let current = points.iter().find(|p| p.current).map(|p| p.number);
        let lineage = lineage(&points, current);
        let apps = self.apps.borrow();
        for (p, lane) in points.iter().zip(&lanes) {
            let parent = p.parent.and_then(|n| points.iter().find(|q| q.number == n));
            let ahead = !lineage.contains(&p.number);
            let (row, rail) = self.row(p, parent, lane.clone(), width, ahead, &apps);
            self.list.append(&row);
            self.rows.borrow_mut().push((p.number, lane.col, rail));
        }
        drop(apps);
        let at = current.unwrap_or(points[0].number);
        *self.slide.borrow_mut() = (at, at, 1.0);
        *self.points.borrow_mut() = points;
        self.marker.set_visible(current.is_some());
        let index = self.rows.borrow().iter().position(|(n, ..)| *n == at);
        if let Some(row) = index.and_then(|i| self.list.row_at_index(i as i32)) {
            self.list.select_row(Some(&row));
        }
        self.overlay.queue_allocate();
    }

    /// The row of `p`: the tree's piece on the left, then its number, date
    /// and what it changed from `parent`.
    fn row(
        &self,
        p: &HistoryPoint,
        parent: Option<&HistoryPoint>,
        lane: Lanes,
        width: usize,
        ahead: bool,
        apps: &HashMap<String, PathBuf>,
    ) -> (gtk::ListBoxRow, gtk::DrawingArea) {
        let rail = gtk::DrawingArea::new();
        rail.set_content_width((lane_x(width) + 8.0) as i32);
        let booted = p.booted;
        rail.set_draw_func(move |area, cr, _, h| {
            draw_rail(area, cr, f64::from(h), &lane, ahead, booted)
        });

        let title = gtk::Label::new(Some(&p.number.to_string()));
        title.add_css_class("heading");
        let when = crate::util::dim_label(&crate::components::go_back::when(p));
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        header.append(&title);
        header.append(&when);
        if p.booted {
            header.append(&crate::util::dim_label(&t("Started at boot")));
        }
        let content = gtk::Box::new(gtk::Orientation::Vertical, 6);
        content.set_margin_top(10);
        content.set_margin_bottom(12);
        content.append(&header);
        let cards = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .max_children_per_line(4)
            .column_spacing(8)
            .row_spacing(8)
            .build();
        let shown = parent.map(|q| changes(q, p, apps)).unwrap_or_default();
        for card in &shown {
            cards.append(&card_widget(card));
        }
        if !shown.is_empty() {
            content.append(&cards);
        }
        if parent.is_some() && shown.is_empty() {
            content.append(&crate::util::dim_label(&t(
                "Same apps, updated or reconfigured",
            )));
        }
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        line.append(&rail);
        line.append(&content);
        let row = gtk::ListBoxRow::builder().child(&line).build();
        row.add_css_class("history-row");
        if ahead {
            row.add_css_class("ahead");
        }
        (row, rail)
    }

    /// Where the marker goes: between the nodes of its two generations.
    fn marker_rect(&self) -> Option<gtk::gdk::Rectangle> {
        let (from, to, done) = *self.slide.borrow();
        // Measured from the drawn tree, whatever the rows' padding.
        let node = |n: u32| -> Option<(f64, f64)> {
            let rows = self.rows.borrow();
            let (_, col, rail) = rows.iter().find(|(m, ..)| *m == n)?;
            rail.translate_coordinates(&self.overlay, lane_x(*col), NODE_Y)
        };
        let (fx, fy) = node(from)?;
        let (tx, ty) = node(to)?;
        let x = fx + (tx - fx) * done;
        let y = fy + (ty - fy) * done;
        let (_, natural) = self.marker.preferred_size();
        let (w, h) = (natural.width(), natural.height());
        // The ring ends the marker; its CSS border counts in its width.
        let ring = self.ring.preferred_size().1.width();
        Some(gtk::gdk::Rectangle::new(
            (x - f64::from(w) + f64::from(ring) / 2.0) as i32,
            (y - f64::from(h) / 2.0) as i32,
            w,
            h,
        ))
    }

    /// Slides the marker to generation `to`.
    fn slide_to(&self, to: u32) {
        let from = {
            let s = self.slide.borrow();
            if s.2 >= 1.0 {
                s.1
            } else {
                s.0
            }
        };
        *self.slide.borrow_mut() = (from, to, 0.0);
        let target = adw::CallbackAnimationTarget::new({
            let page = self.clone();
            move |v| {
                page.slide.borrow_mut().2 = v;
                page.overlay.queue_allocate();
            }
        });
        adw::TimedAnimation::new(&self.overlay, 0.0, 1.0, 900, target).play();
    }

    fn clear_detail(&self) {
        while let Some(child) = self.detail.first_child() {
            self.detail.remove(&child);
        }
    }

    /// The panel of the generation at `index`: when, and what switching to
    /// it changes, or what it changed when it runs now.
    fn show_detail(&self, index: i32) {
        self.clear_detail();
        let points = self.points.borrow();
        let Some(p) = usize::try_from(index)
            .ok()
            .and_then(|i| points.get(i))
            .cloned()
        else {
            return;
        };
        let Some(current) = points.iter().find(|q| q.current).cloned() else {
            return;
        };
        drop(points);
        let title = gtk::Label::new(Some(
            &t("Generation {}").replace("{}", &p.number.to_string()),
        ));
        title.add_css_class("title-3");
        title.set_xalign(0.0);
        self.detail.append(&title);
        self.detail
            .append(&crate::util::dim_label(&crate::components::go_back::when(
                &p,
            )));
        if let Some(v) = &p.version {
            self.detail
                .append(&crate::util::dim_label(&format!("NixOS {v}")));
        }
        let apps = self.apps.borrow();
        let (heading, cards) = if p.current {
            let parent = p
                .parent
                .and_then(|n| self.points.borrow().iter().find(|q| q.number == n).cloned());
            (
                t("Running now"),
                parent.map(|q| changes(&q, &p, &apps)).unwrap_or_default(),
            )
        } else {
            (t("Switching to it changes"), changes(&current, &p, &apps))
        };
        let cap = gtk::Label::new(Some(&heading));
        cap.add_css_class("heading");
        cap.set_xalign(0.0);
        self.detail.append(&cap);
        for card in &cards {
            self.detail.append(&card_widget(card));
        }
        if cards.is_empty() {
            self.detail.append(&crate::util::dim_label(&t(
                "Same apps, updated or reconfigured",
            )));
        }
        if p.current {
            return;
        }
        let switch =
            gtk::Button::with_mnemonic(&t("_Switch to {}").replace("{}", &p.number.to_string()));
        switch.add_css_class("suggested-action");
        switch.add_css_class("pill");
        switch.set_margin_top(6);
        crate::components::apply_dialog::guard(&switch);
        switch.connect_clicked({
            let page = self.clone();
            let point = p.clone();
            move |_| page.go_back(point.clone())
        });
        self.detail.append(&switch);
        self.detail.append(&crate::util::dim_label(
            &t("Nothing is deleted: you can come back to {} the same way.")
                .replace("{}", &current.number.to_string()),
        ));
    }

    /// Goes back to `point` once confirmed, the marker sliding there.
    fn go_back(&self, point: HistoryPoint) {
        let number = point.number;
        let started = {
            let page = self.clone();
            move || page.slide_to(number)
        };
        let done = {
            let page = self.clone();
            move |message: String| {
                page.reload();
                if let Some(overlay) = page
                    .root
                    .ancestor(adw::ToastOverlay::static_type())
                    .and_downcast::<adw::ToastOverlay>()
                {
                    crate::util::toast(&overlay, &message);
                }
            }
        };
        crate::components::go_back::confirm(&self.root, point, started, done);
    }
}

/// The generations `current` comes from, itself included.
fn lineage(points: &[HistoryPoint], current: Option<u32>) -> Vec<u32> {
    let mut out = Vec::new();
    let mut at = current;
    while let Some(n) = at {
        out.push(n);
        at = points.iter().find(|p| p.number == n).and_then(|p| p.parent);
    }
    out
}

/// One row's piece of the tree: lanes going through, the lanes joining its
/// node, and the node.
fn draw_rail(
    area: &gtk::DrawingArea,
    cr: &gtk::cairo::Context,
    h: f64,
    lane: &Lanes,
    ahead: bool,
    booted: bool,
) {
    let fg = area.color();
    let line = |alpha: f64| {
        cr.set_source_rgba(
            f64::from(fg.red()),
            f64::from(fg.green()),
            f64::from(fg.blue()),
            alpha,
        );
    };
    cr.set_line_width(2.5);
    line(0.22);
    for (i, &up) in lane.above.iter().enumerate() {
        if !up || lane.joins.contains(&i) {
            continue;
        }
        cr.move_to(lane_x(i), 0.0);
        cr.line_to(lane_x(i), h);
    }
    let (x, y) = (lane_x(lane.col), NODE_Y);
    for &j in &lane.joins {
        let jx = lane_x(j);
        cr.move_to(jx, 0.0);
        if j == lane.col {
            cr.line_to(x, y);
        } else {
            cr.line_to(jx, y - LANE);
            cr.curve_to(jx, y, jx, y, x + NODE_R, y);
        }
    }
    if lane.below.get(lane.col).copied().unwrap_or(false) {
        cr.move_to(x, y);
        cr.line_to(x, h);
    }
    let _ = cr.stroke();

    // The node: NixOS blue, grey when ahead of the running generation.
    if ahead {
        line(0.35);
    } else {
        cr.set_source_rgb(0.32, 0.47, 0.76);
    }
    cr.set_line_width(3.0);
    cr.arc(x, y, NODE_R, 0.0, std::f64::consts::TAU);
    let _ = cr.stroke_preserve();
    cr.set_source_rgb(1.0, 1.0, 1.0);
    let _ = cr.fill();
    if booted {
        line(0.35);
        cr.set_line_width(1.5);
        cr.set_dash(&[3.0, 3.0], 0.0);
        cr.arc(x, y, NODE_R + 5.0, 0.0, std::f64::consts::TAU);
        let _ = cr.stroke();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_branch_keeps_its_lane_until_its_parent() {
        // 413 was applied after going back to 410, leaving 411 and 412.
        let l = lanes(&[
            (414, Some(413)),
            (413, Some(410)),
            (412, Some(411)),
            (411, Some(410)),
            (410, Some(409)),
            (409, None),
        ]);
        let cols: Vec<usize> = l.iter().map(|r| r.col).collect();
        assert_eq!(cols, [0, 0, 1, 1, 0, 0]);
        assert_eq!(l[4].joins, [0, 1], "both lines end in 410");
        assert_eq!(l[4].below, [true, false]);
        assert!(l[2].above[0] && l[2].above.len() == 1, "412 starts a lane");
        assert_eq!(l[5].below, [false, false], "the oldest ends the tree");
    }

    #[test]
    fn versions_read_short() {
        assert_eq!(version_of("linux-6.12.4"), "6.12.4");
        assert_eq!(
            short_version("26.05.20261101.abc1234 (Yarara)"),
            "26.05.20261101"
        );
    }
}
