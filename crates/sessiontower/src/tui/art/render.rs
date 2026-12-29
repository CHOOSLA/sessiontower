//! Braille z-buffer renderer (research R10): a flat outline is given depth with a bevel from
//! its distance field, turned in 3D and drawn as braille dots, the nearest surface winning each
//! dot. Written for this project; only the outline differs per agent.

use sessiontower_core::model::Rgb;

/// Braille dot bits by (row, column) inside one cell (Unicode braille patterns).
const DOT_BITS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];
const DEPTH: f32 = 0.2;
const BEVEL: f32 = 0.45;

#[derive(Clone, Copy)]
struct Point {
    p: [f32; 3],
    n: [f32; 3],
}

/// An extruded outline, built once per size.
pub struct Model {
    points: Vec<Point>,
    half_x: f32,
    half_y: f32,
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / len, v[1] / len, v[2] / len]
}

fn smooth(v: f32) -> f32 {
    let t = v.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Model {
    /// `mask` rows of pixels; each pixel becomes `k × k` samples.
    pub fn from_mask(mask: &[Vec<bool>], k: usize) -> Model {
        let mh = mask.len();
        let mw = mask.iter().map(Vec::len).max().unwrap_or(0);
        let (gw, gh) = (mw * k, mh * k);
        let inside = |x: i64, y: i64| {
            x >= 0
                && y >= 0
                && (x as usize) < gw
                && (y as usize) < gh
                && mask[y as usize / k]
                    .get(x as usize / k)
                    .copied()
                    .unwrap_or(false)
        };
        // Chamfer distance (in samples) from each inside sample to the outside.
        let mut dist = vec![f32::MAX; gw * gh];
        for y in 0..gh {
            for x in 0..gw {
                if !inside(x as i64, y as i64) {
                    dist[y * gw + x] = 0.0;
                }
            }
        }
        let at = |d: &Vec<f32>, x: i64, y: i64| {
            if x < 0 || y < 0 || x as usize >= gw || y as usize >= gh {
                0.0
            } else {
                d[y as usize * gw + x as usize]
            }
        };
        let diag = std::f32::consts::SQRT_2;
        for y in 0..gh as i64 {
            for x in 0..gw as i64 {
                let i = y as usize * gw + x as usize;
                let best = (at(&dist, x - 1, y) + 1.0)
                    .min(at(&dist, x, y - 1) + 1.0)
                    .min(at(&dist, x - 1, y - 1) + diag)
                    .min(at(&dist, x + 1, y - 1) + diag);
                dist[i] = dist[i].min(best);
            }
        }
        for y in (0..gh as i64).rev() {
            for x in (0..gw as i64).rev() {
                let i = y as usize * gw + x as usize;
                let best = (at(&dist, x + 1, y) + 1.0)
                    .min(at(&dist, x, y + 1) + 1.0)
                    .min(at(&dist, x + 1, y + 1) + diag)
                    .min(at(&dist, x - 1, y + 1) + diag);
                dist[i] = dist[i].min(best);
            }
        }
        let scale = (gw.max(gh) as f32 / 2.0).max(1.0);
        let half_x = (gw as f32 / 2.0) / scale;
        let half_y = (gh as f32 / 2.0) / scale;
        let mask_scale = (mw.max(mh) as f32 / 2.0).max(1.0);
        let z_scale = if mw > mh {
            (3.0 / mask_scale).min(0.65)
        } else {
            1.0
        };
        let step = 1.0 / scale;
        let height = |x: i64, y: i64| {
            let d = at(&dist, x, y) / k as f32;
            DEPTH * z_scale * (0.55 + 0.45 * smooth(d / BEVEL))
        };
        let mut points = Vec::new();
        for y in 0..gh as i64 {
            for x in 0..gw as i64 {
                if !inside(x, y) {
                    continue;
                }
                let px = (x as f32 + 0.5 - gw as f32 / 2.0) / scale;
                let py = (y as f32 + 0.5 - gh as f32 / 2.0) / scale;
                let z = height(x, y);
                let dzdx = (height(x + 1, y) - height(x - 1, y)) / (2.0 * step);
                let dzdy = (height(x, y + 1) - height(x, y - 1)) / (2.0 * step);
                let n = normalize([-dzdx, -dzdy, 1.0]);
                points.push(Point { p: [px, py, z], n });
                points.push(Point {
                    p: [px, py, -z],
                    n: [n[0], n[1], -n[2]],
                });
                // Side wall where a neighbour is outside.
                let mut out = [0.0f32, 0.0];
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if !inside(x + dx, y + dy) {
                        out[0] += dx as f32;
                        out[1] += dy as f32;
                    }
                }
                if out != [0.0, 0.0] {
                    let n = normalize([out[0], out[1], 0.0]);
                    let mut wz = -z + step;
                    while wz < z {
                        points.push(Point { p: [px, py, wz], n });
                        wz += step;
                    }
                }
            }
        }
        Model {
            points,
            half_x,
            half_y,
        }
    }
}

/// One drawn cell: braille character and colour.
pub type Cell = Option<(char, Rgb)>;

/// Samples per pixel so that neighbouring samples land less than a dot apart.
pub fn samples_per_pixel(mask_w: usize, mask_h: usize, cols: u16, rows: u16) -> usize {
    let dpp = (f32::from(cols * 2) / mask_w.max(1) as f32)
        .min(f32::from(rows * 4) / mask_h.max(1) as f32)
        * 0.9;
    ((dpp * 1.6).ceil() as usize).clamp(1, 8)
}

/// Draws `model` turned by `yaw` (around the vertical axis) and `pitch`, in `cols × rows`
/// cells, row by row.
pub fn render(model: &Model, yaw: f32, pitch: f32, cols: u16, rows: u16, color: Rgb) -> Vec<Cell> {
    let (w, h) = (usize::from(cols) * 2, usize::from(rows) * 4);
    let mut zbuf = vec![f32::NEG_INFINITY; w * h];
    let mut light = vec![0.0f32; w * h];
    let sx = (w as f32 * 0.46) / model.half_x.max(0.35);
    let sy = (h as f32 * 0.45) / model.half_y.max(0.35);
    let s = sx.min(sy);
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let (sy, cyaw) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let l = normalize([-0.45, -0.55, 0.8]);
    let turn = |v: [f32; 3]| {
        let x = v[0] * cyaw + v[2] * sy;
        let z = -v[0] * sy + v[2] * cyaw;
        let y = v[1] * cp - z * sp;
        let z = v[1] * sp + z * cp;
        [x, y, z]
    };
    for point in &model.points {
        let p = turn(point.p);
        let dx = (cx + p[0] * s).floor();
        let dy = (cy + p[1] * s).floor();
        if dx < 0.0 || dy < 0.0 || dx as usize >= w || dy as usize >= h {
            continue;
        }
        let i = dy as usize * w + dx as usize;
        if p[2] <= zbuf[i] {
            continue;
        }
        let n = turn(point.n);
        let diffuse = (n[0] * l[0] + n[1] * l[1] + n[2] * l[2]).max(0.0);
        zbuf[i] = p[2];
        light[i] = 0.3 + 0.7 * diffuse;
    }
    let mut cells = Vec::with_capacity(usize::from(cols) * usize::from(rows));
    for row in 0..usize::from(rows) {
        for col in 0..usize::from(cols) {
            let mut bits = 0u8;
            let mut sum = 0.0;
            let mut count = 0.0;
            for (r, row_bits) in DOT_BITS.iter().enumerate() {
                for (c, bit) in row_bits.iter().enumerate() {
                    let i = (row * 4 + r) * w + col * 2 + c;
                    if zbuf[i] > f32::NEG_INFINITY {
                        bits |= bit;
                        sum += light[i];
                        count += 1.0;
                    }
                }
            }
            cells.push((bits != 0).then(|| {
                let k = sum / count;
                let shade = |v: u8| (f32::from(v) * k).round().clamp(0.0, 255.0) as u8;
                (
                    char::from_u32(0x2800 + u32::from(bits)).expect("braille block"),
                    Rgb(shade(color.0), shade(color.1), shade(color.2)),
                )
            }));
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_letter_covers_cells_and_hides_its_back() {
        let mask = super::super::font::bitmap("C").unwrap();
        let k = samples_per_pixel(5, 7, 20, 10);
        let model = Model::from_mask(&mask, k);
        let front = render(&model, 0.0, 0.0, 20, 10, Rgb(200, 100, 50));
        let lit = front.iter().flatten().count();
        assert!(lit > 20, "{lit} cells");
        // Seen from the front, the letter's opening (right side, middle rows) stays empty.
        let row = |r: usize| &front[r * 20..(r + 1) * 20];
        assert!(row(5)[13..17].iter().all(Option::is_none));
        // Turned, it still draws, and nothing is drawn outside the area.
        let turned = render(&model, 0.7, 0.2, 20, 10, Rgb(200, 100, 50));
        assert_eq!(turned.len(), 200);
        assert!(turned.iter().flatten().count() > 10);
    }
}
