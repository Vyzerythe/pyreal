//! Sense's marks over the world: the nearest finds ringed where they stand, with their picture and
//! name over the ring, and an arrow at the edge of the screen pointing the way to one out of view.

use pyreal_primitives::num::math::{atan2f, cosf, sinf};
use pyreal_primitives::ObjectId;

use crate::art::{AcArt as _, Family};
use crate::draw::{Anchor, Rect, WHITE};
use crate::ui::awareness::{draw_mark, mark_colour, Mark};
use crate::ui::game::GameState;
use crate::ui::kit::Ctx;
use crate::ui::paint::{Painter, TextStyle};
use crate::ui::sense::{Found, Marked, Sense, Spot, MARKED};

use super::Hud;

/// How a find was marked this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drawn {
    /// Ringed where it stands, at `(x, y)`.
    Ring(f32, f32),
    /// An arrow at the screen's edge at `(x, y)`, pointing `degrees` clockwise from up.
    Arrow { x: f32, y: f32, degrees: f32 },
}

/// The ring's size beside the pad's alternate selection's.
const RING_SIZE: f32 = 0.7;
/// How far in from the screen's edge an arrow stands, in layout units.
const EDGE: f32 = 64.0;

impl Hud {
    /// Sense's nearest finds marked over the world, while the player has asked for it.
    pub fn sense_marks(
        &mut self,
        p: &mut Painter<'_>,
        ctx: &Ctx<'_>,
        state: &GameState,
        sense: &Sense,
    ) {
        self.sense_drawn.clear();
        if !sense.in_world || !state.in_world || state.teleporting {
            return;
        }
        let mut labels: Vec<Rect> = Vec::new();
        let screen = p.screen;
        for f in sense.found(state).iter().take(MARKED) {
            let marked = state.sense_marked.iter().find(|m| m.id == f.id);
            let spot = marked
                .and_then(|m| m.spot)
                .unwrap_or_else(|| Spot::Off(way_to(f, state)));
            // Each find on its own: ringed only where it stands inside the window, else an arrow.
            let drawn = match spot {
                Spot::At(x, y) if in_view((x, y), screen) => {
                    ring(p, ctx, f, marked, (x, y));
                    Drawn::Ring(x, y)
                }
                Spot::At(x, y) => arrow(p, ctx, f, toward((x, y), screen), &mut labels),
                Spot::Off(degrees) => arrow(p, ctx, f, degrees, &mut labels),
            };
            self.sense_drawn.push((f.id, drawn));
        }
    }

    /// How each of Sense's finds was marked this frame.
    #[must_use]
    pub fn sense_drawn(&self) -> &[(ObjectId, Drawn)] {
        &self.sense_drawn
    }
}

/// Whether `(x, y)` is inside a window of `(w, h)`.
fn in_view((x, y): (f32, f32), (w, h): (f32, f32)) -> bool {
    (0.0..=w).contains(&x) && (0.0..=h).contains(&y)
}

/// The way from the middle of a window of `(w, h)` to `(x, y)`, degrees clockwise from up.
fn toward((x, y): (f32, f32), (w, h): (f32, f32)) -> f32 {
    atan2f(x - w / 2.0, h / 2.0 - y)
        .to_degrees()
        .rem_euclid(360.0)
}

/// The way to `f` from the camera, degrees clockwise from up, for a find the world has not placed:
/// ahead and to the side as it lies, and behind as the side to turn to.
fn way_to(f: &Found, state: &GameState) -> f32 {
    let bearing = atan2f(f.dx, f.dy).to_degrees();
    let off = (bearing - state.camera_heading + 180.0).rem_euclid(360.0) - 180.0;
    if off.abs() <= 90.0 {
        off.rem_euclid(360.0)
    } else if off > 0.0 {
        90.0
    } else {
        270.0
    }
}

/// The find's ring where it stands, and its picture and name over it, moving with it.
fn ring(
    p: &mut Painter<'_>,
    ctx: &Ctx<'_>,
    f: &Found,
    marked: Option<&Marked>,
    (x, y): (f32, f32),
) {
    let k = p.scale;
    let from = p.list.mark();
    Hud::ring_at(p, ctx, (x, y), RING_SIZE);
    let bob = 2.0 * k * crate::ui::wave(ctx.time, 4.0);
    let (w, h) = title_size(p, f);
    let bottom = y - 34.0 * RING_SIZE * 1.6 * k - 6.0 * k - bob;
    title(
        p,
        f,
        marked,
        Rect::new((x - w / 2.0).round(), (bottom - h).round(), w, h),
    );
    p.list.anchor(f.id, Anchor::Origin, from, (x, y), (x, y));
}

/// The styles of a find's name and distance.
fn styles(f: &Found) -> (TextStyle, TextStyle) {
    (
        TextStyle::new(Family::Body, 14.0, mark_colour(f.mark, 0)).edge(0xFF00_0000),
        TextStyle::new(Family::Body, 12.0, 0xFFE0_E0E0).edge(0xFF00_0000),
    )
}

/// The find's distance in words.
fn metres(f: &Found) -> String {
    format!("{} m", pyreal_primitives::num::to_i32(f.distance.round()))
}

/// The size of a find's title: its picture, its name and its distance in a line.
fn title_size(p: &Painter<'_>, f: &Found) -> (f32, f32) {
    let k = p.scale;
    let (name, dist) = styles(f);
    let w = 24.0 * k + 6.0 * k + p.measure(&name, &f.name) + 6.0 * k + p.measure(&dist, &metres(f));
    (w, (24.0 * k).max(p.line_height(&name)))
}

/// The find's title in `r`: an object's own picture, or a creature's, a person's or a portal's
/// kind mark, then its name and how far it is.
fn title(p: &mut Painter<'_>, f: &Found, marked: Option<&Marked>, r: Rect) {
    let k = p.scale;
    let (name, dist) = styles(f);
    let icon = 24.0 * k;
    let picture = marked.filter(|_| f.mark == Mark::Thing).and_then(|m| {
        m.look
            .as_ref()
            .and_then(|i| p.art.ac_item(i))
            .or_else(|| m.icon.and_then(|d| p.art.ac_icon(d)))
    });
    let ir = Rect::new(r.x, r.y + (r.h - icon) / 2.0, icon, icon);
    if let Some(picture) = picture {
        p.sprite(&picture, ir, WHITE);
    } else {
        let at = (ir.x + icon / 2.0, ir.y + icon / 2.0);
        draw_mark(p, f.mark, at, k * 1.6, mark_colour(f.mark, 0));
    }
    let tx = r.x + icon + 6.0 * k;
    let ty = r.y + (r.h - p.line_height(&name)) / 2.0;
    let nw = p.measure(&name, &f.name);
    p.text(&name, tx, ty, &f.name);
    p.text(&dist, tx + nw + 6.0 * k, ty + 2.0 * k, &metres(f));
}

/// An arrow at the screen's edge pointing `degrees` clockwise from up, bobbing outward, with the
/// find's title inside it, kept on screen and clear of the other finds' titles.
fn arrow(
    p: &mut Painter<'_>,
    ctx: &Ctx<'_>,
    f: &Found,
    degrees: f32,
    labels: &mut Vec<Rect>,
) -> Drawn {
    let k = p.scale;
    let (sw, sh) = p.screen;
    let (cx, cy) = (sw / 2.0, sh / 2.0);
    let a = degrees.to_radians();
    let (dx, dy) = (sinf(a), -cosf(a));
    let edge = EDGE * k;
    let reach_x = if dx.abs() > 1e-3 {
        (cx - edge) / dx.abs()
    } else {
        f32::MAX
    };
    let reach_y = if dy.abs() > 1e-3 {
        (cy - edge) / dy.abs()
    } else {
        f32::MAX
    };
    let reach = reach_x.min(reach_y);
    let bob = 4.0 * k * crate::ui::wave(ctx.time, 4.0);
    let (x, y) = (cx + dx * (reach + bob), cy + dy * (reach + bob));
    let ah = 34.0 * k;
    if let Some(piece) = p.piece("minimap.arrow") {
        let aw = ah * piece.w / piece.h.max(1.0);
        p.sprite_turned(
            &piece,
            Rect::new(x - aw / 2.0, y - ah / 2.0, aw, ah),
            WHITE,
            a,
        );
    } else {
        p.fill(
            Rect::new(x - 6.0 * k, y - 6.0 * k, 12.0 * k, 12.0 * k),
            0xFFF0_E080,
        );
    }
    // The title beside the arrow on the side toward the middle of the screen: inside an arrow
    // on a side edge, under one at the top and over one at the bottom; kept on the screen.
    let (w, h) = title_size(p, f);
    let clear = ah / 2.0 + 8.0 * k;
    let (lx, ly) = if dx.abs() * cy >= dy.abs() * cx {
        let lx = if dx > 0.0 { x - clear - w } else { x + clear };
        (lx, y - h / 2.0)
    } else {
        let ly = if dy > 0.0 { y - clear - h } else { y + clear };
        (x - w / 2.0, ly)
    };
    let margin = 8.0 * k;
    let mut r = Rect::new(
        lx.clamp(margin, (sw - w - margin).max(margin)),
        ly.clamp(margin, (sh - h - margin).max(margin)),
        w,
        h,
    );
    // Clear of the titles already placed, stepping toward the middle of the screen.
    let step = if y > cy { -(h + 4.0 * k) } else { h + 4.0 * k };
    for _ in 0..MARKED {
        if !labels.iter().any(|l| l.intersect(&r).is_some()) {
            break;
        }
        r = r.offset(0.0, step);
    }
    let r = Rect::new(r.x.round(), r.y.round(), r.w, r.h);
    title(p, f, None, r);
    labels.push(r);
    Drawn::Arrow { x, y, degrees }
}
