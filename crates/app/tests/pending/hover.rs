//! A press answers while it is being made, and the pointer marks the node it is on.
//!
//! The frame used to mark hover by action name, and an action is shared: `open:Nota.md` is a row of
//! the tree and a link in the note, so hovering one lit the other. And nothing ever set `:active`:
//! a row went down only when whatever it started finished, which on a slow action is never.

use metamind_app::{render, App, Frame};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

fn vault() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("A.md"), "alpha\n").unwrap();
    fs::write(d.path().join("B.md"), "beta\n").unwrap();
    d
}

fn frame(app: &mut App, fonts: &mut Fonts, pm: &mut Pixmap) -> Frame {
    render(app, fonts, pm, 1.0)
}

fn rect_of(f: &Frame, action: &str) -> metamind_ui::Rect {
    let n = f.dom.nodes.iter().position(|n| n.el.action.as_deref() == Some(action));
    f.dom.nodes[n.unwrap_or_else(|| panic!("no node acts as {action}"))].rect
}

fn center(r: metamind_ui::Rect) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

#[test]
fn the_pointer_marks_the_row_it_is_on_and_not_its_twin() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("A.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(1000, 700).unwrap();
    let f = frame(&mut app, &mut fonts, &mut pm);

    let row = rect_of(&f, "open:B.md");
    let (x, y) = center(row);
    app.hover(&f, x, y);
    let under = app.hover_path.clone().expect("the pointer is on a node");
    let f = frame(&mut app, &mut fonts, &mut pm);

    // The chain the path walks is marked, and nothing off it: the other `open:` row and the note
    // share the action, so they used to light up with it.
    let mut marked = 0;
    let mut id = 0;
    for k in &under {
        assert!(f.dom.nodes[id].hover, "an ancestor of the pointer's node is not marked");
        marked += 1;
        id = f.dom.nodes[id].children[*k];
    }
    assert!(f.dom.nodes[id].hover, "the node under the pointer is not marked");
    let total = f.dom.nodes.iter().filter(|n| n.hover).count();
    assert_eq!(total, marked + 1, "nodes off the pointer's chain were marked");
}

#[test]
fn a_press_marks_the_node_until_the_button_comes_up() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("A.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(1000, 700).unwrap();
    let mut f = frame(&mut app, &mut fonts, &mut pm);

    let row = rect_of(&f, "open:B.md");
    let (x, y) = center(row);
    app.click(&f, &mut fonts, x, y, false);
    let held = app.press_path.clone().expect("the press is on a node");
    f = frame(&mut app, &mut fonts, &mut pm);
    assert!(!f.dom.nodes.iter().all(|n| !n.active), "nothing is painted as held while the button is down");
    let mut id = 0;
    for k in &held {
        id = f.dom.nodes[id].children[*k];
    }
    assert!(f.dom.nodes[id].active, "the held node is not the one under the pointer");

    app.release();
    let f = frame(&mut app, &mut fonts, &mut pm);
    assert!(f.dom.nodes.iter().all(|n| !n.active), "a node stayed held after the button came up");
}

#[test]
fn the_menu_row_under_the_pointer_is_the_selected_one() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("A.md");
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(1000, 700).unwrap();
    let f = frame(&mut app, &mut fonts, &mut pm);
    app.context_menu(&f, &mut fonts, 300.0, 200.0);
    let f = frame(&mut app, &mut fonts, &mut pm);
    let items: Vec<metamind_ui::Rect> = f
        .dom
        .nodes
        .iter()
        .filter(|n| n.el.action.as_deref().is_some_and(|a| a.starts_with("menu:")))
        .map(|n| n.rect)
        .collect();
    assert!(items.len() > 1, "the menu has rows to pick from");

    let (x, y) = center(items[1]);
    app.hover(&f, x, y);
    assert_eq!(app.menu.as_ref().and_then(|m| m.selected), Some(1));
}
