//! El bloque plot en la nota y su vista a pantalla completa.

use metamind_app::{render, App, Frame};
use metamind_ui::{Fonts, Pixmap};
use std::fs;

/// El fence, sin escribirlo literal: tres acentos graves.
const F: &str = "\u{60}\u{60}\u{60}";

fn vault() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let text = format!("# Graf\n\n{F}plot\nwindow: -6, 6, -3, 3\ny = sin(x)\ny = x/2\n{F}\n\nFin.\n");
    fs::write(d.path().join("G.md"), text).unwrap();
    d
}

fn frame(app: &mut App, fonts: &mut Fonts) -> Frame {
    let mut pm = Pixmap::new(1000, 700).unwrap();
    render(app, fonts, &mut pm, 1.0)
}

#[test]
fn el_bloque_pinta_y_su_clic_abre_el_zoom() {
    let d = vault();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("G.md");
    let mut fonts = Fonts::new();
    let f = frame(&mut app, &mut fonts);

    let block = f
        .dom
        .nodes
        .iter()
        .find(|n| n.el.classes.iter().any(|c| c == "plot-block"))
        .expect("el bloque plot se dibuja");
    assert!(block.rect.h > 200.0, "reserva alto para el gráfico: {}", block.rect.h);
    assert_eq!(block.el.action.as_deref(), Some("plot:zoom"));
    assert!(!block.draw.is_empty(), "pinta ejes, marcas y curvas");

    // La vista grande usa el mismo dibujo con la caja de la ventana.
    app.plot_zoom = Some("y=sin(x)".to_string());
    let f = frame(&mut app, &mut fonts);
    let zoom = f
        .dom
        .nodes
        .iter()
        .find(|n| n.el.classes.iter().any(|c| c == "diagram-zoom"))
        .expect("el zoom del plot se dibuja");
    assert!(!zoom.draw.is_empty(), "el zoom pinta las curvas");
}

#[test]
fn sin_bloque_plot_no_hay_zoom() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("N.md"), "Solo texto.\n").unwrap();
    let mut app = App::open(d.path()).unwrap();
    app.open_note("N.md");
    let mut fonts = Fonts::new();
    let f = frame(&mut app, &mut fonts);
    assert!(f.dom.nodes.iter().all(|n| !n.el.classes.iter().any(|c| c == "plot-block")));
}
