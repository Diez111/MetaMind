//! Curvas implícitas: los puntos donde f(x, y) = nivel, sin despejar y.

use crate::expr::Expr;
use crate::sample::Window;

/// Los trazos de f(x, y) = `level` dentro de la ventana.
///
/// Marching squares sobre una grilla de `res` celdas por lado: cada celda que cambia de signo
/// aporta un segmento, y los segmentos se encadenan cuando comparten una punta. Una curva que
/// entra y sale de la ventana no se cierra: el resultado son los tramos que se ven.
pub fn contour(
    expr: &Expr,
    level: f64,
    w: Window,
    area: [f32; 4],
    res: u32,
) -> Vec<Vec<[f32; 2]>> {
    let n = res.clamp(8, 512) as usize;
    let dx = (w.x1 - w.x0) / n as f64;
    let dy = (w.y1 - w.y0) / n as f64;
    let mut segs: Vec<([f64; 2], [f64; 2])> = Vec::new();

    let f = |x: f64, y: f64| expr.eval2(x, y) - level;

    for i in 0..n {
        let x0 = w.x0 + dx * i as f64;
        let x1 = x0 + dx;
        for j in 0..n {
            let y0 = w.y0 + dy * j as f64;
            let y1 = y0 + dy;
            let v00 = f(x0, y0);
            let v10 = f(x1, y0);
            let v01 = f(x0, y1);
            let v11 = f(x1, y1);
            if !(v00.is_finite() && v10.is_finite() && v01.is_finite() && v11.is_finite()) {
                continue;
            }
            let mut pts: Vec<[f64; 2]> = Vec::with_capacity(4);
            // Los cuatro bordes de la celda.
            if crosses(v00, v10) {
                pts.push([lerp(x0, x1, v00, v10), y0]);
            }
            if crosses(v10, v11) {
                pts.push([x1, lerp(y0, y1, v10, v11)]);
            }
            if crosses(v11, v01) {
                pts.push([lerp(x1, x0, v11, v01), y1]);
            }
            if crosses(v01, v00) {
                pts.push([x0, lerp(y1, y0, v01, v00)]);
            }
            match pts.len() {
                2 => segs.push((pts[0], pts[1])),
                4 => {
                    segs.push((pts[0], pts[1]));
                    segs.push((pts[2], pts[3]));
                }
                _ => {}
            }
        }
    }

    // Encadenar por punta compartida (con la tolerancia de media celda).
    let tol = (dx.abs().max(dy.abs())) * 0.75;
    let mut used = vec![false; segs.len()];
    let mut out = Vec::new();
    for i in 0..segs.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut line = vec![segs[i].0, segs[i].1];
        loop {
            let tail = *line.last().unwrap();
            let mut found = None;
            for (k, s) in segs.iter().enumerate() {
                if used[k] {
                    continue;
                }
                if near(tail, s.0, tol) {
                    found = Some((k, s.1));
                    break;
                }
                if near(tail, s.1, tol) {
                    found = Some((k, s.0));
                    break;
                }
            }
            match found {
                Some((k, p)) => {
                    used[k] = true;
                    line.push(p);
                }
                None => break,
            }
        }
        if line.len() >= 2 {
            out.push(line.iter().map(|p| w.to_px(p[0], p[1], area)).collect());
        }
    }
    out
}

fn crosses(a: f64, b: f64) -> bool {
    (a <= 0.0) != (b <= 0.0)
}

fn lerp(a: f64, b: f64, va: f64, vb: f64) -> f64 {
    let d = va - vb;
    if d.abs() < 1e-12 {
        (a + b) / 2.0
    } else {
        a + (b - a) * (va / d)
    }
}

fn near(a: [f64; 2], b: [f64; 2], tol: f64) -> bool {
    (a[0] - b[0]).abs() <= tol && (a[1] - b[1]).abs() <= tol
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expr::Expr;

    #[test]
    fn el_circulo_es_un_anillo() {
        let e = Expr::parse("x^2+y^2-9").unwrap();
        let w = Window::new(-4.0, 4.0, -4.0, 4.0);
        let paths = contour(&e, 0.0, w, [0.0, 0.0, 400.0, 400.0], 96);
        assert!(!paths.is_empty(), "el círculo tiene que aparecer");
        let pts: Vec<[f32; 2]> = paths.iter().flatten().copied().collect();
        assert!(pts.len() > 100);
        // Todo punto está a radio 3 del centro, en píxeles.
        for p in &pts {
            let dx = p[0] - 200.0;
            let dy = p[1] - 200.0;
            let r = (dx * dx + dy * dy).sqrt();
            assert!((r - 150.0).abs() < 6.0, "radio {r}");
        }
    }

    #[test]
    fn sin_curva_no_hay_trazos() {
        let e = Expr::parse("x^2+y^2+1").unwrap();
        let w = Window::new(-2.0, 2.0, -2.0, 2.0);
        let paths = contour(&e, 0.0, w, [0.0, 0.0, 100.0, 100.0], 32);
        assert!(paths.is_empty());
    }
}
