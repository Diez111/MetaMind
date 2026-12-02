//! The bar of a scroller is a control: its thumb is grabbed, its track pages, and neither of them
//! is the note's text. These are the gestures the window used to miss — a press on the bar fell
//! through to `offset_at` and moved the caret.

use metamind_app::{render, App};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

/// A note long enough to carry a bar worth dragging.
fn long_note(dir: &std::path::Path) {
    let text: String = (0..300).map(|i| format!("Paragraph {i}\n\n")).collect();
    fs::write(dir.join("N.md"), text).unwrap();
}

fn y_of(frame: &metamind_app::Frame, text: &str) -> Option<f32> {
    let b = frame.info.blocks.iter().find(|b| b.display == text)?;
    Some(frame.dom.nodes[b.node].rect.y)
}

#[test]
fn the_thumb_is_a_target_of_its_own() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 700).unwrap();
    let frame = render(&mut app, &mut fonts, &mut pm, 1.0);

    let ed = frame.info.editor.expect("the note has a view");
    let rail = frame.dom.scroll_rail(ed).expect("a note that does not fit has a bar");
    // What the pointer can grab is wider than what the frame paints, but stays inside the box.
    assert!(rail.grab.w >= 10.0, "the grab band is {} px wide", rail.grab.w);
    assert!(rail.thumb.w <= rail.grab.w);
    let r = frame.dom.nodes[ed].rect;
    assert!(rail.grab.x + rail.grab.w <= r.x + r.w + 0.01);
    // Above the bar there is no bar: the middle of the note is the note.
    assert!(frame.dom.scroll_rail_at(r.x + r.w / 2.0, r.y + 40.0).is_none());
}

#[test]
fn grabbing_the_thumb_scrolls_the_note_and_leaves_the_caret_alone() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 700).unwrap();
    let mut frame = render(&mut app, &mut fonts, &mut pm, 1.0);

    let ed = frame.info.editor.unwrap();
    let rail = frame.dom.scroll_rail(ed).unwrap();
    let (x, y) = (rail.grab.x + 2.0, rail.thumb.y + 4.0);
    let before = app.tab().unwrap().editor.buf.sels[0];
    let top = y_of(&frame, "Paragraph 5").unwrap();

    app.click(&frame, &mut fonts, x, y, false);
    assert!(app.scroll_drag.is_some(), "the press grabbed the bar");
    // The bar is not the text: the caret and its selection are exactly where they were.
    let after = app.tab().unwrap().editor.buf.sels[0];
    assert_eq!((before.anchor, before.head), (after.anchor, after.head), "the press moved the caret");

    // Dragging the thumb to the middle of its track takes the note with it.
    let to = rail.grab.y + (rail.track_h - rail.thumb.h) * 0.5;
    app.drag(&frame, &mut fonts, x, to);
    frame = render(&mut app, &mut fonts, &mut pm, 1.0);
    let moved = y_of(&frame, "Paragraph 5");
    assert!(moved.is_none_or(|y| y < top - 500.0), "the note did not follow the bar: {top} -> {moved:?}");
    assert!(app.tab().unwrap().top_block > 5);

    // Letting go ends the gesture: the pointer moving on its own does nothing more.
    app.release();
    assert!(app.scroll_drag.is_none());
    let at = app.tab().unwrap().top_block;
    app.drag(&frame, &mut fonts, x, rail.grab.y + 20.0);
    assert_eq!(app.tab().unwrap().top_block, at);
}

#[test]
fn a_press_on_the_track_pages_and_shift_jumps_to_the_spot() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 700).unwrap();
    let mut frame = render(&mut app, &mut fonts, &mut pm, 1.0);
    let ed = frame.info.editor.unwrap();
    let rail = frame.dom.scroll_rail(ed).unwrap();
    let x = rail.grab.x + 2.0;

    // Below the thumb, a plain press pages down about a screen: the first block of the note goes.
    let below = rail.thumb.y + rail.thumb.h + 30.0;
    app.click(&frame, &mut fonts, x, below, false);
    frame = render(&mut app, &mut fonts, &mut pm, 1.0);
    assert!(app.tab().unwrap().top_block > 0, "a press on the track pages");
    assert!(y_of(&frame, "Paragraph 5").is_none_or(|y| y < 0.0));

    // Shift jumps: a press near the end of the track puts the end of the note on screen.
    app.release();
    let near_end = rail.grab.y + rail.track_h - 12.0;
    app.click(&frame, &mut fonts, x, near_end, true);
    frame = render(&mut app, &mut fonts, &mut pm, 1.0);
    assert!(app.tab().unwrap().top_block > 200, "shift did not jump: {}", app.tab().unwrap().top_block);
    assert!(y_of(&frame, "Paragraph 5").is_none(), "the top of the note is still on screen");
}

#[test]
fn the_bar_of_a_list_moves_that_list() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..120 {
        fs::write(d.path().join(format!("Note {i}.md")), "x\n").unwrap();
    }
    let mut app = App::open(d.path()).unwrap();
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 700).unwrap();
    let mut frame = render(&mut app, &mut fonts, &mut pm, 1.0);
    let files = frame.dom.by_id("files").expect("the explorer is open");
    let rail = frame.dom.scroll_rail(files).expect("a tree of 120 rows has a bar");
    assert_eq!(app.scrolls.get("files").copied().unwrap_or(0.0), 0.0);

    app.click(&frame, &mut fonts, rail.grab.x + 2.0, rail.thumb.y + 4.0, false);
    app.drag(&frame, &mut fonts, rail.grab.x + 2.0, rail.grab.y + rail.track_h - 40.0);
    frame = render(&mut app, &mut fonts, &mut pm, 1.0);
    assert!(app.scrolls["files"] > 0.0, "the tree did not follow its bar");
    assert!(frame.dom.nodes[files].scroll_y > 0.0);
}

#[test]
fn the_pointer_on_the_bar_widens_it() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 700).unwrap();
    let mut frame = render(&mut app, &mut fonts, &mut pm, 1.0);
    let ed = frame.info.editor.unwrap();
    let rail = frame.dom.scroll_rail(ed).unwrap();

    assert!(app.hover(&frame, rail.grab.x + 2.0, rail.thumb.y + 4.0));
    assert_eq!(app.scroll_hover, Some(ed));
    assert!(app.hover_action.as_deref() == Some("scroll:drag"));
    frame = render(&mut app, &mut fonts, &mut pm, 1.0);
    assert_eq!(frame.dom.scrollbar_hot, Some(ed));

    // Off the bar the widening goes away, and so does the hint.
    assert!(app.hover(&frame, frame.dom.nodes[ed].rect.x + 40.0, rail.grab.y + 40.0));
    assert!(app.scroll_hover.is_none());
}
