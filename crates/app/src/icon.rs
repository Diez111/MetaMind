//! The application icon, drawn procedurally so no image asset or decoder is needed.
//! Shared by the window icon and the welcome screen.
//!
//! `packaging/metmind.svg` is the source of truth for the drawing; this file reproduces it in
//! unit coordinates so every size is crisp and the binary carries no bitmap: a violet rounded
//! square with a white M whose ends and vertex are nodes.

type P = (f32, f32);
type Rgb = [f32; 3];

/// Inset of the rounded square: 16/256.
const INSET: f32 = 0.062_5;
/// Corner radius: 52/256.
const RADIUS: f32 = 0.203_125;
/// Background gradient, top-left to bottom-right: #8a5cf5 to #4521b8.
const BG_A: Rgb = [138.0, 92.0, 245.0];
const BG_B: Rgb = [69.0, 33.0, 184.0];
/// The M and its nodes.
const INK: Rgb = [255.0, 255.0, 255.0];
/// Stroke width of the M: 24/256.
const STROKE: f32 = 24.0 / 256.0;

/// The five points of the M, in unit coordinates.
const A: P = (66.0 / 256.0, 178.0 / 256.0);
const B: P = (66.0 / 256.0, 96.0 / 256.0);
const C: P = (128.0 / 256.0, 156.0 / 256.0);
const D: P = (190.0 / 256.0, 96.0 / 256.0);
const E: P = (190.0 / 256.0, 178.0 / 256.0);
const SEGMENTS: [(P, P); 4] = [(A, B), (B, C), (C, D), (D, E)];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn over(dst: Rgb, src: Rgb, a: f32) -> Rgb {
    mix(dst, src, a.clamp(0.0, 1.0))
}

fn dist(a: P, b: P) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

fn dist_segment(p: P, a: P, b: P) -> f32 {
    let ab = (b.0 - a.0, b.1 - a.1);
    let ap = (p.0 - a.0, p.1 - a.1);
    let len2 = ab.0 * ab.0 + ab.1 * ab.1;
    let t = if len2 > 0.0 { ((ap.0 * ab.0 + ap.1 * ab.1) / len2).clamp(0.0, 1.0) } else { 0.0 };
    dist(p, (a.0 + ab.0 * t, a.1 + ab.1 * t))
}

fn rounded_square(p: P) -> f32 {
    let half = 0.5 - INSET;
    let c = (0.5, 0.5);
    let q = ((p.0 - c.0).abs() - (half - RADIUS), (p.1 - c.1).abs() - (half - RADIUS));
    let outside = (q.0.max(0.0).powi(2) + q.1.max(0.0).powi(2)).sqrt();
    outside + q.0.max(q.1).min(0.0) - RADIUS
}

/// The colour at a point of the unit square, or `None` outside the rounded background.
///
/// `detailed` is false under 64 px: the small node at the vertex turns into a blob at 16 px, so
/// the M keeps its three big nodes and the dip stays a clean corner.
fn sample(x: f32, y: f32, detailed: bool) -> Option<Rgb> {
    let p = (x, y);
    if rounded_square(p) > 0.0 {
        return None;
    }
    // Background: the violet gradient of the app.
    let t = (((x - INSET) / (1.0 - 2.0 * INSET)) + ((y - INSET) / (1.0 - 2.0 * INSET))) / 2.0;
    let mut c = mix(BG_A, BG_B, t.clamp(0.0, 1.0));

    // The strokes of the M, with a round cap at every point so the joins are not mitred.
    let half = STROKE / 2.0;
    let mut ink = false;
    for (a, b) in SEGMENTS {
        if dist_segment(p, a, b) <= half {
            ink = true;
            break;
        }
    }
    if !ink {
        for v in [A, B, C, D, E] {
            if dist(p, v) <= half {
                ink = true;
                break;
            }
        }
    }
    // The nodes: the two feet and the dip. They are the same white, bigger than the stroke.
    if !ink {
        let node = if detailed { 13.0 / 256.0 } else { 15.0 / 256.0 };
        if dist(p, A) <= node || dist(p, E) <= node || dist(p, C) <= node {
            ink = true;
        }
    }
    if ink {
        c = over(c, INK, 1.0);
    }
    Some(c)
}

/// The icon as straight (non-premultiplied) RGBA, `size` x `size`, antialiased.
pub fn rgba(size: u32) -> Vec<u8> {
    const SS: u32 = 4;
    // Under 64 px the drawing keeps only what a 32 px dock icon can show.
    let detailed = size >= 64;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let (mut acc, mut hits) = ([0u32; 3], 0u32);
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (px as f32 + (sx as f32 + 0.5) / SS as f32) / size as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / SS as f32) / size as f32;
                    if let Some(c) = sample(x, y, detailed) {
                        hits += 1;
                        for (a, v) in acc.iter_mut().zip(c) {
                            *a += v as u32;
                        }
                    }
                }
            }
            let n = hits.max(1);
            out.extend([(acc[0] / n) as u8, (acc[1] / n) as u8, (acc[2] / n) as u8]);
            out.push((hits * 255 / (SS * SS)) as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corners_are_clear_and_the_m_is_white() {
        let px = rgba(256);
        let at = |x: u32, y: u32| {
            let i = ((y * 256 + x) * 4) as usize;
            [px[i], px[i + 1], px[i + 2], px[i + 3]]
        };
        assert_eq!(at(0, 0)[3], 0, "a corner is outside the rounded square");
        assert_eq!(at(128, 100)[3], 255, "the background is opaque");
        // The two feet and the dip carry the white of the M.
        let foot = at(66, 178);
        assert!(foot[0] > 240 && foot[1] > 240 && foot[2] > 240, "the left foot is white: {foot:?}");
        let dip = at(128, 156);
        assert!(dip[0] > 240, "the dip is white: {dip:?}");
        // Between the strokes the violet of the background shows.
        let bg = at(128, 90);
        assert!(bg[2] > bg[0] && bg[2] > 120, "the background is violet: {bg:?}");
    }
}
