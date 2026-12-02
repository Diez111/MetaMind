//! Los ejes y sus marcas: el paso 1-2-5 que usa cualquier calculadora.

/// Una marca del eje: su valor, la coordenada en píxeles y el texto que se pinta.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub value: f64,
    pub px: f32,
    pub label: String,
}

/// Los dos ejes de una ventana 2D, ya en píxeles del área de dibujo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Axes {
    pub x: Vec<Tick>,
    pub y: Vec<Tick>,
    /// Dónde cae el cero, si cae dentro del área.
    pub zero_x: Option<f32>,
    pub zero_y: Option<f32>,
    pub step_x: f64,
    pub step_y: f64,
}

/// El paso 1-2-5 que deja alrededor de `target` marcas en el rango.
pub fn step(min: f64, max: f64, _px: f32, target: usize) -> f64 {
    let span = (max - min).abs();
    if span <= 0.0 || !span.is_finite() {
        return 1.0;
    }
    let target = target.max(1) as f64;
    let want = span / target;
    let mag = 10f64.powf(want.log10().floor());
    let norm = want / mag;
    let mult = if norm <= 1.0 {
        1.0
    } else if norm <= 2.0 {
        2.0
    } else if norm <= 5.0 {
        5.0
    } else {
        10.0
    };
    mult * mag
}

/// Las marcas de un eje entre `min` y `max`, mapeadas al tramo de píxeles.
pub fn ticks(min: f64, max: f64, px0: f32, px1: f32, target: usize) -> Vec<Tick> {
    let st = step(min, max, (px1 - px0).abs(), target);
    if st <= 0.0 || !st.is_finite() {
        return Vec::new();
    }
    let start = (min / st).ceil() * st;
    let mut out = Vec::new();
    let mut v = start;
    let span = max - min;
    while v <= max + st * 1e-9 && out.len() < 64 {
        let f = if span.abs() > 0.0 { (v - min) / span } else { 0.0 };
        out.push(Tick {
            value: v,
            px: px0 + (px1 - px0) * f as f32,
            label: format_tick(v),
        });
        v += st;
    }
    out
}

/// El texto de una marca: sin ceros de cola y con exponente cuando el número es enorme.
pub fn format_tick(v: f64) -> String {
    if v == 0.0 {
        return "0".to_string();
    }
    let a = v.abs();
    if !(1e-4..1e6).contains(&a) {
        return format!("{v:.1e}");
    }
    let mut s = format!("{v:.6}");
    while s.contains('.') && s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    if s == "-0" {
        "0".to_string()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paso_1_2_5() {
        assert!((step(0.0, 10.0, 500.0, 5) - 2.0).abs() < 1e-9);
        assert!((step(0.0, 1.0, 500.0, 5) - 0.2).abs() < 1e-9);
        assert!((step(-3.0, 3.0, 300.0, 6) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn marcas_dentro_del_rango() {
        let t = ticks(0.0, 10.0, 0.0, 500.0, 5);
        assert!(t.len() >= 4 && t.len() <= 12);
        assert!(t.iter().all(|m| m.px >= 0.0 && m.px <= 500.0));
        assert_eq!(t[0].label, "0");
    }

    #[test]
    fn texto_sin_ceros_de_cola() {
        assert_eq!(format_tick(2.5), "2.5");
        assert_eq!(format_tick(3.0), "3");
        assert_eq!(format_tick(-0.0), "0");
    }
}
