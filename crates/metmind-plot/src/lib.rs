//! metmind-plot: el motor de graficación de MetMind.
//!
//! Nada de esto sabe dibujar: produce polilíneas en píxeles que el painter de la app convierte en
//! comandos. La separación es la que permite testear la matemática sin ventana.

pub mod axes;
pub mod display;
pub mod expr;
pub mod sample;

pub use axes::{format_tick, step, ticks, Axes, Tick};
pub use display::{DisplayList, Polyline};
pub use expr::{Expr, Func, PlotError};
pub use sample::{explicit_path, parametric_path, Probe, Window};
