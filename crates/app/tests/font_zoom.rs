//! The note font size moves the text at once, and the reader keeps their place.
//!
//! Block heights are measured while the note is laid out, so a bigger font used to leave the scroll
//! pointing at the old heights until a full pass re-measured them: the note jumped, and a long note
//! went back to the top. The measured heights now scale by the same factor the text did.

use metamind_app::{render, App};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

fn long_note(dir: &std::path::Path) {
    let text: String = (0..200).map(|i| format!("Line {i} of the note.\n\n")).collect();
    fs::write(dir.join("N.md"), text).unwrap();
}

fn frame(app: &mut App, fonts: &mut Fonts) -> metamind_app::Frame {
    let mut pm = Pixmap::new(900, 600).unwrap();
    render(app, fonts, &mut pm, 1.0)
}

#[test]
fn changing_the_font_size_keeps_the_note_where_it_was() {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let mut f = frame(&mut app, &mut fonts);

    // Scroll down the note with its bar.
    let ed = f.info.editor.unwrap();
    let rail = f.dom.scroll_rail(ed).expect("the note does not fit");
    let target = rail.grab.y + (rail.track_h - rail.thumb.h) * 0.4;
    app.click(&f, &mut fonts, rail.grab.x + 2.0, target, true);
    app.release();
    f = frame(&mut app, &mut fonts);
    let top = app.tab().unwrap().top_block;
    assert!(top > 3, "the note did not scroll: {top}");

    // Growing the text scales what was measured instead of throwing it away.
    let before = app.tab().unwrap().extent.total();
    let before_px = app.font_px;
    app.set_font_px(before_px * 1.5);
    let after = app.tab().unwrap().extent.total();
    assert!((after - before * 1.5).abs() < 1.0, "{before} -> {after}");
    assert_eq!(app.tab().unwrap().top_block, top, "the note jumped when the text grew");

    // The same size asks for nothing: a setting re-applied is not a scroll.
    app.set_font_px(before_px * 1.5);
    assert!((app.tab().unwrap().extent.total() - after).abs() < 0.01);
}
