//! Models' ground for the cover: the placed models' surfaces the pack names as land grounds
//! (`ground` on `[[material]]`, a terrain type that is not water) laid into a grid of heights and
//! terrain types round the eye, which the cover, the grass and the flowers grow on as on the land
//! (`cover.wgsl` `model_here`). A floating isle's meadow grows its grass so.

use glam::{Vec2, Vec3};

/// One upward face of a model's ground, render space: its corners, its terrain type and the
/// object it belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundTri {
    pub object: u32,
    pub at: [Vec3; 3],
    pub ground: u8,
}

/// The grid's cell, metres, and its cells a side: a square this wide round the eye.
pub const CELL: f32 = 0.5;
pub const SIDE: usize = 384;
/// The grid is laid again once the eye has moved this far from its middle, metres.
pub const MOVE: f32 = 16.0;
/// Faces steeper than this (their normal's height under it) are not ground.
const UPRIGHT: f32 = 0.2;
/// The words before the cells: the grid's south-west corner (render space), its cell and its
/// cells a side.
pub const HEAD: usize = 4;

/// The grid round `centre` of `tris` as the cover reads it: [`HEAD`] words, then each cell's
/// height and its terrain type plus one (nought where no model's ground lies), east then north;
/// none a side where no face reaches it.
#[must_use]
pub fn grid(tris: &[GroundTri], centre: Vec2) -> Vec<f32> {
    #[allow(clippy::cast_precision_loss)]
    let half = SIDE as f32 * CELL * 0.5;
    let origin = (centre / MOVE).floor() * MOVE + Vec2::splat(MOVE * 0.5) - Vec2::splat(half);
    let reach = |t: &GroundTri| {
        let lo = t.at[0]
            .truncate()
            .min(t.at[1].truncate())
            .min(t.at[2].truncate());
        let hi = t.at[0]
            .truncate()
            .max(t.at[1].truncate())
            .max(t.at[2].truncate());
        (lo, hi)
    };
    #[allow(clippy::cast_precision_loss)]
    let far = origin + Vec2::splat(SIDE as f32 * CELL);
    let near: Vec<&GroundTri> = tris
        .iter()
        .filter(|t| {
            let (lo, hi) = reach(t);
            let n = (t.at[1] - t.at[0])
                .cross(t.at[2] - t.at[0])
                .normalize_or_zero();
            n.z > UPRIGHT && hi.cmpge(origin).all() && lo.cmple(far).all()
        })
        .collect();
    if near.is_empty() {
        return vec![origin.x, origin.y, CELL, 0.0];
    }
    let mut out = vec![0.0f32; HEAD + SIDE * SIDE * 2];
    #[allow(clippy::cast_precision_loss)]
    out[..HEAD].copy_from_slice(&[origin.x, origin.y, CELL, SIDE as f32]);
    for t in near {
        let (lo, hi) = reach(t);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let cell = |m: f32| ((m / CELL).floor().max(0.0) as usize).min(SIDE - 1);
        let (x0, y0) = (cell(lo.x - origin.x), cell(lo.y - origin.y));
        let (x1, y1) = (cell(hi.x - origin.x), cell(hi.y - origin.y));
        let [a, b, c] = t.at;
        let d = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
        if d.abs() < 1e-9 {
            continue;
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                #[allow(clippy::cast_precision_loss)]
                let p = origin + (Vec2::new(x as f32, y as f32) + 0.5) * CELL;
                let wa = ((b.y - c.y) * (p.x - c.x) + (c.x - b.x) * (p.y - c.y)) / d;
                let wb = ((c.y - a.y) * (p.x - c.x) + (a.x - c.x) * (p.y - c.y)) / d;
                let wc = 1.0 - wa - wb;
                if wa < -1e-4 || wb < -1e-4 || wc < -1e-4 {
                    continue;
                }
                let z = a.z * wa + b.z * wb + c.z * wc;
                let k = HEAD + (y * SIDE + x) * 2;
                // The topmost ground where faces lie one over another.
                if out[k + 1] == 0.0 || z > out[k] {
                    out[k] = z;
                    out[k + 1] = f32::from(t.ground) + 1.0;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A meadow's square high over the sea fills the cells under it with its height and type; a
    /// cliff's face fills none, and a grid with nothing near is empty.
    #[test]
    fn a_models_ground_fills_the_cells_under_it() {
        let tri = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| GroundTri {
            object: 1,
            at: [Vec3::from(a), Vec3::from(b), Vec3::from(c)],
            ground: 3,
        };
        let meadow = [
            tri([0.0, 0.0, 260.0], [10.0, 0.0, 260.0], [10.0, 10.0, 260.0]),
            tri([0.0, 0.0, 260.0], [10.0, 10.0, 260.0], [0.0, 10.0, 260.0]),
            tri([0.0, 0.0, 200.0], [10.0, 0.0, 200.0], [10.0, 0.0, 250.0]),
        ];
        let g = grid(&meadow, Vec2::new(5.0, 5.0));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let at = |p: Vec2| {
            let c = ((p - Vec2::new(g[0], g[1])) / CELL).floor();
            let k = HEAD + (c.y as usize * SIDE + c.x as usize) * 2;
            (g[k], g[k + 1])
        };
        assert_eq!(at(Vec2::new(5.0, 5.0)), (260.0, 4.0));
        assert_eq!(
            at(Vec2::new(5.0, 0.2)),
            (260.0, 4.0),
            "the meadow over the cliff's foot"
        );
        assert_eq!(at(Vec2::new(15.0, 5.0)).1, 0.0);
        assert_eq!(grid(&meadow, Vec2::new(5000.0, 5000.0))[3], 0.0);
    }
}
