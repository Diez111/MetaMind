//! The pointer says what a press will do: an I-beam over the note, a hand over something that
//! acts, a double arrow over a divider and a grab over a scrollbar. It used to be one boolean —
//! arrow or hand — so a divider and a note promised the same thing.

use metamind_app::cursor::Cursor;
use metamind_app::{render, App, Frame};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

/// A note long enough to carry a bar and enough text to be a target.
fn long_note(dir: &std::path::Path) {
    let text: String = (0..300).map(|i| format!("Paragraph {i}\n\n")).collect();
    fs::write(dir.join("N.md"), text).unwrap();
}

fn frame(app: &mut App, fonts: &mut Fonts, pm: &mut Pixmap) -> Frame {
    render(app, fonts, pm, 1.0)
}

/// The rect of the first node whose action is exactly `action`.
fn rect_of(f: &Frame, action: &str) -> metamind_ui::Rect {
    let n = f.dom.nodes.iter().position(|n| n.el.action.as_deref() == Some(action));
    f.dom.nodes[n.unwrap_or_else(|| panic!("no node acts as {action}"))].rect
}

/// The rect of the first node whose action starts with `prefix`, with `class` when it is given.
fn rect_acting(f: &Frame, prefix: &str, class: Option<&str>) -> metamind_ui::Rect {
    let n = f.dom.nodes.iter().position(|n| {
        n.el.action.as_deref().is_some_and(|a| a.starts_with(prefix))
            && class.is_none_or(|c| n.el.classes.iter().any(|k| k == c))
    });
    f.dom.nodes[n.unwrap_or_else(|| panic!("no node acts as {prefix}"))].rect
}

#[test]
fn the_note_is_an_i_beam_and_a_row_of_the_tree_is_a_hand() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 700).unwrap();
    let f = frame(&mut app, &mut fonts, &mut pm);

    let note = f.info.editor.expect("the note has a view");
    let r = f.dom.nodes[note].rect;
    let (x, y) = (r.x + r.w / 2.0, r.y + 40.0);
    app.hover(&f, x, y);
    assert_eq!(app.cursor_at(&f, x, y), Cursor::Text, "the note takes a caret");

    let row = rect_of(&f, "open:N.md");
    let (rx, ry) = (row.x + 20.0, row.y + row.h / 2.0);
    app.hover(&f, rx, ry);
    assert_eq!(app.cursor_at(&f, rx, ry), Cursor::Pointer, "a file row opens");

    // The bar is inside the note's box but is not the note: the grab wins over the I-beam.
    let rail = f.dom.scroll_rail(note).expect("a note that does not fit has a bar");
    let (bx, by) = (rail.grab.x + 2.0, rail.thumb.y + 4.0);
    assert_eq!(app.cursor_at(&f, bx, by), Cursor::Grab);
}

#[test]
fn a_divider_says_which_way_it_drags() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    app.run("workspace:split-vertical");
    app.run("workspace:split-horizontal");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(1200, 800).unwrap();
    let f = frame(&mut app, &mut fonts, &mut pm);

    // A vertical handle divides columns: it drags left and right.
    let cols = rect_acting(&f, "pane-resize:", Some("mod-vertical"));
    let (cx, cy) = (cols.x + cols.w / 2.0, cols.y + cols.h / 2.0);
    assert_eq!(app.cursor_at(&f, cx, cy), Cursor::EwResize);

    // A horizontal one divides rows: it drags up and down.
    let rows = rect_acting(&f, "pane-resize:", Some("mod-horizontal"));
    let (rx, ry) = (rows.x + rows.w / 2.0, rows.y + rows.h / 2.0);
    assert_eq!(app.cursor_at(&f, rx, ry), Cursor::NsResize);

    // The edge of the sidebar is the same gesture as a column edge.
    let side = rect_of(&f, "side-resize:left");
    let (sx, sy) = (side.x + side.w / 2.0, side.y + 100.0);
    assert_eq!(app.cursor_at(&f, sx, sy), Cursor::EwResize);
}

#[test]
fn the_bar_is_grabbed_and_then_held() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 700).unwrap();
    let f = frame(&mut app, &mut fonts, &mut pm);
    let ed = f.info.editor.unwrap();
    let rail = f.dom.scroll_rail(ed).unwrap();
    let (x, y) = (rail.grab.x + 2.0, rail.thumb.y + 4.0);

    assert_eq!(app.cursor_at(&f, x, y), Cursor::Grab);
    app.click(&f, &mut fonts, x, y, false);
    assert_eq!(app.cursor_at(&f, x, y), Cursor::Grabbing, "a bar held says so");
    app.release();
    assert_eq!(app.cursor_at(&f, x, y), Cursor::Grab);
}

#[test]
fn plain_space_is_the_arrow() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 700).unwrap();
    let f = frame(&mut app, &mut fonts, &mut pm);
    // The status bar has no action and no text to put a caret in.
    let bar = f.dom.nodes.iter().position(|n| n.el.classes.iter().any(|c| c == "status-bar"));
    let r = f.dom.nodes[bar.unwrap()].rect;
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    app.hover(&f, x, y);
    assert_eq!(app.cursor_at(&f, x, y), Cursor::Default);
}
