//! El texto de un bloque de gráfico: filas, ventana y resolución.

use crate::sample::Window;

/// Un trazo del bloque.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub src: String,
    pub color: [u8; 3],
    pub visible: bool,
}

/// El bloque entero, ya separado de la nota.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    pub rows: Vec<Row>,
    pub window: Option<Window>,
    pub mesh: u32,
    pub errors: Vec<String>,
}

/// Los ocho colores de fila, en el orden en que se asignan.
pub const PALETTE: [[u8; 3]; 8] = [
    [122, 162, 247],
    [158, 206, 106],
    [224, 175, 104],
    [187, 154, 247],
    [125, 207, 255],
    [247, 118, 142],
    [115, 218, 202],
    [169, 177, 214],
];

/// Lee el texto de un bloque ```plot.
pub fn parse(text: &str) -> Source {
    let mut out = Source::default();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("window:") {
            let nums: Vec<f64> = rest
                .split([',', ' ', ';'])
                .filter_map(|s| s.trim().parse().ok())
                .collect();
            if nums.len() == 4 && nums[1] > nums[0] && nums[3] > nums[2] {
                out.window = Some(Window::new(nums[0], nums[1], nums[2], nums[3]));
            } else {
                out.errors.push(format!("línea {}: window necesita 4 números ordenados", n + 1));
            }
            continue;
        }
        if let Some(rest) = lower.strip_prefix("mesh:") {
            match rest.trim().parse::<u32>() {
                Ok(v) if (4..=256).contains(&v) => out.mesh = v,
                _ => out.errors.push(format!("línea {}: mesh va de 4 a 256", n + 1)),
            }
            continue;
        }
        let i = out.rows.len();
        out.rows.push(Row {
            src: line.to_string(),
            color: PALETTE[i % PALETTE.len()],
            visible: true,
        });
    }
    if out.mesh == 0 {
        out.mesh = 24;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filas_ventana_y_malla() {
        let s = parse("window: -6, 6, -2, 2
mesh: 32
y = sin(x)
y = x^2 - 3
# comentario
");
        assert_eq!(s.rows.len(), 2);
        assert_eq!(s.rows[0].color, PALETTE[0]);
        assert_eq!(s.rows[1].color, PALETTE[1]);
        assert_eq!(s.mesh, 32);
        let w = s.window.unwrap();
        assert_eq!((w.x0, w.x1, w.y0, w.y1), (-6.0, 6.0, -2.0, 2.0));
        assert!(s.errors.is_empty());
    }

    #[test]
    fn errores_con_linea() {
        let s = parse("window: 1, 2, 3
mesh: 900
");
        assert_eq!(s.errors.len(), 2);
        assert!(s.errors[0].contains("línea 1"));
    }

    #[test]
    fn la_malla_tiene_un_piso() {
        let s = parse("y=x");
        assert_eq!(s.mesh, 24);
    }

    #[test]
    fn los_colores_ciclan() {
        let text = (0..10).map(|i| format!("y=x+{i}\n")).collect::<String>();
        let s = parse(&text);
        assert_eq!(s.rows[8].color, PALETTE[0]);
    }
}
