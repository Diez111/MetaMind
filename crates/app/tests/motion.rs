//! Movimiento de los overlays: entrada y salida de la paleta.

use metamind_app::App;
use std::fs;

#[test]
fn la_paleta_se_va_con_su_reloj() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("N.md"), "hola\n").unwrap();
    let mut app = App::open(d.path()).unwrap();

    app.run("command-palette:open");
    assert!(app.prompt_open, "la paleta queda abierta");

    app.run("prompt:dismiss");
    assert!(!app.prompt_open, "cerrada para la entrada de teclado");
    assert!(app.prompt.is_some(), "el dato sigue para poder animar la salida");

    // Con los relojes asentados, el próximo comando limpia el dato.
    app.anims.settle();
    app.run("noop");
    assert!(app.prompt.is_none(), "la salida terminó y el dato se fue");
}
