//! The keyboard walks the app: Ctrl+Tab between the note and the explorer, arrows down the rows,
//! Enter to open the one it is on, and the list scrolls so the row is always on screen.

use metamind_app::shell::Focus;
use metamind_app::{render, App, Frame, Key};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

/// A vault with more notes than the explorer can show at once.
fn vault(notes: usize) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for i in 0..notes {
        fs::write(d.path().join(format!("Note {i:03}.md")), "text\n").unwrap();
    }
    d
}

fn frame(app: &mut App, fonts: &mut Fonts, pm: &mut Pixmap) -> Frame {
    render(app, fonts, pm, 1.0)
}

fn ctrl_tab(shift: bool) -> Key {
    let mut k = Key::new("Tab");
    k.ctrl = true;
    k.shift = shift;
    k
}

fn arrow(name: &str) -> Key {
    Key::new(name)
}

#[test]
fn ctrl_tab_gives_the_explorer_the_keys_and_escape_gives_them_back() {
    let d = vault(3);
    let mut app = App::open(d.path()).unwrap();
    app.open_note("Note 001.md");
    assert_eq!(app.focus, Focus::Editor);

    app.key(ctrl_tab(false));
    assert_eq!(app.focus, Focus::Explorer);
    // The keyboard starts on the row of the note that is open.
    let rows = app.tree_rows().to_vec();
    let at = app.explorer_sel.expect("a row is selected");
    assert_eq!(rows[at].path, "Note 001.md");

    app.key(arrow("Escape"));
    assert_eq!(app.focus, Focus::Editor);
}

#[test]
fn the_arrows_walk_the_rows_and_enter_opens_one() {
    let d = vault(4);
    let mut app = App::open(d.path()).unwrap();
    app.open_note("Note 000.md");
    app.key(ctrl_tab(false));
    let first = app.explorer_sel.unwrap();

    app.key(arrow("ArrowDown"));
    assert_eq!(app.explorer_sel, Some(first + 1), "the arrow did not move the row");
    app.key(arrow("ArrowUp"));
    assert_eq!(app.explorer_sel, Some(first));

    // Enter on a file row opens it and gives the note back its keys.
    app.key(arrow("ArrowDown"));
    let row = app.tree_rows()[app.explorer_sel.unwrap()].path.clone();
    app.key(arrow("Enter"));
    assert_eq!(app.tab().unwrap().path, row);
    assert_eq!(app.focus, Focus::Editor);
}

#[test]
fn typing_with_the_explorer_focused_is_not_a_note_edit() {
    let d = vault(3);
    let mut app = App::open(d.path()).unwrap();
    app.open_note("Note 000.md");
    let before = app.tab().unwrap().editor.buf.text().to_string();
    app.key(ctrl_tab(false));
    app.text_input("hola");
    assert_eq!(app.tab().unwrap().editor.buf.text(), before, "the list typed into the note");
}

#[test]
fn a_row_the_keyboard_reaches_is_scrolled_into_view() {
    let d = vault(200);
    let mut app = App::open(d.path()).unwrap();
    app.open_note("Note 000.md");
    app.key(ctrl_tab(false));
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(900, 500).unwrap();
    let f = frame(&mut app, &mut fonts, &mut pm);
    assert_eq!(app.scrolls.get("files").copied().unwrap_or(0.0), 0.0);

    // Walk down past what the list can show; the window would hand the frame to the app here.
    for _ in 0..40 {
        app.key(arrow("ArrowDown"));
        if let (Some(row), true) = (app.reveal_row.take(), true) {
            app.reveal_explorer(&f, row);
        }
    }
    let scrolled = app.scrolls.get("files").copied().unwrap_or(0.0);
    assert!(scrolled > 0.0, "the list never scrolled to follow the keyboard");

    // The new scroll draws the selected row inside the list's box.
    let f = frame(&mut app, &mut fonts, &mut pm);
    let files = f.dom.by_id("files").unwrap();
    let list = f.dom.nodes[files].rect;
    let row = f
        .dom
        .nodes
        .iter()
        .position(|n| n.el.classes.iter().any(|c| c == "is-selected"))
        .expect("the selected row is drawn");
    let r = f.dom.nodes[row].rect;
    assert!(r.y >= list.y - 1.0 && r.y + r.h <= list.y + list.h + 1.0, "row {r:?} outside {list:?}");
}
