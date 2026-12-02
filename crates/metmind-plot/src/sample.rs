//! Muestreo: de una expresión a polilíneas en píxeles, con refinamiento donde la curva dobla.

use crate::expr::Expr;

/// La ventana matemática que se está mirando.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

impl Window {
    pub fn new(x0: f64, x1: f64, y0: f64, y1: f64) -> Window {
        Window { x0, x1, y0, y1 }
    }

    /// El punto matemático a píxeles del área.
    pub fn to_px(&self, x: f64, y: f64, area: [f32; 4]) -> [f32; 2] {
        let dx = (self.x1 - self.x0).abs().max(1e-12);
        let dy = (self.y1 - self.y0).abs().max(1e-12);
        let fx = (x - self.x0) / dx;
        let fy = (y - self.y0) / dy;
        [area[0] + area[2] * fx as f32, area[1] + area[3] * (1.0 - fy) as f32]
    }

    /// Los píxeles del área a un punto matemático.
    pub fn from_px(&self, px: f32, py: f32, area: [f32; 4]) -> [f64; 2] {
        let fx = ((px - area[0]) / area[2].max(1e-6)) as f64;
        let fy = 1.0 - ((py - area[1]) / area[3].max(1e-6)) as f64;
        [self.x0 + (self.x1 - self.x0) * fx, self.y0 + (self.y1 - self.y0) * fy]
    }

    /// La ventana que encierra esos puntos con un margen relativo.
    pub fn fit(points: &[Vec<[f32; 2]>], _area: [f32; 4], margin: f32) -> Window {
        let mut it = points.iter().flatten();
        let Some(first) = it.next() else {
            return Window::new(-10.0, 10.0, -10.0, 10.0);
        };
        let (mut x0, mut y0, mut x1, mut y1) = (first[0], first[1], first[0], first[1]);
        for p in it {
            x0 = x0.min(p[0]);
            y0 = y0.min(p[1]);
            x1 = x1.max(p[0]);
            y1 = y1.max(p[1]);
        }
        let mx = ((x1 - x0) as f64 * margin as f64).max(1e-6);
        let my = ((y1 - y0) as f64 * margin as f64).max(1e-6);
        Window::new(
            x0 as f64 - mx,
            x1 as f64 + mx,
            y0 as f64 - my,
            y1 as f64 + my,
        )
    }
}

/// Cuánto se permite que la polilínea se aparte de la curva antes de partir el tramo.
#[derive(Clone, Copy, Debug)]
pub struct Probe {
    pub max_error_px: f32,
    pub max_depth: u8,
}

impl Default for Probe {
    fn default() -> Probe {
        Probe { max_error_px: 0.5, max_depth: 6 }
    }
}

const COARSE: usize = 256;

/// Los trazos de `y = f(x)`. Hay más de uno cuando la función se corta (una asíntota, un
/// dominio que no es continuo): el trazo no cruza el hueco.
pub fn explicit_path(expr: &Expr, w: Window, area: [f32; 4], probe: Probe) -> Vec<Vec<[f32; 2]>> {
    let mut out = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let mut prev: Option<(f64, f64)> = None;
    let jump = area[3].abs() * 8.0;

    for i in 0..=COARSE {
        let x = w.x0 + (w.x1 - w.x0) * i as f64 / COARSE as f64;
        let y = expr.eval(x);
        if !y.is_finite() {
            if cur.len() >= 2 {
                out.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
            prev = None;
            continue;
        }
        let p = w.to_px(x, y, area);
        match prev {
            Some((px, py)) => {
                let pp = w.to_px(px, py, area);
                if (p[1] - pp[1]).abs() > jump {
                    if cur.len() >= 2 {
                        out.push(std::mem::take(&mut cur));
                    } else {
                        cur.clear();
                    }
                    cur.push(p);
                } else {
                    refine(expr, w, area, probe, (px, py), (x, y), 0, &mut cur);
                    cur.push(p);
                }
            }
            None => cur.push(p),
        }
        prev = Some((x, y));
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    out
}

fn refine(
    expr: &Expr,
    w: Window,
    area: [f32; 4],
    probe: Probe,
    a: (f64, f64),
    b: (f64, f64),
    depth: u8,
    out: &mut Vec<[f32; 2]>,
) {
    if depth >= probe.max_depth {
        return;
    }
    let xm = (a.0 + b.0) / 2.0;
    let ym = expr.eval(xm);
    if !ym.is_finite() {
        return;
    }
    let expected = (a.1 + b.1) / 2.0;
    let scale = area[3].abs() / (w.y1 - w.y0).abs().max(1e-12) as f32;
    let err = ((ym - expected) as f32).abs() * scale;
    if err <= probe.max_error_px {
        return;
    }
    let m = (xm, ym);
    refine(expr, w, area, probe, a, m, depth + 1, out);
    out.push(w.to_px(m.0, m.1, area));
    refine(expr, w, area, probe, m, b, depth + 1, out);
}

/// Una curva paramétrica: (x(t), y(t)) para t en el intervalo.
pub fn parametric_path(x: &Expr, y: &Expr, t0: f64, t1: f64, area: [f32; 4], window: Window, count: u32) -> Vec<[f32; 2]> {
    let n = count.max(2) as usize;
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = t0 + (t1 - t0) * i as f64 / n as f64;
        let px = x.eval(t);
        let py = y.eval(t);
        if px.is_finite() && py.is_finite() {
            out.push(window.to_px(px, py, area));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Expr;

    fn area() -> [f32; 4] {
        [0.0, 0.0, 400.0, 300.0]
    }

    #[test]
    fn seno_es_un_solo_trazo() {
        let e = Expr::parse("sin(x)").unwrap();
        let w = Window::new(-std::f64::consts::PI, std::f64::consts::PI, -1.2, 1.2);
        let paths = explicit_path(&e, w, area(), Probe::default());
        assert_eq!(paths.len(), 1);
        let p = &paths[0];
        assert!(p.len() > 100, "el refinamiento agrega puntos: {}", p.len());
        assert!(p.iter().all(|q| q[0] >= 0.0 && q[0] <= 400.0));
        assert!(p.iter().all(|q| q[1] >= 0.0 && q[1] <= 300.0));
    }

    #[test]
    fn la_asintota_parte_el_trazo() {
        let e = Expr::parse("1/x").unwrap();
        let w = Window::new(-2.0, 2.0, -10.0, 10.0);
        let paths = explicit_path(&e, w, area(), Probe::default());
        assert_eq!(paths.len(), 2, "hay un trazo a cada lado del cero");
    }

    #[test]
    fn una_recta_no_necesita_refinamiento() {
        let e = Expr::parse("2x+1").unwrap();
        let w = Window::new(-1.0, 1.0, -1.0, 3.0);
        let paths = explicit_path(&e, w, area(), Probe::default());
        assert_eq!(paths.len(), 1);
        assert!(paths[0].len() <= COARSE + 2);
    }

    #[test]
    fn convertir_ida_y_vuelta() {
        let w = Window::new(-10.0, 10.0, -5.0, 5.0);
        let a = area();
        let p = w.to_px(0.0, 0.0, a);
        assert!((p[0] - 200.0).abs() < 0.01);
        assert!((p[1] - 150.0).abs() < 0.01);
        let m = w.from_px(p[0], p[1], a);
        assert!(m[0].abs() < 1e-9 && m[1].abs() < 1e-9);
    }
}
