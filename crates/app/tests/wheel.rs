//! The wheel says four things at once — how far, which axis, how precise, what is held — and the
//! app used to hear only the first. An open menu under the pointer closed on the very wheel that
//! was trying to read it, and a trackpad's pixels were scaled twice.

use metamind_app::menu::Menu;
use metamind_app::{render, App, Frame, WheelInput};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

fn long_note(dir: &std::path::Path) {
    let text: String = (0..300).map(|i| format!("Paragraph {i}\n\n")).collect();
    fs::write(dir.join("N.md"), text).unwrap();
}

fn setup() -> (App, Fonts, Pixmap) {
    let d = tempfile::tempdir().unwrap();
    long_note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    // The vault outlives the temp dir only for the length of the test.
    std::mem::forget(d);
    (app, Fonts::new(), Pixmap::new(900, 700).unwrap())
}

fn frame(app: &mut App, fonts: &mut Fonts, pm: &mut Pixmap) -> Frame {
    render(app, fonts, pm, 1.0)
}

#[test]
fn the_wheel_over_an_open_menu_reads_it_instead_of_closing_it() {
    let (mut app, mut fonts, mut pm) = setup();
    app.menu = Some(Menu { x: 120.0, y: 120.0, items: Vec::new(), selected: None });
    let f = frame(&mut app, &mut fonts, &mut pm);
    let menu = f.dom.by_id("menu").expect("the menu is drawn with an id");
    let r = f.dom.nodes[menu].rect;

    // Over the menu: it stays open.
    app.wheel(&f, r.x + r.w / 2.0, r.y + 4.0, 3.0);
    assert!(app.menu.is_some(), "the wheel closed the menu it was pointing at");

    // Away from it: the wheel is the window's, and the menu goes.
    app.wheel(&f, 600.0, 600.0, 3.0);
    assert!(app.menu.is_none(), "a wheel far from the menu should close it");
}

#[test]
fn a_sideways_swipe_is_not_a_vertical_scroll() {
    let (mut app, mut fonts, mut pm) = setup();
    let f = frame(&mut app, &mut fonts, &mut pm);
    let ed = f.info.editor.unwrap();
    let r = f.dom.nodes[ed].rect;
    let (x, y) = (r.x + r.w / 2.0, r.y + 60.0);

    let before = app.tab().unwrap().top_block;
    app.wheel_input(&f, x, y, WheelInput { h_lines: 6.0, ..WheelInput::default() });
    assert_eq!(app.tab().unwrap().top_block, before, "a horizontal swipe scrolled the note down");
    assert_eq!(app.tab().unwrap().scroll_px, 0.0);
}

#[test]
fn a_trackpad_moves_the_content_as_far_as_the_fingers() {
    let (mut app, mut fonts, mut pm) = setup();
    let f = frame(&mut app, &mut fonts, &mut pm);
    let ed = f.info.editor.unwrap();
    let r = f.dom.nodes[ed].rect;
    let (x, y) = (r.x + r.w / 2.0, r.y + 60.0);

    // 20 px of fingers is half a wheel line, and half a wheel line is 20 px of content: no
    // double scaling. A pixel-precise event is not eased, so the number is exact here.
    app.wheel_input(
        &f,
        x,
        y,
        WheelInput { lines: 20.0 / metamind_app::shell::SCROLL_LINE, precise: true, ..WheelInput::default() },
    );
    assert!((app.tab().unwrap().scroll_px - 20.0).abs() < 0.01, "moved {:.2} px", app.tab().unwrap().scroll_px);
}

#[test]
fn a_notch_is_still_three_rows() {
    let (mut app, mut fonts, mut pm) = setup();
    let f = frame(&mut app, &mut fonts, &mut pm);
    let ed = f.info.editor.unwrap();
    let r = f.dom.nodes[ed].rect;
    let (x, y) = (r.x + r.w / 2.0, r.y + 60.0);

    // A notched wheel is eased in, so the travel lands over the next frames: what the notch means
    // is what was asked for, and it is a screen's worth after the frames run.
    app.wheel(&f, x, y, 3.0);
    let asked = app.tab().unwrap().scroll_pending + app.tab().unwrap().scroll_px;
    assert!((asked - 120.0).abs() < 0.01, "a notch asked for {asked} px");
}
