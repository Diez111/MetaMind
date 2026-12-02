//! Closing a tab never fails in silence.
//!
//! A pinned tab stays open and a note that could not be written stays too — and both used to say
//! nothing at all, so the × looked like it had worked. A close that worked leaves a notice with the
//! way back, which is the same command the palette runs.

use metamind_app::{render, App};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

fn vault() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("A.md"), "alpha\n").unwrap();
    fs::write(d.path().join("B.md"), "beta\n").unwrap();
    d
}

fn frame(app: &mut App, fonts: &mut Fonts) -> metamind_app::Frame {
    let mut pm = Pixmap::new(1000, 700).unwrap();
    render(app, fonts, &mut pm, 1.0)
}

#[test]
fn closing_a_tab_says_so_and_offers_the_way_back() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("A.md");
    app.open_note("B.md");
    assert_eq!(app.tabs.len(), 2);

    app.close_tab_or_say(1);
    assert_eq!(app.tabs.len(), 1, "the tab did not close");
    let notice = app.notice.clone().expect("a close says so");
    assert!(notice.contains('B'), "the notice does not name the note: {notice}");
    let (label, action) = app.notice_action.clone().expect("the notice offers a way back");
    assert_eq!(action, "workspace:undo-close-pane");

    // The notice's action is a target of its own in the frame.
    let mut fonts = Fonts::new();
    let f = frame(&mut app, &mut fonts);
    let target = f.dom.nodes.iter().find(|n| n.el.action.as_deref() == Some("workspace:undo-close-pane"));
    assert!(target.is_some_and(|n| n.el.classes.iter().any(|c| c == "notice-action")), "the label is not drawn");
    assert_eq!(label, "Deshacer");

    // Running it reopens the note.
    app.run("workspace:undo-close-pane");
    assert_eq!(app.tab().unwrap().path, "B.md", "the way back did not reopen the note");
}

#[test]
fn a_pinned_tab_explains_why_it_stays() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("A.md");
    app.run("tab:toggle-pin:0");
    assert!(app.tabs[0].pinned, "the tab did not pin");

    let why = app.close_tab(0).expect_err("a pinned tab closed");
    assert!(why.contains("anclada"), "the reason does not say what to do: {why}");

    app.close_tab_or_say(0);
    assert_eq!(app.tabs.len(), 1, "the pinned tab was closed anyway");
    assert!(app.notice.as_ref().is_some_and(|n| n.contains("anclada")), "the refusal is silent");
    assert!(app.notice_action.is_none(), "a refusal offers a way back to a close that did not happen");
}

#[test]
fn closing_a_missing_tab_is_a_reason_not_a_panic() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("A.md");
    assert!(app.close_tab(9).is_err());
}
