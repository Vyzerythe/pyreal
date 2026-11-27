//! Spawn regions: where each observed monster, and each thing found lying on the ground, has been
//! seen, and the few the player picked in the Journal for the map to show ([`Picks`]).
//!
//! A name keeps a few areas, each the outline round its sightings. A sighting inside an area
//! counts there and keeps nothing more; one near an area widens its outline, and one far from all
//! starts another. Areas that come near each other become one, and an outline keeps at most
//! [`CORNERS`] corners, so what is kept stays small however long the player hunts.
//!
//! Things on the ground are kept in their own file ([`file_name`]). A thing's area shows once a
//! second object of that name has turned up in it: a spawn comes back as a new object, and
//! something dropped stays the one object.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use pyreal_primitives::num::math::{cosf, hypotf, sinf};
use pyreal_primitives::ObjectId;
use serde::{Deserialize, Serialize};

/// Metres to a unit of map coordinates: ten landcells.
pub const UNIT_METRES: f32 = 240.0;

/// How near, in map coordinates, a sighting is to an area to count as inside it.
pub const INSIDE: f32 = 0.03;

/// How near a sighting is to an area to widen it rather than start another.
pub const JOIN: f32 = 0.25;

/// The corners kept on an area's outline.
pub const CORNERS: usize = 16;

/// The areas kept for each name.
pub const AREAS_KEPT: usize = 12;

/// The names of things on the ground kept.
pub const ITEMS_KEPT: usize = 400;

/// How long, in seconds, an area where one object alone was seen is kept.
pub const ONE_OBJECT_KEPT: u64 = 86_400;

/// The most monsters and things whose spawn regions the map shows at once.
pub const PICKS_MOST: usize = 5;

/// The picks' colours, one each, the same on the map's list and its regions.
pub const PICK_COLOURS: [u32; PICKS_MOST] = [
    0xFFE0_5A4A,
    0xFFE0_C040,
    0xFF4A_D0B4,
    0xFFB0_6AE8,
    0xFFE8_7AB4,
];

/// A thing lying in the world that cannot be picked up, from its description bits.
pub const STUCK: u32 = 0x4;

/// A corpse, from its description bits.
pub const CORPSE: u32 = 0x2000;

/// An area a name was seen in: its outline's corners as (north, east) map coordinates, how many
/// were seen there, and when last.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub corners: Vec<(f32, f32)>,
    pub seen: u32,
    pub last: u64,
    /// For things on the ground, the objects seen there (two at most) and the last one.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub objects: u8,
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub object: u32,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // LINT-OK: serde's signature.
fn is_zero(n: &u8) -> bool {
    *n == 0
}

#[allow(clippy::trivially_copy_pass_by_ref)] // LINT-OK: serde's signature.
fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

impl Area {
    /// The middle of its corners.
    #[must_use]
    pub fn centre(&self) -> (f32, f32) {
        #[allow(clippy::cast_precision_loss)] // LINT-OK: sixteen corners at most.
        let n = self.corners.len().max(1) as f32;
        let (ns, ew) = self
            .corners
            .iter()
            .fold((0.0, 0.0), |(a, b), (n, e)| (a + n, b + e));
        (ns / n, ew / n)
    }

    /// Whether a thing's area has shown a second object.
    #[must_use]
    pub const fn shown(&self) -> bool {
        self.object == 0 || self.objects >= 2
    }

    fn saw(&mut self, first: bool, wall: u64, object: Option<u32>) {
        if first {
            self.seen += 1;
        }
        self.last = self.last.max(wall);
        if let Some(o) = object {
            if o != self.object {
                self.objects = self.objects.saturating_add(1).min(2);
                self.object = o;
            }
        }
    }
}

/// Where a thing `dx` metres to the player's right and `dy` ahead stands, for a player at map
/// coordinates `at` facing `heading` degrees clockwise from north.
#[must_use]
pub fn spot(at: (f32, f32), heading: f32, dx: f32, dy: f32) -> (f32, f32) {
    let h = heading.to_radians();
    let (s, c) = (sinf(h), cosf(h));
    let east = dx * c + dy * s;
    let north = dy * c - dx * s;
    (at.0 + north / UNIT_METRES, at.1 + east / UNIT_METRES)
}

/// The outline round `points`, (north, east) each: its corners anticlockwise on the map, none in
/// a straight line between two others.
#[must_use]
pub fn outline(mut points: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    // East is x and north is y.
    points.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        (a.1 - o.1) * (b.0 - o.0) - (a.0 - o.0) * (b.1 - o.1)
    };
    let mut hull: Vec<(f32, f32)> = Vec::with_capacity(points.len() * 2);
    for pass in [false, true] {
        let start = hull.len();
        let it: Box<dyn Iterator<Item = &(f32, f32)>> = if pass {
            Box::new(points.iter().rev())
        } else {
            Box::new(points.iter())
        };
        for &p in it {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    hull
}

/// The corners cut to `most`, each time leaving out the one whose loss changes the outline least.
fn cut(corners: &mut Vec<(f32, f32)>, most: usize) {
    while corners.len() > most.max(3) {
        let n = corners.len();
        let area = |i: usize| {
            let (a, b, c) = (corners[(i + n - 1) % n], corners[i], corners[(i + 1) % n]);
            ((b.1 - a.1) * (c.0 - a.0) - (b.0 - a.0) * (c.1 - a.1)).abs()
        };
        let least = (0..n)
            .min_by(|&i, &j| area(i).total_cmp(&area(j)))
            .unwrap_or(0);
        corners.remove(least);
    }
}

fn to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (vx, vy) = (b.1 - a.1, b.0 - a.0);
    let len = vx * vx + vy * vy;
    let t = if len > 0.0 {
        (((p.1 - a.1) * vx + (p.0 - a.0) * vy) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    hypotf(p.1 - (a.1 + vx * t), p.0 - (a.0 + vy * t))
}

/// How far `p` is from the outline `corners`, 0 inside it.
#[must_use]
pub fn distance(corners: &[(f32, f32)], p: (f32, f32)) -> f32 {
    match corners.len() {
        0 => f32::INFINITY,
        1 => hypotf(p.0 - corners[0].0, p.1 - corners[0].1),
        n => {
            let mut inside = n >= 3;
            let mut near = f32::INFINITY;
            for i in 0..n {
                let (a, b) = (corners[i], corners[(i + 1) % n]);
                near = near.min(to_segment(p, a, b));
                if (b.1 - a.1) * (p.0 - a.0) - (b.0 - a.0) * (p.1 - a.1) < 0.0 {
                    inside = false;
                }
            }
            if inside {
                0.0
            } else {
                near
            }
        }
    }
}

/// How far apart two outlines are, by their corners: 0 when one holds a corner of the other.
fn gap(a: &[(f32, f32)], b: &[(f32, f32)]) -> f32 {
    let one = a
        .iter()
        .map(|&p| distance(b, p))
        .fold(f32::INFINITY, f32::min);
    let two = b
        .iter()
        .map(|&p| distance(a, p))
        .fold(f32::INFINITY, f32::min);
    one.min(two)
}

/// A sighting at `at` (north, east) at `wall`: `first` when the monster or thing was not seen a
/// moment ago, and the object for a thing on the ground. Returns whether anything changed.
pub fn record(
    areas: &mut Vec<Area>,
    at: (f32, f32),
    wall: u64,
    first: bool,
    object: Option<u32>,
) -> bool {
    let round = |v: f32| (v * 1000.0).round() / 1000.0;
    let at = (round(at.0), round(at.1));
    if let Some(a) = areas
        .iter_mut()
        .find(|a| distance(&a.corners, at) <= INSIDE)
    {
        if !first && object.is_none_or(|o| o == a.object) {
            return false;
        }
        a.saw(first, wall, object);
        return true;
    }
    let near = areas
        .iter()
        .enumerate()
        .map(|(i, a)| (i, distance(&a.corners, at)))
        .filter(|(_, d)| *d <= JOIN)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i);
    let Some(mut i) = near else {
        areas.push(Area {
            corners: vec![at],
            seen: u32::from(first),
            last: wall,
            objects: u8::from(object.is_some()),
            object: object.unwrap_or(0),
        });
        if areas.len() > AREAS_KEPT {
            if let Some(old) = (0..areas.len()).min_by_key(|&i| areas[i].last) {
                areas.remove(old);
            }
        }
        return true;
    };
    let mut corners = std::mem::take(&mut areas[i].corners);
    corners.push(at);
    areas[i].corners = outline(corners);
    cut(&mut areas[i].corners, CORNERS);
    areas[i].saw(first, wall, object);
    // Areas the wider outline came near become one with it.
    while let Some(j) =
        (0..areas.len()).find(|&j| j != i && gap(&areas[i].corners, &areas[j].corners) <= JOIN)
    {
        let other = areas.remove(j);
        if j < i {
            i -= 1;
        }
        let a = &mut areas[i];
        let mut corners = std::mem::take(&mut a.corners);
        corners.extend(other.corners);
        a.corners = outline(corners);
        cut(&mut a.corners, CORNERS);
        a.seen += other.seen;
        if other.object != 0 && other.object != a.object {
            a.objects = 2;
        }
        a.objects = a.objects.max(other.objects);
        a.last = a.last.max(other.last);
    }
    true
}

/// The areas a thing on the ground was seen in, by its name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Thing {
    pub name: String,
    pub areas: Vec<Area>,
}

/// The file, in the settings folder, a character's things on the ground are kept in.
#[must_use]
pub fn file_name(address: &str, name: &str) -> String {
    let safe = |t: &str| -> String {
        t.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect()
    };
    format!("horizon-ground-items-{}-{}.json", safe(address), safe(name))
}

/// The things one character has found lying on the ground, and those in sight now.
#[derive(Debug, Default)]
pub struct GroundItems {
    /// By name, lower case.
    pub by_name: BTreeMap<String, Thing>,
    path: Option<PathBuf>,
    pub dirty: bool,
    /// The objects counted while they stay in sight.
    in_sight: HashSet<ObjectId>,
    pruned: bool,
}

impl GroundItems {
    /// Read the things kept at `path`; old areas of one object go on the first frame.
    pub fn load(&mut self, path: Option<PathBuf>) {
        let list: Vec<Thing> = path
            .as_ref()
            .and_then(|p| pyreal_client_runtime::platform::files::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        *self = Self {
            by_name: list
                .into_iter()
                .map(|t| (t.name.to_lowercase(), t))
                .collect(),
            path,
            ..Self::default()
        };
    }

    /// Let areas of one object older than [`ONE_OBJECT_KEPT`] go, then the names past
    /// [`ITEMS_KEPT`] seen longest ago.
    pub fn prune(&mut self, wall: u64) {
        for t in self.by_name.values_mut() {
            t.areas
                .retain(|a| a.shown() || wall.saturating_sub(a.last) < ONE_OBJECT_KEPT);
        }
        self.by_name.retain(|_, t| !t.areas.is_empty());
        if self.by_name.len() > ITEMS_KEPT {
            let mut lasts: Vec<(u64, String)> = self
                .by_name
                .iter()
                .map(|(k, t)| (t.areas.iter().map(|a| a.last).max().unwrap_or(0), k.clone()))
                .collect();
            lasts.sort();
            for (_, k) in lasts.iter().take(self.by_name.len() - ITEMS_KEPT) {
                self.by_name.remove(k);
            }
        }
    }

    /// Write the things, when anything changed.
    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let Some(path) = &self.path else {
            return;
        };
        let list: Vec<&Thing> = self.by_name.values().collect();
        let written = serde_json::to_string(&list)
            .map_err(std::io::Error::other)
            .and_then(|text| {
                path.parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::write(path, text))
            });
        if let Err(e) = written {
            tracing::warn!("the things found on the ground were not kept: {e}");
        }
    }

    /// The things in sight this frame, each `(object, name, where)`: one newly in sight is
    /// recorded once.
    pub fn follow(&mut self, things: &[(ObjectId, &str, (f32, f32))], wall: u64) {
        if !self.pruned {
            self.pruned = true;
            self.prune(wall);
        }
        let mut now = HashSet::with_capacity(things.len());
        for &(id, name, at) in things {
            now.insert(id);
            if self.in_sight.contains(&id) {
                continue;
            }
            let t = self
                .by_name
                .entry(name.to_lowercase())
                .or_insert_with(|| Thing {
                    name: name.to_owned(),
                    areas: Vec::new(),
                });
            self.dirty |= record(&mut t.areas, at, wall, true, Some(id.0));
        }
        self.in_sight = now;
    }

    /// Out of the world: nothing is in sight.
    pub fn left_world(&mut self) {
        self.in_sight.clear();
        self.save();
    }
}

/// A monster or thing whose spawn regions the map shows: its name, whether it is a thing on the
/// ground, and which of [`PICK_COLOURS`] it is drawn in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub name: String,
    #[serde(default)]
    pub thing: bool,
    #[serde(default)]
    pub colour: u8,
}

impl Pick {
    /// The colour it is drawn in.
    #[must_use]
    pub fn argb(&self) -> u32 {
        PICK_COLOURS[usize::from(self.colour) % PICKS_MOST]
    }
}

/// Why a pick was refused: the map shows [`PICKS_MOST`] already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full;

/// What the player's map shows the spawn regions of, kept per character in its own file
/// ([`picks_file_name`]).
#[derive(Debug, Default)]
pub struct Picks {
    pub list: Vec<Pick>,
    path: Option<PathBuf>,
    pub dirty: bool,
}

/// The file, in the settings folder, a character's picks are kept in.
#[must_use]
pub fn picks_file_name(address: &str, name: &str) -> String {
    let safe = |t: &str| -> String {
        t.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect()
    };
    format!("horizon-spawn-picks-{}-{}.json", safe(address), safe(name))
}

impl Picks {
    /// Read the picks kept at `path`.
    pub fn load(&mut self, path: Option<PathBuf>) {
        let mut list: Vec<Pick> = path
            .as_ref()
            .and_then(|p| pyreal_client_runtime::platform::files::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        list.truncate(PICKS_MOST);
        *self = Self {
            list,
            path,
            dirty: false,
        };
    }

    /// Write the picks, when they changed.
    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let Some(path) = &self.path else {
            return;
        };
        let written = serde_json::to_string(&self.list)
            .map_err(std::io::Error::other)
            .and_then(|text| {
                path.parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::write(path, text))
            });
        if let Err(e) = written {
            tracing::warn!("the map's spawn regions were not kept: {e}");
        }
    }

    /// Whether the map shows `name`'s regions.
    #[must_use]
    pub fn shown(&self, name: &str, thing: bool) -> bool {
        self.list
            .iter()
            .any(|p| p.thing == thing && p.name.eq_ignore_ascii_case(name))
    }

    /// Show `name`'s regions in the first colour free. One already shown stays as it is; a pick
    /// past [`PICKS_MOST`] is refused and nothing changes.
    ///
    /// # Errors
    /// [`Full`] when the map shows [`PICKS_MOST`] already.
    pub fn add(&mut self, name: &str, thing: bool) -> Result<(), Full> {
        if self.shown(name, thing) {
            return Ok(());
        }
        if self.list.len() >= PICKS_MOST {
            return Err(Full);
        }
        let colour = (0..PICKS_MOST)
            .find(|&c| self.list.iter().all(|p| usize::from(p.colour) != c))
            .unwrap_or(0);
        self.list.push(Pick {
            name: name.to_owned(),
            thing,
            #[allow(clippy::cast_possible_truncation)] // LINT-OK: five colours.
            colour: colour as u8,
        });
        self.dirty = true;
        Ok(())
    }

    /// Stop showing `name`'s regions.
    pub fn remove(&mut self, name: &str, thing: bool) {
        let before = self.list.len();
        self.list
            .retain(|p| p.thing != thing || !p.name.eq_ignore_ascii_case(name));
        self.dirty |= self.list.len() != before;
    }

    /// Stop showing any.
    pub fn clear(&mut self) {
        self.dirty |= !self.list.is_empty();
        self.list.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sighting_inside_an_area_keeps_nothing_new_and_one_near_widens_it() {
        let mut areas = Vec::new();
        assert!(record(&mut areas, (40.0, 30.0), 1, true, None));
        assert!(record(&mut areas, (40.1, 30.0), 2, true, None));
        assert!(record(&mut areas, (40.0, 30.1), 3, true, None));
        assert_eq!(areas.len(), 1);
        assert_eq!(areas[0].corners.len(), 3);
        // Inside the triangle: counted, no corner added.
        assert!(record(&mut areas, (40.03, 30.03), 4, true, None));
        assert_eq!(areas[0].corners.len(), 3);
        assert_eq!(areas[0].seen, 4);
        // The same monster again a moment later, inside: nothing at all changes.
        assert!(!record(&mut areas, (40.03, 30.04), 5, false, None));
        // Far away: a second area.
        record(&mut areas, (45.0, 30.0), 6, true, None);
        assert_eq!(areas.len(), 2);
    }

    #[test]
    fn areas_that_come_near_each_other_become_one() {
        let mut areas = Vec::new();
        record(&mut areas, (40.0, 30.0), 1, true, None);
        record(&mut areas, (40.0, 30.4), 2, true, None);
        assert_eq!(areas.len(), 2);
        record(&mut areas, (40.0, 30.2), 3, true, None);
        assert_eq!(areas.len(), 1, "the sighting between them joins them");
        assert_eq!(areas[0].seen, 3);
    }

    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn an_outline_keeps_at_most_its_corners_however_many_sightings() {
        let mut areas = Vec::new();
        for i in 0..400u32 {
            let a = i as f32 * 0.37;
            let r = 0.05 + (i % 7) as f32 * 0.02;
            record(
                &mut areas,
                (40.0 + r * sinf(a), 30.0 + r * cosf(a)),
                u64::from(i),
                true,
                None,
            );
        }
        assert_eq!(areas.len(), 1);
        assert!(areas[0].corners.len() <= CORNERS);
        assert_eq!(areas[0].seen, 400);
    }

    #[test]
    fn a_thing_s_area_shows_once_a_second_object_turns_up_there() {
        let mut items = GroundItems::default();
        let flower = |id: u32, at: (f32, f32)| (ObjectId(id), "Wild Flower", at);
        items.follow(&[flower(1, (40.0, 30.0))], 10);
        items.follow(&[flower(1, (40.0, 30.0))], 20);
        let areas = &items.by_name["wild flower"].areas;
        assert_eq!((areas[0].seen, areas[0].shown()), (1, false));
        items.follow(&[], 30);
        items.follow(&[flower(2, (40.01, 30.0))], 40);
        let areas = &items.by_name["wild flower"].areas;
        assert_eq!((areas[0].seen, areas[0].shown()), (2, true));
        // An area of one object is let go after a day, one of two kept.
        items.follow(&[flower(3, (44.0, 30.0))], 50);
        items.prune(50 + ONE_OBJECT_KEPT);
        assert_eq!(items.by_name["wild flower"].areas.len(), 1);
    }

    #[test]
    fn a_thing_ahead_of_a_player_facing_east_stands_east_of_the_player() {
        let (ns, ew) = spot((10.0, 20.0), 90.0, 0.0, 240.0);
        assert!((ns - 10.0).abs() < 1e-4 && (ew - 21.0).abs() < 1e-4);
        let (ns, ew) = spot((10.0, 20.0), 0.0, 240.0, 0.0);
        assert!(
            (ns - 10.0).abs() < 1e-4 && (ew - 21.0).abs() < 1e-4,
            "right of north is east"
        );
    }

    #[test]
    fn the_outline_of_a_square_and_a_point_inside_it() {
        let o = outline(vec![
            (0.0, 0.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
            (0.5, 0.5),
        ]);
        assert_eq!(o.len(), 4);
        assert!(distance(&o, (0.5, 0.5)) == 0.0);
        assert!((distance(&o, (0.5, 2.0)) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn the_map_shows_five_picks_at_most_and_a_sixth_is_refused() {
        let mut picks = Picks::default();
        for name in ["A", "B", "C", "D"] {
            assert_eq!(picks.add(name, false), Ok(()));
        }
        assert_eq!(picks.add("Wild Flower", true), Ok(()));
        assert_eq!(picks.add("F", false), Err(Full));
        assert_eq!(picks.list.len(), PICKS_MOST);
        assert!(!picks.shown("F", false), "nothing is replaced");
        // One shown already is no new pick, full or not.
        assert_eq!(picks.add("a", false), Ok(()));
        assert_eq!(picks.list.len(), PICKS_MOST);
        let colours: HashSet<u8> = picks.list.iter().map(|p| p.colour).collect();
        assert_eq!(colours.len(), PICKS_MOST, "each its own colour");
    }

    #[test]
    fn a_cleared_pick_frees_its_place_and_colour_and_clear_all_empties_the_list() {
        let mut picks = Picks::default();
        for name in ["A", "B", "C", "D", "E"] {
            assert_eq!(picks.add(name, false), Ok(()));
        }
        let b = picks.list[1].colour;
        picks.remove("b", false);
        assert!(!picks.shown("B", false));
        assert_eq!(picks.list.len(), 4);
        assert_eq!(picks.list[1].name, "C", "the others keep their order");
        picks.add("Wild Flower", true).expect("room again");
        assert_eq!(picks.list[4].colour, b, "the freed colour is used again");
        // A monster and a thing of one name are two picks.
        picks.remove("Wild Flower", false);
        assert!(picks.shown("Wild Flower", true));
        picks.clear();
        assert!(picks.list.is_empty());
    }

    #[test]
    fn a_character_s_picks_are_kept_between_sessions() {
        let dir = std::env::temp_dir().join(format!("pyreal-picks-{}", std::process::id()));
        let path = dir.join(picks_file_name("127.0.0.1:9000", "Tester"));
        let mut picks = Picks::default();
        picks.load(Some(path.clone()));
        picks.add("Drudge Skulker", false).expect("room");
        picks.add("Wild Flower", true).expect("room");
        picks.save();
        let mut again = Picks::default();
        again.load(Some(path));
        assert_eq!(again.list, picks.list);
        let mut other = Picks::default();
        other.load(Some(dir.join(picks_file_name("127.0.0.1:9000", "Other"))));
        assert!(other.list.is_empty(), "another character has its own");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
