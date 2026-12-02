//! metmind-plot: el motor de graficación de MetMind.
//!
//! Nada de esto sabe dibujar: produce listas de polilíneas en píxeles que el painter de la app
//! convierte en comandos. La separación es la que permite testear la matemática sin ventana.
//!
//! El contrato está en `docs/GRAPHER-CONTRACT.md` y `docs/grapher-41/CONTRACT.md`.

pub mod expr;

pub use expr::{Expr, Func, PlotError};
