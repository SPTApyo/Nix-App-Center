//! The app's dialogs: one frame, three sizes.

use adw::prelude::*;

/// The room a dialog takes.
#[derive(Clone, Copy)]
pub enum Size {
    /// A few choices: as high as they need.
    Fit,
    /// A form or a list.
    Form,
    /// Code, a log or an editor.
    Wide,
    /// Pages with their own sidebar.
    Window,
}

impl Size {
    /// Width and height; -1 is as much as the content needs.
    pub fn pixels(self) -> (i32, i32) {
        match self {
            Size::Fit => (480, -1),
            Size::Form => (560, 560),
            Size::Wide => (820, 640),
            Size::Window => (1040, 760),
        }
    }
}

/// A dialog showing `child` as a scrolled column.
pub fn dialog(title: &str, size: Size, child: &impl IsA<gtk::Widget>) -> adw::Dialog {
    let scroller = gtk::ScrolledWindow::builder()
        .child(child)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    let dialog = dialog_with(title, size, &adw::HeaderBar::new(), &scroller);
    super::pad_panel(child);
    dialog
}

/// A dialog with its own header bar; `child` fills it and lays itself out.
pub fn dialog_with(
    title: &str,
    size: Size,
    header: &adw::HeaderBar,
    child: &impl IsA<gtk::Widget>,
) -> adw::Dialog {
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(header);
    toolbar.set_content(Some(child));
    let (width, height) = size.pixels();
    adw::Dialog::builder()
        .title(title)
        .content_width(width)
        .content_height(height)
        .child(&toolbar)
        .build()
}
