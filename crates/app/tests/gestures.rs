//! A gesture that loses its window.
//!
//! Alt-tab, a lock screen, a window that closes: the button-up never arrives, so a drag started
//! with the left button would outlive the pointer that made it and keep moving an element nobody
//! is holding. These are the App-level guarantees the window leans on when the focus goes away.

use metamind_app::cursor::Cursor;
use metamind_app::{render, App, Frame};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

fn long_note(dir: &std::path::Path) {
    let text: String = (0..300).map(|i| format!("Paragraph {i}\n\n")).collect();
    fs::write(dir.join("N.md"), text).unwrap();
}

fn rect_of(f: &Frame, action: &str) -> metamind_ui::Rect {
    let n = f.dom.nodes.iter().position(|n| n.el.action.as_deref() == Some(action));
    f.dom.nodes[n.unwrap_or_else(|| panic!("no node acts as {action}"))].rect
}

#[test]
fn a_lost_focus_drops_the_bar_and_the_note_stays_put() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 700).unwrap();
    let mut f = render(&mut app, &mut fonts, &mut pm, 1.0);

    let ed = f.info.editor.unwrap();
    let rail = f.dom.scroll_rail(ed).unwrap();
    let (x, y) = (rail.grab.x + 2.0, rail.thumb.y + 4.0);
    app.click(&f, &mut fonts, x, y, false);
    assert!(app.scroll_drag.is_some(), "the press grabbed the bar");

    // The window lost the focus with the button still down.
    app.cancel_gestures();
    assert!(app.scroll_drag.is_none());
    assert_eq!(app.cursor_at(&f, x, y), Cursor::Grab, "nothing is held any more");

    // A move in another window does not scroll this note.
    let at = app.tab().unwrap().top_block;
    f = render(&mut app, &mut fonts, &mut pm, 1.0);
    app.drag(&f, &mut fonts, x, rail.grab.y + rail.track_h - 8.0);
    assert_eq!(app.tab().unwrap().top_block, at, "the note followed a drag nobody holds");
}

#[test]
fn a_lost_focus_drops_a_sidebar_edge_without_resizing_it() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(1000, 700).unwrap();
    let f = render(&mut app, &mut fonts, &mut pm, 1.0);

    let edge = rect_of(&f, "side-resize:left");
    let (x, y) = (edge.x + edge.w / 2.0, edge.y + 120.0);
    app.click(&f, &mut fonts, x, y, false);
    assert!(app.side_drag.is_some(), "the press grabbed the edge");
    let width = app.left_w;

    app.cancel_gestures();
    assert!(app.side_drag.is_none());
    assert_eq!(app.left_w, width, "the width moved after the gesture was dropped");
}

#[test]
fn leaving_the_window_ends_the_hover_and_the_widened_bar() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 700).unwrap();
    let f = render(&mut app, &mut fonts, &mut pm, 1.0);

    let ed = f.info.editor.unwrap();
    let rail = f.dom.scroll_rail(ed).unwrap();
    let (x, y) = (rail.grab.x + 2.0, rail.thumb.y + 4.0);
    assert!(app.hover(&f, x, y));
    assert_eq!(app.scroll_hover, Some(ed));

    app.pointer_left();
    assert!(app.scroll_hover.is_none(), "the bar stayed widened off the window");
    assert!(app.hover_action.is_none());
}
