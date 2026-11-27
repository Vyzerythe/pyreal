//! The dungeon map: the floors of the dungeon the player is in, from its cells in the data, by
//! level. The cells the player's cell reaches through its doorways are read off the frame
//! ([`read_floors`]); each floor polygon facing up is a floor, and the cells fall into levels by
//! the height of their lowest floor. The level the player stands on is drawn whole and the levels
//! beside it faint; the rooms the player has walked through are lit, and kept per character.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use pyreal_dat::RetailDatStore;

use crate::art::Image;

/// The world policy's key for the dungeon map, on the Map and under the radar.
pub const FEATURE: &str = "dungeon_map";

/// How steep a polygon may face and still be a floor: the normal's upward part.
const FLOOR_UP: f32 = 0.6;
/// Below this a floor is a ramp.
const FLAT_UP: f32 = 0.98;
/// How far apart in height two cells' floors stand to be on different levels, in metres.
const LEVEL_GAP: f32 = 4.0;
/// The most pixels a metre the picture is drawn at, and the most pixels to its side.
const MOST_PER_METRE: f32 = 6.0;
const MOST_SIDE: f32 = 1600.0;

/// One floor triangle, in landblock metres.
#[derive(Debug, Clone, Copy)]
struct Tri {
    pts: [(f32, f32); 3],
    cell: u16,
    level: u8,
    ramp: bool,
}

/// A dungeon's floors, read from its cells.
#[derive(Debug)]
pub struct Floors {
    pub block: u16,
    /// Each level's lowest floor height, lowest first.
    pub levels: Vec<f32>,
    tris: Vec<Tri>,
    /// West, south, east and north edges, in landblock metres.
    pub bounds: (f32, f32, f32, f32),
    cell_level: HashMap<u16, usize>,
}

impl Floors {
    /// The level of the cell `cell` (its low 16 bits), or of the height `z` where the cell has
    /// no floor of its own.
    #[must_use]
    pub fn level_of(&self, cell: u16, z: f32) -> usize {
        self.cell_level
            .get(&cell)
            .copied()
            .unwrap_or_else(|| self.levels.iter().rposition(|l| z + 1.0 >= *l).unwrap_or(0))
    }

    /// A spot on the floor of room `cell` (its low 16 bits), in landblock metres with its
    /// level's height: the middle of its first floor triangle.
    #[must_use]
    pub fn spot_in(&self, cell: u16) -> Option<(f32, f32, f32)> {
        let t = self.tris.iter().find(|t| t.cell == cell)?;
        let (x, y) = t
            .pts
            .iter()
            .fold((0.0, 0.0), |(x, y), p| (x + p.0 / 3.0, y + p.1 / 3.0));
        Some((x, y, *self.levels.get(usize::from(t.level))?))
    }

    /// The rooms on level `level`, by their low 16 bits.
    #[must_use]
    pub fn rooms_on(&self, level: usize) -> Vec<u16> {
        let mut rooms: Vec<u16> = self
            .cell_level
            .iter()
            .filter(|(_, l)| **l == level)
            .map(|(c, _)| *c)
            .collect();
        rooms.sort_unstable();
        rooms
    }

    /// How many pixels a metre the picture is drawn at, and its side in pixels.
    #[must_use]
    pub fn scale(&self) -> (f32, (usize, usize)) {
        let (w, s, e, n) = self.bounds;
        let (mw, mh) = ((e - w).max(1.0) + 8.0, (n - s).max(1.0) + 8.0);
        let ppm = MOST_PER_METRE.min(MOST_SIDE / mw.max(mh));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // LINT-OK: pixels.
        let size = ((mw * ppm).ceil() as usize, (mh * ppm).ceil() as usize);
        (ppm, size)
    }

    /// The landblock metres of the picture's top left corner.
    #[must_use]
    pub fn origin(&self) -> (f32, f32) {
        (self.bounds.0 - 4.0, self.bounds.3 + 4.0)
    }

    /// Which level and cell each of the picture's pixels is floor of, a grid a level.
    fn grid(&self) -> Vec<Vec<(u16, bool)>> {
        let (ppm, (w, h)) = self.scale();
        let origin = self.origin();
        let mut grid = vec![vec![(0u16, false); w * h]; self.levels.len()];
        for t in &self.tris {
            let pts = t
                .pts
                .map(|(x, y)| ((x - origin.0) * ppm, (origin.1 - y) * ppm));
            let lo = pts
                .iter()
                .map(|p| p.1)
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0);
            #[allow(clippy::cast_precision_loss)] // LINT-OK: pixels.
            let hi = pts
                .iter()
                .map(|p| p.1)
                .fold(f32::MIN, f32::max)
                .ceil()
                .min(h as f32);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // LINT-OK: pixels.
            for y in lo as usize..hi.max(0.0) as usize {
                #[allow(clippy::cast_precision_loss)] // LINT-OK: pixels.
                let yc = y as f32 + 0.5;
                let mut xs = [0.0f32; 3];
                let mut n = 0;
                for i in 0..3 {
                    let (a, b) = (pts[i], pts[(i + 1) % 3]);
                    if (a.1 <= yc) != (b.1 <= yc) && n < 3 {
                        xs[n] = a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0);
                        n += 1;
                    }
                }
                if n < 2 {
                    continue;
                }
                let (xa, xb) = (xs[0].min(xs[1]), xs[0].max(xs[1]));
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                // LINT-OK: pixels.
                let (from, to) = (
                    (xa - 0.5).round().max(0.0) as usize,
                    ((xb + 0.5).round().max(0.0) as usize).min(w),
                );
                let row = &mut grid[usize::from(t.level)][y * w..(y + 1) * w];
                for px in &mut row[from.min(to)..to] {
                    *px = (t.cell, t.ramp);
                }
            }
        }
        grid
    }
}

/// A floor polygon's corners in landblock metres, its cell, and whether it is a ramp.
type Floor = (Vec<(f32, f32, f32)>, u16, bool);

/// The floors of the dungeon cell `start` (its low 16 bits) is in, of landblock `block`: every
/// cell its doorways reach inside the landblock. `None` where the landblock has no cells.
#[must_use]
pub fn read_floors(store: &RetailDatStore, block: u16, start: u16) -> Option<Floors> {
    use pyreal_primitives::frame::localtoglobal;
    use pyreal_world_data::env_cells::{physics_geometry, EnvCellLoader};
    let cells = EnvCellLoader::new().load_block(store, block);
    let by_id: HashMap<u16, &pyreal_world_data::env_cells::DecodedCell> = cells
        .iter()
        .map(|d| (u16::try_from(d.id.0 & 0xFFFF).unwrap_or(0), d))
        .collect();
    // The cells the start reaches through doorways that stay indoors.
    let mut reached = BTreeSet::new();
    let mut queue = VecDeque::from([start]);
    while let Some(id) = queue.pop_front() {
        let Some(d) = by_id.get(&id) else { continue };
        if !reached.insert(id) {
            continue;
        }
        for p in &d.cell.portals {
            if p.other_cell_id != u32::MAX {
                if let Ok(next) = u16::try_from(p.other_cell_id & 0xFFFF) {
                    queue.push_back(next);
                }
            }
        }
    }
    if reached.is_empty() {
        return None;
    }
    let mut polys: Vec<Floor> = Vec::new();
    for id in &reached {
        let g = physics_geometry(by_id[id]);
        for poly in &g.physics_polygons {
            let pts: Vec<(f32, f32, f32)> = poly
                .vertices
                .iter()
                .map(|v| {
                    let w = localtoglobal(&g.frame, *v);
                    (w.x, w.y, w.z)
                })
                .collect();
            if pts.len() < 3 {
                continue;
            }
            let (a, b) = (
                (
                    pts[1].0 - pts[0].0,
                    pts[1].1 - pts[0].1,
                    pts[1].2 - pts[0].2,
                ),
                (
                    pts[2].0 - pts[0].0,
                    pts[2].1 - pts[0].1,
                    pts[2].2 - pts[0].2,
                ),
            );
            let n = (
                a.1 * b.2 - a.2 * b.1,
                a.2 * b.0 - a.0 * b.2,
                a.0 * b.1 - a.1 * b.0,
            );
            let len = (n.0 * n.0 + n.1 * n.1 + n.2 * n.2).sqrt().max(1e-6);
            let up = n.2 / len;
            if up >= FLOOR_UP {
                polys.push((pts, *id, up < FLAT_UP));
            }
        }
    }
    let mut low: BTreeMap<u16, f32> = BTreeMap::new();
    for (pts, cell, _) in &polys {
        let z = pts.iter().map(|p| p.2).fold(f32::MAX, f32::min);
        let e = low.entry(*cell).or_insert(z);
        *e = e.min(z);
    }
    let mut zs: Vec<f32> = low.values().copied().collect();
    zs.sort_by(f32::total_cmp);
    let mut levels: Vec<f32> = Vec::new();
    for z in zs {
        if levels.last().is_none_or(|l| z - l > LEVEL_GAP) {
            levels.push(z);
        }
    }
    let cell_level: HashMap<u16, usize> = low
        .iter()
        .map(|(c, z)| (*c, levels.iter().rposition(|l| z + 0.01 >= *l).unwrap_or(0)))
        .collect();
    let mut bounds = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let mut tris = Vec::new();
    for (pts, cell, ramp) in polys {
        let level = u8::try_from(cell_level.get(&cell).copied().unwrap_or(0)).unwrap_or(u8::MAX);
        for p in &pts {
            bounds = (
                bounds.0.min(p.0),
                bounds.1.min(p.1),
                bounds.2.max(p.0),
                bounds.3.max(p.1),
            );
        }
        for i in 1..pts.len() - 1 {
            tris.push(Tri {
                pts: [
                    (pts[0].0, pts[0].1),
                    (pts[i].0, pts[i].1),
                    (pts[i + 1].0, pts[i + 1].1),
                ],
                cell,
                level,
                ramp,
            });
        }
    }
    Some(Floors {
        block,
        levels,
        tris,
        bounds,
        cell_level,
    })
}

/// How the picture is drawn: the level whole, the others beside it, and which rooms are lit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub level: usize,
    /// Every level faint behind it, rather than the one above and the one below alone.
    pub all_levels: bool,
    /// Every room lit, rather than those walked through.
    pub all_lit: bool,
}

/// The picture of `floors` drawn as `look` says, the rooms `walked` lit: BGRA, its side as
/// [`Floors::scale`] gives it.
#[must_use]
pub fn picture(floors: &Floors, look: Look, walked: &BTreeSet<u16>) -> Image {
    let (_, (w, h)) = floors.scale();
    let grid = floors.grid();
    let mut px = vec![0u8; w * h * 4];
    let put = |px: &mut [u8], i: usize, c: [u8; 4]| {
        let a = f32::from(c[3]) / 255.0;
        for k in 0..3 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            // LINT-OK: a channel.
            {
                px[i * 4 + k] =
                    (f32::from(px[i * 4 + k]) * (1.0 - a) + f32::from(c[2 - k]) * a) as u8;
            }
        }
        px[i * 4 + 3] = px[i * 4 + 3].max(c[3]);
    };
    for (lvl, g) in grid.iter().enumerate() {
        let far = lvl.abs_diff(look.level);
        if far == 0 || (!look.all_levels && far > 1) {
            continue;
        }
        let a = if far == 1 { 70 } else { 34 };
        for (i, (c, _)) in g.iter().enumerate() {
            if *c != 0 {
                put(&mut px, i, [120, 128, 140, a]);
            }
        }
    }
    if let Some(g) = grid.get(look.level) {
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let (c, ramp) = g[i];
                if c == 0 {
                    continue;
                }
                let empty = |dx: isize, dy: isize| {
                    let (nx, ny) = (x.checked_add_signed(dx), y.checked_add_signed(dy));
                    match (nx, ny) {
                        (Some(nx), Some(ny)) if nx < w && ny < h => g[ny * w + nx].0 == 0,
                        _ => true,
                    }
                };
                let edge = empty(0, 1) || empty(1, 0) || empty(0, -1) || empty(-1, 0);
                let lit = look.all_lit || walked.contains(&c);
                let colour = match (edge, ramp, lit) {
                    (true, _, true) => [236, 222, 184, 255],
                    (true, _, false) => [150, 140, 118, 255],
                    (false, true, true) => [176, 142, 96, 240],
                    (false, true, false) => [104, 88, 66, 220],
                    (false, false, true) => [146, 132, 104, 235],
                    (false, false, false) => [82, 76, 66, 215],
                };
                put(&mut px, i, colour);
            }
        }
    }
    Image {
        width: u32::try_from(w).unwrap_or(0),
        height: u32::try_from(h).unwrap_or(0),
        bgra: px,
    }
}

/// The part of `floors`' picture `image` round `(x, y)` (landblock metres) on a radar of
/// `radius` pixels reaching `range` metres, north up and cut round.
#[must_use]
pub fn round(floors: &Floors, image: &Image, (x, y): (f32, f32), range: f32, radius: f32) -> Image {
    let (ppm, _) = floors.scale();
    let origin = floors.origin();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // LINT-OK: hundreds.
    let side = (2.0 * radius).ceil().max(2.0) as usize;
    #[allow(clippy::cast_precision_loss)] // LINT-OK: hundreds of pixels.
    let half = side as f32 / 2.0;
    let (iw, ih) = (image.width as usize, image.height as usize);
    let mut bgra = vec![0u8; side * side * 4];
    for row in 0..side {
        for col in 0..side {
            #[allow(clippy::cast_precision_loss)] // LINT-OK: hundreds of pixels.
            let (px, py) = (col as f32 + 0.5 - half, row as f32 + 0.5 - half);
            if pyreal_primitives::num::math::hypotf(px, py) > half {
                continue;
            }
            let (mx, my) = (x + px / half * range, y - py / half * range);
            let (fx, fy) = ((mx - origin.0) * ppm, (origin.1 - my) * ppm);
            if fx < 0.0 || fy < 0.0 {
                continue;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // LINT-OK: pixels.
            let (ix, iy) = (fx as usize, fy as usize);
            if ix >= iw || iy >= ih {
                continue;
            }
            let (from, to) = ((iy * iw + ix) * 4, (row * side + col) * 4);
            bgra[to..to + 4].copy_from_slice(&image.bgra[from..from + 4]);
        }
    }
    Image {
        width: u32::try_from(side).unwrap_or(0),
        height: u32::try_from(side).unwrap_or(0),
        bgra,
    }
}

/// The dungeon map's state across frames: the floors read, the rooms walked, and the view.
#[derive(Debug, Default)]
pub struct DungeonMap {
    /// The floors being read, of which landblock.
    job: Option<(u16, std::thread::JoinHandle<Option<Floors>>)>,
    pub floors: Option<Arc<Floors>>,
    /// A landblock whose floors could not be read, not to be tried again.
    failed: Option<u16>,
    /// The rooms walked through, by landblock, and where they are kept.
    walked: BTreeMap<u16, BTreeSet<u16>>,
    path: Option<PathBuf>,
    kept_for: Option<String>,
    unsaved: bool,
    saved_at: f64,
    /// Whether the player was in a dungeon last frame.
    was_in: bool,
    /// The Map window shows the dungeon, rather than the world.
    pub showing: bool,
    /// The level chosen with Up and Down; `None` follows the player.
    pub level: Option<usize>,
    pub all_levels: bool,
    pub all_lit: bool,
    pub creatures: bool,
    pub doors: bool,
    /// The pictures drawn, and how, newest last: the Map's and the radar's.
    drawn: Vec<(String, Look, usize)>,
    serial: u64,
    /// How many times the fit the view is, and where its middle is in landblock metres while
    /// the player has dragged it; `None` follows the player.
    pub zoom: f32,
    pub centre: Option<(f32, f32)>,
    pub drag: Option<(f32, f32)>,
}

impl DungeonMap {
    /// Keep up with the frame: read the floors of a dungeon the player enters, open the Map on it
    /// the first time, and note the room the player is in.
    pub fn follow(
        &mut self,
        state: &crate::ui::game::GameState,
        art: &crate::art::Art,
        dir: Option<&std::path::Path>,
        who: &str,
        time: f64,
    ) {
        use crate::art::AcArt as _;
        self.load_for(dir, who);
        let inside = state.in_dungeon && state.allows_feature(FEATURE);
        let Some(cell) = state.cell.filter(|_| inside) else {
            if self.was_in {
                self.save();
            }
            self.was_in = false;
            self.showing = false;
            return;
        };
        let (block, room) = (
            u16::try_from(cell >> 16).unwrap_or(0),
            u16::try_from(cell & 0xFFFF).unwrap_or(0),
        );
        if room < 0x0100 {
            return;
        }
        if !self.was_in {
            self.showing = true;
            self.level = None;
            self.centre = None;
            if self.zoom <= 0.0 {
                self.zoom = 1.0;
            }
            self.creatures = true;
            self.doors = true;
        }
        self.was_in = true;
        if self.walked.entry(block).or_default().insert(room) {
            self.unsaved = true;
        }
        if self.unsaved && time - self.saved_at > 10.0 {
            self.save();
            self.saved_at = time;
        }
        let have = self.floors.as_ref().is_some_and(|f| f.block == block);
        if let Some((b, job)) = &self.job {
            if job.is_finished() {
                let b = *b;
                if let Some((_, job)) = self.job.take() {
                    match job.join().ok().flatten() {
                        Some(f) => self.floors = Some(Arc::new(f)),
                        None => self.failed = Some(b),
                    }
                }
            }
        } else if !have && self.failed != Some(block) {
            if let Some(store) = art.ac_data() {
                self.job = Some((
                    block,
                    std::thread::spawn(move || read_floors(&store, block, room)),
                ));
            }
        }
    }

    /// How many pictures have been drawn: a new one changes it.
    #[must_use]
    pub const fn pictures(&self) -> u64 {
        self.serial
    }

    /// The rooms walked through in landblock `block`.
    #[must_use]
    pub fn walked(&self, block: u16) -> Option<&BTreeSet<u16>> {
        self.walked.get(&block)
    }

    /// The level the map shows where the player stands in `cell` at height `z`.
    #[must_use]
    pub fn level_shown(&self, cell: Option<u32>, z: f32) -> usize {
        let Some(f) = &self.floors else { return 0 };
        self.level.unwrap_or_else(|| {
            f.level_of(
                cell.map_or(0, |c| u16::try_from(c & 0xFFFF).unwrap_or(0)),
                z,
            )
        })
    }

    /// The level the player stands on, in `cell` at height `z`, whatever level the map shows.
    #[must_use]
    pub fn level_of_player(&self, cell: Option<u32>, z: f32) -> usize {
        self.floors.as_ref().map_or(0, |f| {
            f.level_of(
                cell.map_or(0, |c| u16::try_from(c & 0xFFFF).unwrap_or(0)),
                z,
            )
        })
    }

    /// The picture as `look` draws it, kept by the art while it is one of the last two wanted.
    pub fn picture_sprite(
        &mut self,
        art: &crate::art::Art,
        look: Look,
    ) -> Option<crate::art::Sprite> {
        let floors = Arc::clone(self.floors.as_ref()?);
        let walked = self.walked.get(&floors.block).cloned().unwrap_or_default();
        let wanted = (look, walked.len());
        let at = match self.drawn.iter().position(|(_, l, n)| (*l, *n) == wanted) {
            Some(at) => at,
            None => {
                if self.drawn.len() >= 2 {
                    let (key, ..) = self.drawn.remove(0);
                    art.let_go(&key);
                }
                self.serial += 1;
                let key = format!("dungeon.picture.{}", self.serial);
                let image = picture(&floors, look, &walked);
                art.cached(&key, || Some(image));
                self.drawn.push((key, look, walked.len()));
                self.drawn.len() - 1
            }
        };
        let (key, ..) = self.drawn.get(at)?;
        art.cached(key, || None)
    }

    fn load_for(&mut self, dir: Option<&std::path::Path>, who: &str) {
        if who.is_empty() || self.kept_for.as_deref() == Some(who) {
            return;
        }
        self.save();
        self.path = dir.map(|d| d.join(file_name(who)));
        self.walked = self
            .path
            .as_ref()
            .and_then(|p| pyreal_client_runtime::platform::files::read_to_string(p).ok())
            .map(|t| parse(&t))
            .unwrap_or_default();
        self.kept_for = Some(who.to_owned());
        self.unsaved = false;
    }

    fn save(&mut self) {
        if !self.unsaved {
            return;
        }
        self.unsaved = false;
        if let Some(path) = &self.path {
            if let Err(e) = std::fs::write(path, to_text(&self.walked)) {
                tracing::warn!("the dungeon rooms walked were not kept: {e}");
            }
        }
    }
}

/// The file a character's walked rooms are kept in.
#[must_use]
pub fn file_name(who: &str) -> String {
    let safe: String = who
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("horizon-dungeon-rooms-{safe}.txt")
}

/// The walked rooms' file: a line a landblock, its id and its rooms in hex.
#[must_use]
pub fn to_text(walked: &BTreeMap<u16, BTreeSet<u16>>) -> String {
    walked
        .iter()
        .map(|(b, rooms)| {
            let rooms: Vec<String> = rooms.iter().map(|r| format!("{r:04X}")).collect();
            format!("{b:04X} {}\n", rooms.join(" "))
        })
        .collect()
}

/// The walked rooms a file holds; lines it cannot read are passed over.
#[must_use]
pub fn parse(text: &str) -> BTreeMap<u16, BTreeSet<u16>> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let block = u16::from_str_radix(words.next()?, 16).ok()?;
            Some((
                block,
                words
                    .filter_map(|w| u16::from_str_radix(w, 16).ok())
                    .collect(),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_walked_rooms_read_back_as_they_were_kept() {
        let mut walked = BTreeMap::new();
        walked.insert(0x01F6, BTreeSet::from([0x0100, 0x0123]));
        walked.insert(0x0083, BTreeSet::from([0x0150]));
        assert_eq!(parse(&to_text(&walked)), walked);
        assert_eq!(
            parse("zz 0100\n01F6 0100 nope\n"),
            BTreeMap::from([(0x01F6, BTreeSet::from([0x0100]))])
        );
    }

    #[test]
    fn a_square_room_over_another_is_two_levels_its_floor_lit_once_walked() {
        let square = |z: f32, cell: u16, level: u8| {
            [
                Tri {
                    pts: [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)],
                    cell,
                    level,
                    ramp: false,
                },
                Tri {
                    pts: [(0.0, 0.0), (10.0, 10.0), (0.0, 10.0)],
                    cell,
                    level,
                    ramp: false,
                },
            ]
            .map(|t| (t, z))
        };
        let tris: Vec<Tri> = square(0.0, 0x100, 0)
            .into_iter()
            .chain(square(6.0, 0x101, 1))
            .map(|(t, _)| t)
            .collect();
        let floors = Floors {
            block: 1,
            levels: vec![0.0, 6.0],
            tris,
            bounds: (0.0, 0.0, 10.0, 10.0),
            cell_level: HashMap::from([(0x100, 0), (0x101, 1)]),
        };
        assert_eq!(floors.level_of(0x101, 6.0), 1);
        assert_eq!(floors.level_of(0x999, 7.0), 1);
        let (ppm, (w, h)) = floors.scale();
        assert_eq!(ppm, MOST_PER_METRE);
        assert_eq!((w, h), (108, 108));
        let look = Look {
            level: 0,
            all_levels: false,
            all_lit: false,
        };
        let dark = picture(&floors, look, &BTreeSet::new());
        let lit = picture(&floors, look, &BTreeSet::from([0x100]));
        let middle = (54 * w + 54) * 4;
        // A room not walked is dark, walked it is lit; outside the room nothing is drawn.
        assert!(lit.bgra[middle] > dark.bgra[middle]);
        assert_eq!(lit.bgra[3], 0);
    }
}
