//! A press that lands twice takes the word, a third time the paragraph, and a drag that reaches the
//! edge of the note keeps selecting after the pointer stops moving. All three are the gestures a
//! reader makes on a long note, and the app used to answer the first with the same caret it put on
//! every other press.

use metamind_app::{render, App, Frame};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

const NOTE: &str = "First paragraph has three words.\n\n\
Second paragraph, a longer one, is here to be taken whole.\n\n\
Third.\n";

fn open() -> (App, tempfile::TempDir) {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("N.md"), NOTE).unwrap();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    (app, d)
}

fn frame(app: &mut App, fonts: &mut Fonts, pm: &mut Pixmap) -> Frame {
    render(app, fonts, pm, 1.0)
}

/// Where the note drew the line that starts with `text`.
fn y_of(f: &Frame, text: &str) -> f32 {
    let b = f.info.blocks.iter().find(|b| b.display.starts_with(text)).expect(text);
    f.dom.nodes[b.node].rect.y + 2.0
}

fn selected(app: &App) -> (usize, usize) {
    let s = app.tab().unwrap().editor.buf.sels[0];
    (s.start(), s.end())
}

#[test]
fn two_presses_take_the_word_and_three_the_paragraph() {
    let (mut app, _d) = open();
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 700).unwrap();
    let f = frame(&mut app, &mut fonts, &mut pm);
    let ed = f.info.editor.unwrap();
    let r = f.dom.nodes[ed].rect;
    let y = y_of(&f, "First paragraph");
    // Somewhere inside the word "three".
    let x = r.x + 150.0;

    app.click(&f, &mut fonts, x, y, false);
    let placed = selected(&app);
    assert_eq!(placed.0, placed.1, "a single press leaves a caret");

    // The second press of the chain: same spot, inside the window.
    app.click(&f, &mut fonts, x, y, false);
    let word = selected(&app);
    assert!(word.1 > word.0, "the second press selected nothing");
    let text = app.tab().unwrap().editor.buf.slice(word.0, word.1).to_string();
    assert!(!text.trim().is_empty() && !text.contains('\n'), "the word was {text:?}");
    assert!(!text.contains(' '), "a word with spaces in it: {text:?}");

    // The third: the whole paragraph around it.
    app.click(&f, &mut fonts, x, y, false);
    let para = selected(&app);
    let text = app.tab().unwrap().editor.buf.slice(para.0, para.1).to_string();
    assert!(text.contains("First paragraph"), "the paragraph was {text:?}");
    assert!(!text.contains("Second"), "the paragraph ran into the next one: {text:?}");
}

#[test]
fn a_parked_drag_at_the_edge_keeps_selecting() {
    let (mut app, _d) = open();
    // A note taller than the window, so the drag has somewhere to go.
    let long: String = (0..120).map(|i| format!("Line {i} of the note.\n\n")).collect();
    let root = app.store.root.clone();
    fs::write(root.join("Long.md"), long).unwrap();
    app.open_note("Long.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 500).unwrap();
    let mut f = frame(&mut app, &mut fonts, &mut pm);
    let ed = f.info.editor.unwrap();
    let r = f.dom.nodes[ed].rect;

    // Press near the top, then drag into the bottom band and leave the pointer there.
    app.click(&f, &mut fonts, r.x + 60.0, r.y + 30.0, false);
    app.drag(&f, &mut fonts, r.x + 60.0, r.y + r.h - 6.0);
    assert!(app.autoscroll.is_some(), "the drag did not park at the edge");
    let before = selected(&app).1;

    // Each frame the window would draw: extend, then scroll.
    for _ in 0..6 {
        app.autoscroll_extend(&f, &mut fonts);
        let moved = app.autoscroll_step(&f);
        f = frame(&mut app, &mut fonts, &mut pm);
        if !moved {
            break;
        }
    }
    let after = selected(&app).1;
    assert!(after > before, "the selection did not grow: {before} -> {after}");

    // Letting go ends the gesture, and the note stops moving on its own.
    app.release();
    assert!(app.autoscroll.is_none());
}
