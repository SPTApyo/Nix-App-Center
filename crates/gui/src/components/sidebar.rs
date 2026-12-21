//! Pages behind a list of categories, grouped under titles. Narrow, the
//! list keeps its icons only.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;

use crate::ui::{self, space, width};

/// One category and the page it shows.
pub struct Section {
    /// `group/name`: a group is replaced as a whole.
    pub key: String,
    pub title: String,
    pub icon: &'static str,
    pub page: gtk::Widget,
    /// Shown at the end of the entry, such as a changed-dot.
    pub suffix: Option<gtk::Widget>,
}

/// The list and its pages.
#[derive(Clone)]
pub struct Pages {
    pub widget: adw::BreakpointBin,
    nav: gtk::ListBox,
    stack: gtk::Stack,
    note: gtk::Label,
    compact: Rc<Cell<bool>>,
}

fn group_of(key: &str) -> &str {
    key.split('/').next().unwrap_or_default()
}

impl Pages {
    /// An empty list; `title` names each group.
    pub fn new(title: fn(&str) -> String) -> Self {
        let stack = gtk::Stack::new();
        stack.set_transition_type(gtk::StackTransitionType::Crossfade);
        stack.set_hexpand(true);
        let nav = gtk::ListBox::new();
        nav.add_css_class("navigation-sidebar");
        let compact = Rc::new(Cell::new(false));
        nav.set_header_func({
            let compact = compact.clone();
            move |row, before| {
                let key = row.widget_name();
                let group = group_of(&key);
                let first = before.is_none_or(|b| group_of(&b.widget_name()) != group);
                let header = (first && !compact.get()).then(|| {
                    let label = ui::heading(&title(group));
                    label.add_css_class("dim-label");
                    label.set_margin_top(space::S);
                    label.set_margin_bottom(space::XS);
                    label.set_margin_start(space::S);
                    label
                });
                row.set_header(header.as_ref());
            }
        });
        nav.connect_row_selected({
            let stack = stack.clone();
            move |_, row| {
                if let Some(row) = row {
                    stack.set_visible_child_name(&row.widget_name());
                }
            }
        });
        let note = ui::dim_label("");
        note.add_css_class("caption");
        note.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        note.set_max_width_chars(28);
        ui::pad_panel(&note);
        note.set_visible(false);

        let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
        // Rows expand inside; the list itself must not.
        side.set_hexpand(false);
        side.append(
            &gtk::ScrolledWindow::builder()
                .hscrollbar_policy(gtk::PolicyType::Never)
                .vexpand(true)
                .child(&nav)
                .build(),
        );
        side.append(&note);
        let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        body.append(&side);
        body.append(&stack);

        let widget = adw::BreakpointBin::builder()
            .child(&body)
            .width_request(300)
            .height_request(200)
            .build();
        let pages = Self {
            widget,
            nav,
            stack,
            note,
            compact,
        };
        let narrow = adw::Breakpoint::new(
            adw::BreakpointCondition::parse("max-width: 640sp").expect("a valid condition"),
        );
        narrow.connect_apply({
            let pages = pages.clone();
            move |_| pages.set_compact(true)
        });
        narrow.connect_unapply({
            let pages = pages.clone();
            move |_| pages.set_compact(false)
        });
        pages.widget.add_breakpoint(narrow);
        pages
    }

    fn rows(&self) -> impl Iterator<Item = gtk::ListBoxRow> + '_ {
        (0..).map_while(|i| self.nav.row_at_index(i))
    }

    fn set_compact(&self, compact: bool) {
        self.compact.set(compact);
        for row in self.rows() {
            show_label(&row, !compact);
        }
        self.note
            .set_visible(!compact && !self.note.text().is_empty());
        self.nav.invalidate_headers();
    }

    /// A caption under the list.
    pub fn set_note(&self, text: &str) {
        self.note.set_text(text);
        self.note.set_visible(!self.compact.get());
    }

    /// Puts `sections` in place of those of `group`. The open one stays
    /// open when it is still there.
    pub fn replace(&self, group: &str, sections: Vec<Section>) {
        let open = self
            .nav
            .selected_row()
            .map(|row| row.widget_name().to_string());
        let old: Vec<_> = self
            .rows()
            .filter(|row| group_of(&row.widget_name()) == group)
            .collect();
        for row in old {
            if let Some(page) = self.stack.child_by_name(&row.widget_name()) {
                self.stack.remove(&page);
            }
            self.nav.remove(&row);
        }
        for section in sections {
            self.stack.add_named(&section.page, Some(&section.key));
            let row = entry(&section);
            show_label(&row, !self.compact.get());
            self.nav.append(&row);
        }
        if self.nav.selected_row().is_none() {
            let same = |row: &gtk::ListBoxRow| Some(row.widget_name().as_str()) == open.as_deref();
            let row = self
                .rows()
                .find(same)
                .or_else(|| self.rows().find(|r| group_of(&r.widget_name()) == group))
                .or_else(|| self.nav.row_at_index(0));
            self.nav.select_row(row.as_ref());
        }
    }

    /// Shows the page of `key`.
    pub fn open(&self, key: &str) {
        let row = self.rows().find(|row| row.widget_name() == key);
        if row.is_some() {
            self.nav.select_row(row.as_ref());
        }
    }
}

fn entry(section: &Section) -> gtk::ListBoxRow {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, space::S);
    line.set_margin_top(space::XS);
    line.set_margin_bottom(space::XS);
    line.set_margin_start(space::XS);
    line.set_margin_end(space::XS);
    line.append(&gtk::Image::from_icon_name(section.icon));
    let label = gtk::Label::new(Some(&section.title));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_width_chars(18);
    line.append(&label);
    if let Some(suffix) = &section.suffix {
        line.append(suffix);
    }
    gtk::ListBoxRow::builder()
        .child(&line)
        .name(&section.key)
        .tooltip_text(&section.title)
        .build()
}

/// The label follows the icon of `row`.
fn show_label(row: &gtk::ListBoxRow, visible: bool) {
    let icon = row.child().and_then(|line| line.first_child());
    if let Some(label) = icon.and_then(|icon| icon.next_sibling()) {
        label.set_visible(visible);
    }
}

/// A page: its title, what it is about, then `groups`.
pub fn page(title: &str, summary: &str, groups: &[adw::PreferencesGroup]) -> gtk::Widget {
    let name = gtk::Label::new(Some(title));
    name.add_css_class("title-1");
    name.set_xalign(0.0);
    let head = gtk::Box::new(gtk::Orientation::Vertical, space::XS);
    head.append(&name);
    if !summary.is_empty() {
        head.append(&ui::dim_label(summary));
    }
    let body = gtk::Box::new(gtk::Orientation::Vertical, space::L);
    body.append(&head);
    for group in groups {
        body.append(group);
    }
    let scroller = gtk::ScrolledWindow::new();
    ui::fill_page(&scroller, width::PAGE, &body);
    scroller.upcast()
}
