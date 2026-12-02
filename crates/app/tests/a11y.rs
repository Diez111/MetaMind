//! Accessibility that can be measured: the contrast of the scrollbar against what it sits on, and
//! the size of the small targets a pointer has to hit.

use metamind_app::{render, App, Frame};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

fn note(dir: &std::path::Path) -> String {
    let text: String = (0..200).map(|i| format!("Paragraph {i}\n\n")).collect();
    fs::write(dir.join("N.md"), text).unwrap();
    "N.md".to_string()
}

fn frame(app: &mut App, fonts: &mut Fonts) -> Frame {
    let mut pm = Pixmap::new(1000, 700).unwrap();
    render(app, fonts, &mut pm, 1.0)
}

/// WCAG relative luminance of an 8-bit channel.
fn lin(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.039_28 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(c: theme_engine::Color) -> f32 {
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// The contrast ratio of a translucent colour over an opaque one.
fn contrast(over: theme_engine::Color, under: theme_engine::Color) -> f32 {
    let a = over.a as f32 / 255.0;
    let mix = |o: u8, u: u8| ((o as f32 * a) + (u as f32 * (1.0 - a))).round() as u8;
    let fg = theme_engine::Color { r: mix(over.r, under.r), g: mix(over.g, under.g), b: mix(over.b, under.b), a: 255 };
    let (l1, l2) = (luminance(fg), luminance(under));
    let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[test]
fn the_bar_is_visible_against_the_note_in_both_themes() {
    let d = tempfile::tempdir().unwrap();
    let name = note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note(&name);
    let mut fonts = Fonts::new();
    for dark in [true, false] {
        app.set_system_dark(Some(dark));
        let f = frame(&mut app, &mut fonts);
        let root = &f.dom.nodes[0];
        let thumb = root.computed.var("--scrollbar-thumb").expect("the scheme sets a thumb");
        let bg = root.computed.var("--background-primary").expect("the scheme sets a background");
        let thumb = theme_engine::parse_color(&thumb).expect("a colour");
        let bg = theme_engine::parse_color(&bg).expect("a colour");
        let ratio = contrast(thumb, bg);
        // WCAG 1.4.11: a control that has to be seen needs 3:1 against what is next to it.
        assert!(ratio >= 3.0, "the bar is {ratio:.2}:1 against the note in the dark={dark} scheme");
    }
}

#[test]
fn the_small_targets_are_at_least_24_px() {
    let d = tempfile::tempdir().unwrap();
    let name = note(d.path());
    let mut app = App::open(d.path()).unwrap();
    app.open_note(&name);
    // The checkbox lives in Ajustes: the frame that has to carry a 24 px target is the panel's.
    app.run("app:open-settings");
    let mut fonts = Fonts::new();
    let f = frame(&mut app, &mut fonts);

    for class in ["clickable-icon", "workspace-tab-header-inner-close-button", "checkbox-container"] {
        // A control that is not laid out (display: none, a tab that is not the active one) is
        // not something a pointer can miss: only the ones with a box are targets.
        let found: Vec<&metamind_ui::dom::Node> = f
            .dom
            .nodes
            .iter()
            .filter(|n| n.el.classes.iter().any(|c| c == class) && (n.rect.w > 0.0 || n.rect.h > 0.0))
            .collect();
        assert!(!found.is_empty(), "no node wears .{class}");
        for n in found {
            assert!(
                n.rect.h >= 23.5 && n.rect.w >= 23.5,
                ".{class} is {:.0}x{:.0}, under the 24 px a pointer needs",
                n.rect.w,
                n.rect.h
            );
        }
    }
}
