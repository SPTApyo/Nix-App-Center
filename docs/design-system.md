# Design system

The sizes and the parts every view is built from. They live in
crates/gui/src/ui, and their look in crates/gui/data/style.css. Change one
there and the whole app follows.

To see them all at once, run
cargo run -p nix-app-center-gui --features dev-gallery and open Gallery.

## Rules

- A view takes its sizes from the tokens, never a number. Tests in
  crates/gui/src/ui/tokens.rs fail on a raw margin, gap, icon size or corner.
- A view builds its buttons, cards, badges and dialogs with the functions
  below. When two views need the same new part, it goes in ui.
- libadwaita comes first: ui only holds what it does not have, or the one way
  this app uses it.
- Colors come from libadwaita, so dark mode, high contrast and the accent
  color work. The exceptions are the category cards, the slides and the icons
  of apps that have none.
- An app without an icon shows the drawing of its family,
  nix-app-center-kind-*.svg in crates/gui/data/icons. They share one 128 px
  plate.

## Sizes

tokens.rs defines them once, for Rust and for the stylesheet: space::S is
--space-s.

| Token | Value | Use |
| --- | --- | --- |
| space::XXS | 2 | A title and its subtitle |
| space::XS | 6 | Parts of one thing: an icon and its label |
| space::S | 12 | Things side by side, cards of a grid, a title and its content, around a dialog |
| space::M | 18 | Inside a card |
| space::L | 24 | Between sections, around a page |
| space::XL | 36 | Around a page shown alone |
| icon::SYMBOL | 16 | Symbolic icons beside text |
| icon::SMALL | 24 | Apps in the sidebar |
| icon::ROW | 32 | Apps in a row |
| icon::TILE | 64 | Apps in a tile or a search result |
| icon::BANNER, HERO | 96, 128 | The slides, the top of a details page |
| icon::ART | 192 | Illustrations |
| width::PAGE | 860 | Reading and lists |
| width::TILES | 1000 | Grids of tiles |

## Corners

A part in the corner of another keeps the same gap all along the curve, so the
two arcs share a center: outer radius = inner radius + gap. The stylesheet
computes the outer ones, never write them by hand.

| Variable | Value | Use |
| --- | --- | --- |
| --radius-small | 8 | Small icons, the buttons of a menu |
| --radius-card | 12 | Cards and lists |
| --radius-control | 17 | Buttons and fields, capsules 34 px high, and sidebar rows |
| --radius-sheet | card + space::S = 24 | Dialogs, the window, a card with a button in its corner |
| --inset | sheet - control = 7 | The gap around a control in the corner of a sheet |
| --radius-round | capsule | Badges, dots, buttons of any height |

So a dialog has its cards at space::S and its header buttons at --inset. A
question has taller buttons (22) at space::S, and takes 34.

## Parts

| Part | Function | Use |
| --- | --- | --- |
| Large button | action | A page or a panel. One Suggested at most |
| Plain button | row_button | A row or a header bar |
| Icon button | icon_button | An icon alone, named by its tooltip |
| Icon and label | icon_label | A secondary action beside a title |
| Badge | badge | A short fact, in a tone |
| Installed pill | installed_pill, live_pill | Where and how an app is installed |
| Card | card, mini_card | Any raised surface |
| Notice | notice | Something to know or to fix, with its action |
| Code | code_block, code_view | Text to copy, a log, an editor |
| Dialog | dialog, dialog_with | Three sizes, a header and a scrolled column |
| Page | fill_page, column | The centered column of a page |
| Section | section | A title, a line about it, an action, the content |
| Lists and grids | boxed_list, tile_grid, mini_grid | Rows, tiles, small cards |
| Empty and loading | empty_page, loading_page, skeleton_list | Nothing to show, or not yet |
| App icon | AppIcon | The icon of a package |
| System icon | theme_icon | The icon of a menu entry |
| Screenshot | Photo | An image shown smaller than it is, with the corners of a card |
| Stars | stars, rating | A rating, to the nearest half |
| Text | section_title, heading, dim_label | The three levels under a page title |

## Sharp images

- Symbolic icons are drawn on a 16 px grid: edges on whole pixels, two pixel
  strokes, one color. Show them at a multiple of 16.
- AppIcon resamples the image to the exact pixels it covers and does it again
  when the window moves to a screen with another scale. Never hand a texture
  of another size to an image.
- Photo averages the pixels of a screenshot when it shrinks it. Show it with
  ContentFit::ScaleDown, which never enlarges it past its own size.
- Illustrations are SVG files in the icon theme, so GTK draws them at the size
  shown.
