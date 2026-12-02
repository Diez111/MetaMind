//! Ctrl+Z over a board belongs to the board.
//!
//! The keymap's `editor:undo` used to reach whatever was under the board, and a board is drawn in
//! place of a note: the command could undo an edit on a tab nobody could see. Each board keeps its
//! own history now and the routing happens before the editor's branch.

use metamind_app::{render, App, Frame, Key};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

const BOARD: &str = "%% kanban: settings\n\
{\"kanban-plugin\": \"basic\"} %%\n\
# Tablero\n\
\n\
## Pendiente\n\
- [ ] Primera\n\
- [ ] Segunda\n\
\n\
## Hecho\n\
\n";

const CANVAS: &str = "{\n\t\"nodes\": [\n\t\t{\"id\":\"a\",\"type\":\"text\",\"text\":\"Hola\",\"x\":0,\"y\":0,\"width\":240,\"height\":120}\n\t],\n\t\"edges\": []\n}\n";

fn vault() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("Tablero.md"), BOARD).unwrap();
    fs::write(d.path().join("Plano.canvas"), CANVAS).unwrap();
    fs::write(d.path().join("Nota.md"), "# Nota\n\ntexto\n").unwrap();
    d
}

fn frame(app: &mut App, fonts: &mut Fonts) -> Frame {
    let mut pm = Pixmap::new(1200, 900).unwrap();
    render(app, fonts, &mut pm, 1.0)
}

fn ctrl(key: &str) -> Key {
    let mut k = Key::parse(key).unwrap();
    k.ctrl = true;
    k
}

#[test]
fn ctrl_z_over_a_board_is_never_written_to_the_file_under_it() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("Tablero.md");
    assert!(app.kanban_active());
    // The board view is built by the frame that draws it, the way every other view is.
    let _ = frame(&mut app, &mut Fonts::new());
    assert!(app.kanban_view.is_some(), "the board did not open");

    // Nothing has happened yet, so the undo has nothing to take: the file must come out byte for
    // byte the same, which is what "the note was not touched" means on disk.
    let before = fs::read_to_string(d.path().join("Tablero.md")).unwrap();
    app.key(ctrl("z"));
    let after = fs::read_to_string(d.path().join("Tablero.md")).unwrap();
    assert_eq!(after, before, "Ctrl+Z with a board open wrote the hidden note");
    assert!(!app.kanban_view.as_ref().unwrap().can_undo(), "the board invented an edit to undo");
}

#[test]
fn a_board_undo_puts_its_own_edit_back() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("Tablero.md");
    let mut fonts = Fonts::new();
    let f = frame(&mut app, &mut fonts);

    // Check the first card the way the board does it: a press on its checkbox.
    let before = app.kanban_view.as_ref().unwrap().board.columns[0].cards.clone();
    let check = app.kanban_view.as_ref().unwrap().check_rect(0, 0).unwrap();
    app.click(&f, &mut fonts, check.x + check.w / 2.0, check.y + check.h / 2.0, false);
    let after = app.kanban_view.as_ref().unwrap().board.columns[0].cards.clone();
    assert_ne!(before, after, "the checkbox did not change the board");

    assert!(app.board_undo("editor:undo"), "the board did not take the undo");
    let back = app.kanban_view.as_ref().unwrap().board.columns[0].cards.clone();
    assert_eq!(back, before, "the undo did not put the board back");

    assert!(app.board_undo("editor:redo"), "the board did not take the redo");
    let again = app.kanban_view.as_ref().unwrap().board.columns[0].cards.clone();
    assert_eq!(again, after, "the redo did not bring the change back");
}

#[test]
fn ctrl_z_with_a_canvas_open_is_the_canvass() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("Plano.canvas");
    assert!(app.canvas_active(), "a .canvas opens as a board");
    // The board view is built by the frame that draws it.
    let _ = frame(&mut app, &mut Fonts::new());
    assert!(app.canvas_view.is_some(), "the canvas did not open");

    let before = fs::read_to_string(d.path().join("Plano.canvas")).unwrap();
    app.key(ctrl("z"));
    let after = fs::read_to_string(d.path().join("Plano.canvas")).unwrap();
    assert_eq!(after, before, "the canvas undo reached the text under the board");
    assert!(!app.canvas_view.as_ref().unwrap().can_undo(), "the canvas invented an edit to undo");
}
