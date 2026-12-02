//! metmind-plot: el motor de graficación de MetMind.
//!
//! Nada de esto sabe dibujar: produce polilíneas en píxeles que el painter de la app convierte en
//! comandos. La separación es la que permite testear la matemática sin ventana.

pub mod axes;
pub mod display;
pub mod expr;
pub mod implicit;
pub mod sample;
pub mod source;

pub use axes::{format_tick, step, ticks, Axes, Tick};
pub use display::{DisplayList, Polyline};
pub use expr::{Expr, Func, PlotError};
pub use implicit::contour;
pub use sample::{explicit_path, parametric_path, Probe, Window};
pub use source::{parse as parse_source, Row, Source, PALETTE};
