//! Lo que el motor entrega al painter: polilíneas en píxeles, sin saber de ventanas ni de temas.

/// Un trazo: los puntos ya convertidos a píxeles y su color.
#[derive(Clone, Debug, PartialEq)]
pub struct Polyline {
    pub points: Vec<[f32; 2]>,
    pub color: [u8; 3],
}

/// Todo lo que una ventana del graficador dibuja en un frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DisplayList {
    pub polys: Vec<Polyline>,
}

impl DisplayList {
    pub fn new() -> DisplayList {
        DisplayList::default()
    }

    pub fn push(&mut self, points: Vec<[f32; 2]>, color: [u8; 3]) {
        if points.len() >= 2 {
            self.polys.push(Polyline { points, color });
        }
    }

    pub fn is_empty(&self) -> bool {
        self.polys.is_empty()
    }

    pub fn strokes(&self) -> impl Iterator<Item = &Polyline> {
        self.polys.iter()
    }

    /// El rectángulo que encierra todo lo dibujado, si hay algo.
    pub fn bounds(&self) -> Option<[f32; 4]> {
        let mut it = self.polys.iter().flat_map(|p| p.points.iter());
        let first = it.next()?;
        let (mut x0, mut y0, mut x1, mut y1) = (first[0], first[1], first[0], first[1]);
        for p in it {
            x0 = x0.min(p[0]);
            y0 = y0.min(p[1]);
            x1 = x1.max(p[0]);
            y1 = y1.max(p[1]);
        }
        Some([x0, y0, x1, y1])
    }
}
