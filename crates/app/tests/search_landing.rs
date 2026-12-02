//! Searching is typing: the list arrives once the word is finished, and a result puts the caret on
//! what it found instead of at the top of the note.

use metamind_app::shell::Focus;
use metamind_app::{render, App, Frame, Key};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

fn vault() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("Uno.md"), "# Uno\n\nEl faro de la costa alumbra de noche.\n").unwrap();
    fs::write(d.path().join("Dos.md"), "# Dos\n\nOtra nota que habla del mar.\n").unwrap();
    fs::write(d.path().join("Tres.md"), "# Tres\n\nNada que ver.\n").unwrap();
    d
}

fn frame(app: &mut App, fonts: &mut Fonts, pm: &mut Pixmap) -> Frame {
    render(app, fonts, pm, 1.0)
}

/// Put the search field in front, the way the sidebar does.
fn start_search(app: &mut App) {
    app.focus = Focus::Search;
    app.search_query.clear();
    app.search_results.clear();
}

#[test]
fn typing_runs_the_search_without_pressing_enter() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(1000, 700).unwrap();
    start_search(&mut app);

    app.text_input("faro");
    assert!(app.search_results.is_empty(), "the search ran on the first letter");
    // The frame after the pause is what runs it: a test does not wait, so it asks for the search
    // with a time past the debounce.
    app.step_search(u64::MAX);
    assert_eq!(app.search_results.len(), 1, "the search did not land on the one note that has it");
    assert_eq!(app.search_results[0].path, "Uno.md");
}

#[test]
fn a_result_puts_the_caret_on_the_match() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(1000, 700).unwrap();
    start_search(&mut app);
    app.text_input("faro");
    app.step_search(u64::MAX);
    let hit = app.search_results[0].snippets[0].at;
    assert!(hit > 0, "the result points at the start of the note");

    let f = frame(&mut app, &mut fonts, &mut pm);
    let row = f
        .dom
        .nodes
        .iter()
        .position(|n| n.el.action.as_deref().is_some_and(|a| a.starts_with("open-at:")))
        .expect("the snippet is a target");
    let r = f.dom.nodes[row].rect;
    app.click(&f, &mut fonts, r.x + 8.0, r.y + r.h / 2.0, false);

    assert_eq!(app.tab().unwrap().path, "Uno.md");
    let sel = app.tab().unwrap().editor.buf.sels[0];
    assert_eq!(sel.head, hit, "the caret is not where the match is");
    assert!(app.tab().unwrap().caret_jump, "the note will not scroll to the caret");
}

#[test]
fn a_backspace_asks_for_a_new_search() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    let mut fonts = Fonts::new();
    let mut pm = Pixmap::new(1000, 700).unwrap();
    start_search(&mut app);
    app.text_input("farox");
    app.step_search(u64::MAX);
    assert!(app.search_results.is_empty());

    app.key(Key::new("Backspace"));
    assert!(app.search_due.is_some(), "deleting a letter did not ask for a new search");
    app.step_search(u64::MAX);
    assert_eq!(app.search_results.len(), 1);
    let _ = frame(&mut app, &mut fonts, &mut pm);
}
