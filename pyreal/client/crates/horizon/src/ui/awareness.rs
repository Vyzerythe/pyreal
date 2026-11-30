//! The Maps and Awareness settings and what the radar draws with them: range rings, a shape for
//! each kind of marker, and the land under the radar: the world drawn from straight above, and
//! nothing until that comes.
//!
//! Each feature asks the world's policy first ([`GameState::allows_feature`]), by the keys in
//! [`pyreal_plugin_api::CLIENT_FEATURES`].

use pyreal_client_contract::overlay::{AboveAsk, AbovePicture};
use pyreal_primitives::Position;

use crate::art::Image;
use crate::draw::{Argb, Rect, WHITE};
use crate::ui::game::{BlipKind, GameState};
use crate::ui::paint::Painter;

/// The world policy's keys for the radar's rings, its marker shapes and the land under it.
pub const RINGS_FEATURE: &str = "radar_rings";
pub const MARKERS_FEATURE: &str = "radar_styles";
pub const LAND_FEATURE: &str = "landscape_radar";
/// The world policy's key for the health bars over creatures, the debuffs on them and the
/// player's own bars.
pub const PLATES_FEATURE: &str = "nameplates";

/// The settings file's keys, in the order the file writes them.
pub const KEYS: [&str; 16] = [
    "radar-rings",
    "radar-markers",
    "mini-map",
    "health-bars",
    "bar-debuffs",
    "own-bars",
    SHOWN[0].2,
    SHOWN[1].2,
    SHOWN[2].2,
    SHOWN[3].2,
    SHOWN[4].2,
    SHOWN[5].2,
    SHOWN[6].2,
    SHOWN[7].2,
    SHOWN[8].2,
    SHOWN[9].2,
];

/// Each kind of marker the radar can leave out: the mark, its box on the Interface page and its
/// key in the settings file, in the order of [`Mark`].
pub const SHOWN: [(Mark, &str, &str); 10] = [
    (Mark::Monster, "Monsters", "radar-show-monsters"),
    (Mark::Person, "People", "radar-show-people"),
    (Mark::Vendor, "Vendors", "radar-show-vendors"),
    (Mark::Player, "Players", "radar-show-players"),
    (Mark::Fellow, "Fellows", "radar-show-fellows"),
    (Mark::Portal, "Portals", "radar-show-portals"),
    (Mark::LifeStone, "Life Stones", "radar-show-life-stones"),
    (Mark::Corpse, "Corpses", "radar-show-corpses"),
    (Mark::Door, "Doors", "radar-show-doors"),
    (Mark::Thing, "Other Things", "radar-show-things"),
];

/// A choice of a setting: its name on the page and its word in the settings file.
pub trait Choice: Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    fn name(self) -> &'static str;
    fn word(self) -> &'static str;
    fn from_word(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|c| c.word() == word)
    }
}

/// The range rings on the radar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RadarRings {
    #[default]
    Off,
    Near,
    Far,
}

impl RadarRings {
    /// The rings' distances, in metres.
    #[must_use]
    pub const fn metres(self) -> &'static [f32] {
        match self {
            Self::Off => &[],
            Self::Near => &[10.0, 20.0],
            Self::Far => &[25.0, 50.0],
        }
    }
}

impl Choice for RadarRings {
    const ALL: &'static [Self] = &[Self::Off, Self::Near, Self::Far];
    fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Near => "10 m and 20 m",
            Self::Far => "25 m and 50 m",
        }
    }
    fn word(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Near => "10-20",
            Self::Far => "25-50",
        }
    }
}

/// How the radar's markers look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RadarMarkers {
    /// The game's own squares in its colours.
    Game,
    /// A shape for each kind.
    #[default]
    Shapes,
}

impl Choice for RadarMarkers {
    const ALL: &'static [Self] = &[Self::Game, Self::Shapes];
    fn name(self) -> &'static str {
        match self {
            Self::Game => "Classic",
            Self::Shapes => "Modern",
        }
    }
    fn word(self) -> &'static str {
        match self {
            Self::Game => "game",
            Self::Shapes => "shapes",
        }
    }
}

/// Where the radar draws the land under its markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MiniMap {
    Off,
    Outdoors,
    /// Outdoors, and in a dungeon the floor the player stands on.
    #[default]
    Dungeons,
}

impl Choice for MiniMap {
    const ALL: &'static [Self] = &[Self::Off, Self::Outdoors, Self::Dungeons];
    fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Outdoors => "Outdoors",
            Self::Dungeons => "Outdoors and in Dungeons",
        }
    }
    fn word(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Outdoors => "outdoors",
            Self::Dungeons => "dungeons",
        }
    }
}

/// Which creatures have a health bar in the name over them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HealthBars {
    Off,
    /// The selection alone.
    Target,
    /// The selection and the creatures that hit the player lately.
    #[default]
    Attackers,
    /// Every creature with a name over it.
    All,
}

impl Choice for HealthBars {
    const ALL: &'static [Self] = &[Self::Off, Self::Target, Self::Attackers, Self::All];
    fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Target => "Target Only",
            Self::Attackers => "Target and Attackers",
            Self::All => "All Nearby",
        }
    }
    fn word(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Target => "target",
            Self::Attackers => "attackers",
            Self::All => "all",
        }
    }
}

/// The Maps and Awareness settings, as the player chose them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub radar_rings: RadarRings,
    pub radar_markers: RadarMarkers,
    pub mini_map: MiniMap,
    pub health_bars: HealthBars,
    /// The player's own debuffs show on a creature's bar.
    pub bar_debuffs: bool,
    /// The player's health, stamina and mana as three thin bars on the screen.
    pub own_bars: bool,
    /// The kinds the radar leaves out, a bit for each by its place in [`SHOWN`].
    pub radar_hidden: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            radar_rings: RadarRings::default(),
            radar_markers: RadarMarkers::default(),
            mini_map: MiniMap::default(),
            health_bars: HealthBars::default(),
            bar_debuffs: true,
            own_bars: false,
            radar_hidden: 0,
        }
    }
}

impl Settings {
    /// The settings file's word for `key`.
    #[must_use]
    pub fn get(self, key: &str) -> Option<&'static str> {
        match key {
            "radar-rings" => Some(self.radar_rings.word()),
            "radar-markers" => Some(self.radar_markers.word()),
            "mini-map" => Some(self.mini_map.word()),
            "health-bars" => Some(self.health_bars.word()),
            "bar-debuffs" => Some(if self.bar_debuffs { "true" } else { "false" }),
            "own-bars" => Some(if self.own_bars { "true" } else { "false" }),
            _ => {
                let i = SHOWN.iter().position(|(_, _, k)| *k == key)?;
                Some(if self.radar_hidden & (1 << i) == 0 {
                    "true"
                } else {
                    "false"
                })
            }
        }
    }

    /// Set `key` from the settings file's word; whether `key` is one of these.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        fn put<C: Choice>(at: &mut C, value: &str) {
            if let Some(c) = C::from_word(value.trim()) {
                *at = c;
            }
        }
        match key {
            "radar-rings" => put(&mut self.radar_rings, value),
            "radar-markers" => put(&mut self.radar_markers, value),
            "mini-map" => put(&mut self.mini_map, value),
            "health-bars" => put(&mut self.health_bars, value),
            "bar-debuffs" => self.bar_debuffs = value.trim() == "true",
            "own-bars" => self.own_bars = value.trim() == "true",
            _ => {
                let Some(i) = SHOWN.iter().position(|(_, _, k)| *k == key) else {
                    return false;
                };
                if value.trim() == "false" {
                    self.radar_hidden |= 1 << i;
                } else {
                    self.radar_hidden &= !(1 << i);
                }
            }
        }
        true
    }

    /// The settings file's lines.
    #[must_use]
    pub fn to_text(self) -> String {
        KEYS.iter()
            .map(|k| format!("{k}={}\n", self.get(k).unwrap_or("")))
            .collect()
    }

    /// The rings the radar draws in `state`'s world: none where the world turns them off.
    #[must_use]
    pub fn rings(self, state: &GameState) -> &'static [f32] {
        if state.allows_feature(RINGS_FEATURE) {
            self.radar_rings.metres()
        } else {
            &[]
        }
    }

    /// Whether the radar draws a shape for each kind in `state`'s world.
    #[must_use]
    pub fn shapes(self, state: &GameState) -> bool {
        self.radar_markers == RadarMarkers::Shapes && state.allows_feature(MARKERS_FEATURE)
    }

    /// Whether the player's own bars show in `state`'s world.
    #[must_use]
    pub fn own_bars(self, state: &GameState) -> bool {
        self.own_bars && state.allows_feature(PLATES_FEATURE)
    }

    /// Whether the radar shows markers of kind `mark`.
    #[must_use]
    pub const fn shows(self, mark: Mark) -> bool {
        self.radar_hidden & (1 << mark as u16) == 0
    }

    /// Whether the radar marks the corpses of the player's kills.
    #[must_use]
    pub fn kill_corpses(self, state: &GameState) -> bool {
        state.allows_feature(MARKERS_FEATURE)
    }

    /// Whether the radar draws the floor of the dungeon `state` stands in under it.
    #[must_use]
    pub fn dungeon_floor(self, state: &GameState) -> bool {
        self.mini_map == MiniMap::Dungeons
            && state.in_dungeon
            && state.allows_feature(LAND_FEATURE)
            && state.allows_feature(crate::ui::dungeon::FEATURE)
    }

    /// Whether the radar draws the land under it where `state` stands.
    #[must_use]
    pub fn land(self, state: &GameState) -> bool {
        self.mini_map != MiniMap::Off
            && !state.in_dungeon
            && state.here.is_some()
            && state.allows_feature(LAND_FEATURE)
    }
}

/// What a marker stands for, for its shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Monster,
    Person,
    Vendor,
    Player,
    Fellow,
    Portal,
    LifeStone,
    Corpse,
    Door,
    Thing,
}

/// The description bits that pick a marker's shape.
pub mod bits {
    pub const VENDOR: u32 = 0x0200;
    pub const DOOR: u32 = 0x1000;
    pub const CORPSE: u32 = 0x2000;
    pub const LIFESTONE: u32 = 0x4000;
    pub const PORTAL: u32 = 0x0004_0000;
}

/// The mark of a blip of `kind` whose description bits are `bitfield`.
#[must_use]
pub const fn mark_of(kind: BlipKind, bitfield: u32, fellow: bool) -> Mark {
    match kind {
        BlipKind::Player | BlipKind::Fellow if fellow => Mark::Fellow,
        BlipKind::Fellow => Mark::Fellow,
        BlipKind::Player => Mark::Player,
        BlipKind::Creature => Mark::Monster,
        _ if bitfield & bits::VENDOR != 0 => Mark::Vendor,
        BlipKind::Npc => Mark::Person,
        _ if bitfield & bits::LIFESTONE != 0 => Mark::LifeStone,
        _ if bitfield & bits::PORTAL != 0 => Mark::Portal,
        BlipKind::Portal => Mark::Portal,
        _ if bitfield & bits::CORPSE != 0 => Mark::Corpse,
        _ if bitfield & bits::DOOR != 0 => Mark::Door,
        _ => Mark::Thing,
    }
}

/// The colour of a mark's shape; a player's is the game's own, which tells player killers apart.
#[must_use]
pub const fn mark_colour(mark: Mark, game: Argb) -> Argb {
    match mark {
        Mark::Monster => 0xFFFF_7050,
        Mark::Person => 0xFFF0_E070,
        Mark::Vendor => 0xFFE8_B040,
        Mark::Player => {
            if game == 0 {
                0xFF70_C0FF
            } else {
                game
            }
        }
        Mark::Fellow => 0xFF66_E58F,
        Mark::Portal => 0xFFD0_90FF,
        Mark::LifeStone => 0xFF90_D0FF,
        Mark::Corpse => 0xFFC8_C8C8,
        Mark::Door => 0xFFE0_9050,
        Mark::Thing => 0xFFE0_E0E0,
    }
}

/// A filled round of radius `r` about `(cx, cy)`, a row of pixels at a time.
pub fn disc(p: &mut Painter<'_>, (cx, cy): (f32, f32), r: f32, c: Argb) {
    let mut y = -r;
    while y < r {
        let w = (r * r - (y + 0.5) * (y + 0.5)).max(0.0).sqrt();
        p.fill(Rect::new(cx - w, cy + y, 2.0 * w, 1.0), c);
        y += 1.0;
    }
}

/// A ring of radius `r` and width `w` about `(cx, cy)`; `dashed` leaves every other stretch out.
pub fn ring(p: &mut Painter<'_>, (cx, cy): (f32, f32), r: f32, w: f32, c: Argb, dashed: bool) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // LINT-OK: a few hundred.
    let n = (r * std::f32::consts::TAU / 1.2).max(8.0) as usize;
    for i in 0..n {
        if dashed && (i / 5) % 2 == 1 {
            continue;
        }
        #[allow(clippy::cast_precision_loss)] // LINT-OK: a few hundred.
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let (s, co) = (
            pyreal_primitives::num::math::sinf(a),
            pyreal_primitives::num::math::cosf(a),
        );
        p.fill(
            Rect::new(cx + co * r - w / 2.0, cy + s * r - w / 2.0, w, w),
            c,
        );
    }
}

/// A straight stroke of width `w` from `a` to `b`.
pub fn stroke(p: &mut Painter<'_>, a: (f32, f32), b: (f32, f32), w: f32, c: Argb) {
    let len = pyreal_primitives::num::math::hypotf(b.0 - a.0, b.1 - a.1);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // LINT-OK: short strokes.
    let n = (len / 0.8).max(1.0) as usize;
    for i in 0..=n {
        #[allow(clippy::cast_precision_loss)] // LINT-OK: short strokes.
        let t = i as f32 / n as f32;
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        p.fill(Rect::new(x - w / 2.0, y - w / 2.0, w, w), c);
    }
}

/// `mark`'s shape at `at`, `k` pixels to a layout unit, in `colour`.
pub fn draw_mark(p: &mut Painter<'_>, mark: Mark, at: (f32, f32), k: f32, colour: Argb) {
    let s = 3.5 * k;
    let (x, y) = at;
    let rows = |p: &mut Painter<'_>, r: f32, c: Argb, width: &dyn Fn(f32) -> f32, top: f32| {
        let mut dy = -r;
        while dy <= top {
            let w = width(dy);
            p.fill(Rect::new(x - w, y + dy, 2.0 * w, 1.0), c);
            dy += 1.0;
        }
    };
    match mark {
        Mark::Monster => disc(p, at, s, colour),
        Mark::Person => disc(p, at, s * 0.8, colour),
        Mark::Player => {
            disc(p, at, s + 1.2 * k, WHITE);
            disc(p, at, s, colour);
        }
        Mark::Fellow => {
            let (r, c) = (s + 2.0 * k, s + 0.8 * k);
            rows(p, r, WHITE, &|dy| (dy + r) * 0.6, r * 0.7);
            rows(p, c, colour, &|dy| (dy + c) * 0.6 - 0.4 * k, c * 0.7);
        }
        Mark::Vendor => {
            disc(p, at, s + 0.8 * k, 0xFF60_4010);
            disc(p, at, s, colour);
            p.fill(
                Rect::new(x - 0.5 * k, y - s * 0.6, 1.5 * k, s * 1.2),
                0xFF60_4010,
            );
        }
        Mark::Portal => {
            let r = s + 1.5 * k;
            rows(p, r, colour, &|dy| r - dy.abs(), r);
        }
        Mark::LifeStone => {
            ring(p, at, s + 0.5 * k, 1.4 * k, colour, false);
            disc(p, at, 1.4 * k, colour);
        }
        Mark::Corpse => {
            let r = s * 0.8;
            stroke(p, (x - r, y - r), (x + r, y + r), 1.6 * k, colour);
            stroke(p, (x - r, y + r), (x + r, y - r), 1.6 * k, colour);
        }
        Mark::Door => {
            p.fill(Rect::new(x - s, y - s, 2.0 * s, 2.0 * s), 0xFF60_3010);
            p.fill(
                Rect::new(x - s + 1.0, y - s + 1.0, 2.0 * s - 2.0, 2.0 * s - 2.0),
                colour,
            );
        }
        Mark::Thing => p.fill(
            Rect::new(x - 2.0 * k, y - 2.0 * k, 4.0 * k, 4.0 * k),
            colour,
        ),
    }
}

/// A see-through arrowhead on the marker at `at`, drawn with it so it fades with it: pointing up
/// for a marker on a level above and down for one below, two stacked for two or more levels away.
pub fn level_sign(p: &mut Painter<'_>, at: (f32, f32), k: f32, (up, two): (bool, bool)) {
    let (half, tall) = if two {
        (2.6 * k, 2.4 * k)
    } else {
        (3.0 * k, 3.2 * k)
    };
    let head = |p: &mut Painter<'_>, top: f32| {
        let mut dy = 0.0;
        while dy < tall {
            let t = (dy + 0.5) / tall;
            let w = half * if up { t } else { 1.0 - t };
            p.fill(Rect::new(at.0 - w, top + dy, 2.0 * w, 1.0), 0xBFFF_F6E4);
            dy += 1.0;
        }
    };
    if two {
        let step = 1.7 * k;
        let top = at.1 - (tall + step) / 2.0;
        head(p, top);
        head(p, top + step);
    } else {
        head(p, at.1 - tall / 2.0);
    }
}

/// An arrowhead on stairs at `at`, outlined to stand out on any floor: up for stairs that climb
/// from the level shown, down for stairs that lead below it.
pub fn stair_sign(p: &mut Painter<'_>, at: (f32, f32), k: f32, up: bool) {
    let (half, tall) = (4.5 * k, 5.0 * k);
    for (grow, colour) in [(1.2 * k, 0xB000_0000), (0.0, 0xE6FF_F6E4)] {
        let (h, w) = (tall + 2.0 * grow, half + 1.4 * grow);
        let top = at.1 - h / 2.0;
        let mut dy = 0.0;
        while dy < h {
            let t = (dy + 0.5) / h;
            let half_w = w * if up { t } else { 1.0 - t };
            p.fill(
                Rect::new(at.0 - half_w, top + dy, 2.0 * half_w, 1.0),
                colour,
            );
            dy += 1.0;
        }
    }
}

/// Multiply the opacity of everything drawn since `from` (the list's mark) by `a`.
pub fn fade_from(p: &mut Painter<'_>, from: usize, a: f32) {
    if a >= 1.0 {
        return;
    }
    for q in p.list.quads.get_mut(from..).unwrap_or_default() {
        q.colour = crate::draw::with_alpha(q.colour, a);
    }
}

/// The rings at `metres` on a radar centred on `centre` whose `radius` pixels reach `range`
/// metres, each named at its lower right; those past the rim are left out.
pub fn draw_rings(
    p: &mut Painter<'_>,
    centre: (f32, f32),
    radius: f32,
    range: f32,
    metres: &[f32],
) {
    let k = p.scale;
    let label = crate::ui::paint::TextStyle::new(crate::art::Family::Body, 10.0, 0xD0F0_E6C8)
        .edge(0xFF00_0000);
    for &m in metres {
        let r = m / range * radius;
        if r > radius - 2.0 * k || r < 18.0 * k {
            continue;
        }
        ring(p, centre, r, 1.0 * k, 0x80F0_E6C8, true);
        #[allow(clippy::cast_possible_truncation)] // LINT-OK: tens of metres.
        let text = format!("{} m", m as i32);
        let w = p.measure(&label, &text);
        p.text(
            &label,
            centre.0 + r * 0.707 - w / 2.0 + 2.0 * k,
            centre.1 + r * 0.707 - 4.0 * k,
            &text,
        );
    }
}

/// How far from where the land was drawn the radar may move before it is drawn again, in its
/// pixels.
const REDRAW_PIXELS: f32 = 0.6;

/// A round picture's key, where it was drawn about, what from, its reach and its radius.
type Drawn = (String, (f64, f64), u64, f32, f32);

/// A round picture under the radar: the land outdoors or a dungeon's floor about where the
/// player stands, at the radar's own size, drawn again as the player moves.
#[derive(Debug, Default)]
pub struct Ground {
    /// The picture's key, where it was drawn about in metres (north, east), what it was drawn
    /// from, its reach in metres and its radius in pixels.
    drawn: Option<Drawn>,
    serial: u64,
}

impl Ground {
    /// Whether a picture is drawn under the radar.
    #[must_use]
    pub fn is_drawn(&self) -> bool {
        self.drawn.is_some()
    }

    /// Let the picture go, so the art does not keep it.
    pub fn let_go(&mut self, art: &crate::art::Art) {
        if let Some((key, ..)) = self.drawn.take() {
            art.let_go(&key);
        }
    }

    /// The picture `make` draws about `here` (metres north and east) on a radar centred on
    /// `centre`, `radius` pixels reaching `range` metres, turned to `heading` (degrees clockwise
    /// from north up the radar). It is drawn again when the player has moved, or `from` (what it
    /// is drawn from) has changed.
    pub fn draw(
        &mut self,
        p: &mut Painter<'_>,
        (here, from): ((f64, f64), u64),
        centre: (f32, f32),
        (radius, range, heading): (f32, f32, f32),
        make: impl FnOnce() -> Image,
    ) {
        let per_pixel = range / radius.max(1.0);
        let stale = self.drawn.as_ref().is_none_or(|(_, at, was, reach, r)| {
            #[allow(clippy::cast_possible_truncation)] // LINT-OK: metres within the world.
            let moved = pyreal_primitives::num::math::hypotf(
                (here.0 - at.0) as f32,
                (here.1 - at.1) as f32,
            );
            *was != from
                || (*reach - range).abs() > 0.01
                || (*r - radius).abs() > 0.5
                || moved > per_pixel * REDRAW_PIXELS
        });
        if stale {
            self.let_go(p.art);
            // One count for every radar, so two interfaces sharing art never share a key.
            static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            self.serial = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            let key = format!("awareness.ground.{}", self.serial);
            let image = make();
            p.art.cached(&key, || Some(image));
            self.drawn = Some((key, here, from, range, radius));
        }
        let Some((key, at, ..)) = &self.drawn else {
            return;
        };
        let Some(sprite) = p.art.cached(key, || None) else {
            return;
        };
        // Where the picture's middle stands now, the player having moved since it was drawn.
        #[allow(clippy::cast_possible_truncation)] // LINT-OK: a metre or less.
        let (north, east) = (
            (at.0 - here.0) as f32 / per_pixel,
            (at.1 - here.1) as f32 / per_pixel,
        );
        let turn = (-heading).to_radians();
        let (s, c) = (
            pyreal_primitives::num::math::sinf(turn),
            pyreal_primitives::num::math::cosf(turn),
        );
        let (dx, dy) = (east * c + north * s, east * s - north * c);
        let side = 2.0 * radius;
        p.sprite_turned(
            &sprite,
            Rect::new(centre.0 + dx - radius, centre.1 + dy - radius, side, side),
            WHITE,
            turn,
        );
    }
}

/// How bright the land is under the markers, so they stay clear on it.
const LAND_DIM: f32 = 0.62;

/// How far past the radar's reach the picture from above goes, as a share of the reach, so the
/// player walks on a while before it is drawn again.
const ABOVE_MARGIN: f32 = 1.4;

/// How far the player walks, as a share of the reach, before it is asked for again.
const ABOVE_AGAIN: f32 = 0.2;

/// How much of the picture's colour is kept, the rest grey, so the markers stay clear on it.
const ABOVE_COLOUR: f32 = 0.75;

/// Metres from `a` to `b`, on the landscape.
fn metres_apart(a: &Position, b: &Position) -> (f32, f32) {
    let (an, ae) = crate::ui::panels::map::spot(a);
    let (bn, be) = crate::ui::panels::map::spot(b);
    #[allow(clippy::cast_possible_truncation)] // LINT-OK: metres within the world.
    (((bn - an) * 240.0) as f32, ((be - ae) * 240.0) as f32)
}

/// The picture from above to ask for at `at` for a radar `radius` pixels reaching `range`
/// metres: `last` again while it still serves, so the world is not drawn again for nothing.
#[must_use]
pub fn above_ask(last: Option<AboveAsk>, at: Position, range: f32, radius: f32) -> AboveAsk {
    let across = (2.0 * range * ABOVE_MARGIN / 25.0).ceil() * 25.0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // LINT-OK: 128 to 512.
    let size = ((2.0 * radius * ABOVE_MARGIN / 64.0).ceil() * 64.0).clamp(128.0, 512.0) as u32;
    if let Some(l) = last {
        let (n, e) = metres_apart(&l.at, &at);
        if (l.across - across).abs() < 0.5
            && l.size == size
            && n.abs().max(e.abs()) < range * ABOVE_AGAIN
        {
            return l;
        }
    }
    AboveAsk { at, across, size }
}

/// A name for `picture`, never nought: another for the same ask drawn again has another name.
#[must_use]
pub fn above_name(picture: &AbovePicture) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let ask = &picture.ask;
    let o = ask.at.frame.origin;
    (
        ask.at.cell.0,
        o.x.to_bits(),
        o.y.to_bits(),
        ask.across.to_bits(),
        ask.size,
        picture.drawn,
    )
        .hash(&mut h);
    h.finish() | 1
}

/// Where `at` stands from the middle of `picture`, metres north and east, while the picture
/// reaches `range` metres all round it.
#[must_use]
pub fn above_offset(picture: &AbovePicture, at: &Position, range: f32) -> Option<(f32, f32)> {
    let (n, e) = metres_apart(&picture.ask.at, at);
    (n.abs().max(e.abs()) + range <= picture.ask.across / 2.0).then_some((n, e))
}

/// The round under a radar `radius` pixels reaching `range` metres, cut from `picture` about
/// `offset` (metres north and east of its middle), north up, dimmed and greyed a little.
#[must_use]
pub fn above_round(picture: &AbovePicture, offset: (f32, f32), range: f32, radius: f32) -> Image {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // LINT-OK: hundreds.
    let side = (2.0 * radius).ceil().max(2.0) as usize;
    #[allow(clippy::cast_precision_loss)] // LINT-OK: hundreds of pixels.
    let half = side as f32 / 2.0;
    let n = picture.ask.size as usize;
    let mut bgra = vec![0u8; side * side * 4];
    if n == 0 || picture.bgra.len() < n * n * 4 {
        return Image {
            width: u32::try_from(side).unwrap_or(0),
            height: u32::try_from(side).unwrap_or(0),
            bgra,
        };
    }
    #[allow(clippy::cast_precision_loss)] // LINT-OK: hundreds of pixels.
    let per_metre = n as f32 / picture.ask.across;
    #[allow(clippy::cast_precision_loss)] // LINT-OK: hundreds of pixels.
    let (cx, cy) = (
        n as f32 / 2.0 + offset.1 * per_metre,
        n as f32 / 2.0 - offset.0 * per_metre,
    );
    let at = |x: usize, y: usize, c: usize| {
        f32::from(picture.bgra[(y.min(n - 1) * n + x.min(n - 1)) * 4 + c])
    };
    for row in 0..side {
        for col in 0..side {
            #[allow(clippy::cast_precision_loss)] // LINT-OK: hundreds of pixels.
            let (px, py) = (col as f32 + 0.5 - half, row as f32 + 0.5 - half);
            let r = pyreal_primitives::num::math::hypotf(px, py) / half;
            if r > 1.0 {
                continue;
            }
            let (fx, fy) = (
                (cx + px / half * range * per_metre - 0.5).max(0.0),
                (cy + py / half * range * per_metre - 0.5).max(0.0),
            );
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // LINT-OK: pixels.
            let (ix, iy) = (fx as usize, fy as usize);
            let (tx, ty) = (fx - fx.floor(), fy - fy.floor());
            let mut v = [0.0f32; 3];
            for (c, out) in v.iter_mut().enumerate() {
                *out = at(ix, iy, c) * (1.0 - tx) * (1.0 - ty)
                    + at(ix + 1, iy, c) * tx * (1.0 - ty)
                    + at(ix, iy + 1, c) * (1.0 - tx) * ty
                    + at(ix + 1, iy + 1, c) * tx * ty;
            }
            let grey = 0.114 * v[0] + 0.587 * v[1] + 0.299 * v[2];
            let i = (row * side + col) * 4;
            for c in 0..3 {
                let shade = (grey + (v[c] - grey) * ABOVE_COLOUR) * LAND_DIM;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                // LINT-OK: a colour channel, clamped.
                {
                    bgra[i + c] = shade.round().clamp(0.0, 255.0) as u8;
                }
            }
            let edge = ((1.0 - r) * half).clamp(0.0, 1.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // LINT-OK: alpha.
            {
                bgra[i + 3] = (edge * 235.0).round() as u8;
            }
        }
    }
    Image {
        width: u32::try_from(side).unwrap_or(0),
        height: u32::try_from(side).unwrap_or(0),
        bgra,
    }
}

/// How far apart, in seconds, a kill line and its corpse's coming may be.
const KILL_CORPSE_SECONDS: f64 = 20.0;

/// The creature a corpse's name tells of: "Corpse of" or "Treasure of" and its name.
#[must_use]
pub fn corpse_of(name: &str) -> Option<&str> {
    ["Corpse of ", "Treasure of "]
        .iter()
        .find_map(|p| name.trim().strip_prefix(p))
        .map(crate::ui::monsters::plain_name)
        .filter(|n| !n.is_empty())
}

/// The corpses of the player's own kills, which the radar shows though the game's radar does
/// not: each kill line claims a corpse of that name that comes within
/// [`KILL_CORPSE_SECONDS`] of it.
#[derive(Debug, Default)]
pub struct Kills {
    /// Kills not yet matched to a corpse: the name, lowercased, and when.
    kills: Vec<(String, f64)>,
    /// Corpses not yet matched to a kill: the creature's name, lowercased, and when first seen.
    corpses: std::collections::HashMap<pyreal_primitives::ObjectId, (String, f64)>,
    /// Every corpse seen, so one is matched only when it first comes.
    seen: std::collections::HashSet<pyreal_primitives::ObjectId>,
    /// The corpses of the player's kills still in the world.
    pub ours: std::collections::HashSet<pyreal_primitives::ObjectId>,
}

impl Kills {
    /// Reads this frame's kill lines and the corpses about the player at `now` (seconds).
    pub fn follow(&mut self, state: &GameState, now: f64) {
        for line in crate::ui::combat_numbers::frame_lines(state) {
            if let Some(kill) = crate::ui::combat_numbers::killed(line.chat_type, &line.text) {
                let name = crate::ui::monsters::plain_name(&kill.name).to_lowercase();
                self.kills.push((name, now));
            }
        }
        let mut present = std::collections::HashSet::new();
        for t in &state.targets {
            if !state
                .blip_bits
                .get(&t.id)
                .is_some_and(|b| b & bits::CORPSE != 0)
            {
                continue;
            }
            present.insert(t.id);
            if self.seen.insert(t.id) {
                if let Some(of) = corpse_of(&t.name) {
                    self.corpses.insert(t.id, (of.to_lowercase(), now));
                }
            }
        }
        // Each kill takes the corpse of its name nearest it in time.
        let mut i = 0;
        while i < self.kills.len() {
            let (name, at) = &self.kills[i];
            let found = self
                .corpses
                .iter()
                .filter(|(_, (n, t))| n == name && (t - at).abs() <= KILL_CORPSE_SECONDS)
                .min_by(|a, b| ((a.1).1 - at).abs().total_cmp(&((b.1).1 - at).abs()))
                .map(|(id, _)| *id);
            if let Some(id) = found {
                self.corpses.remove(&id);
                self.ours.insert(id);
                self.kills.swap_remove(i);
            } else {
                i += 1;
            }
        }
        self.kills.retain(|(_, t)| now - t <= KILL_CORPSE_SECONDS);
        self.corpses
            .retain(|id, (_, t)| now - *t <= KILL_CORPSE_SECONDS && present.contains(id));
        self.seen.retain(|id| present.contains(id));
        self.ours.retain(|id| present.contains(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(x: f32, y: f32) -> Position {
        Position {
            cell: pyreal_primitives::CellId(0xA9B4_0023),
            frame: pyreal_primitives::Frame::new(
                pyreal_primitives::Vec3::new(x, y, 10.0),
                pyreal_primitives::Quat::IDENTITY,
            ),
        }
    }

    /// The picture from above is asked for again only once the player has walked a fifth of the
    /// reach, or the radar zoomed.
    #[test]
    fn the_radar_asks_for_the_world_from_above_again_only_when_it_must() {
        let first = above_ask(None, place(96.0, 60.0), 77.0, 120.0);
        assert!(first.across >= 2.0 * 77.0 * ABOVE_MARGIN);
        assert_eq!(first.size % 64, 0);
        let near = above_ask(Some(first), place(96.0 + 10.0, 60.0 - 5.0), 77.0, 120.0);
        assert_eq!(near, first, "ten metres on, the same picture serves");
        let far = above_ask(Some(first), place(96.0 + 20.0, 60.0), 77.0, 120.0);
        assert_ne!(far.at, first.at, "twenty metres on, a new one is asked for");
        let zoomed = above_ask(Some(first), place(96.0, 60.0), 154.0, 120.0);
        assert!(zoomed.across > first.across);
        let big = above_ask(None, place(96.0, 60.0), 300.0, 400.0);
        assert_eq!(big.size, 512, "never more than 512 pixels");
    }

    /// The round is cut about the player from where they stand in the picture: a mark 20 metres
    /// east of the picture's middle is at the round's middle once the player stands on it.
    #[test]
    fn the_round_is_cut_from_the_picture_about_the_player() {
        let size = 128u32;
        let n = size as usize;
        let mut bgra = vec![0u8; n * n * 4];
        // 200 metres across: a pixel is 1.5625 m; 20 m east is 12.8 pixels.
        for (y, x) in [(64usize, 76usize), (64, 77), (63, 76), (63, 77)] {
            bgra[(y * n + x) * 4..(y * n + x) * 4 + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
        let picture = AbovePicture {
            drawn: 1,
            ask: AboveAsk {
                at: place(96.0, 60.0),
                across: 200.0,
                size,
            },
            bgra,
        };
        let standing = place(116.0, 60.0);
        let offset = above_offset(&picture, &standing, 50.0).expect("the picture covers it");
        assert!((offset.0).abs() < 0.01 && (offset.1 - 20.0).abs() < 0.01);
        assert!(
            above_offset(&picture, &standing, 90.0).is_none(),
            "a reach past the picture's edge is not served"
        );
        let round = above_round(&picture, offset, 50.0, 32.0);
        assert_eq!((round.width, round.height), (64, 64));
        let px = |x: usize, y: usize| round.bgra[(y * 64 + x) * 4];
        assert!(px(32, 32) > 100, "the mark is under the player");
        assert!(px(8, 32) < 10, "and nowhere else");
        assert_eq!(round.bgra[3], 0, "the corners are cut away");
        // The same ask drawn again, once more of the world has loaded, has a name of its own.
        let again = AbovePicture {
            drawn: 2,
            ..picture.clone()
        };
        assert_ne!(above_name(&picture), above_name(&again));
    }

    #[test]
    fn each_setting_reads_back_the_word_it_writes_and_unknown_words_change_nothing() {
        let mut s = Settings {
            radar_rings: RadarRings::Far,
            radar_markers: RadarMarkers::Shapes,
            mini_map: MiniMap::Outdoors,
            health_bars: HealthBars::All,
            bar_debuffs: false,
            own_bars: true,
            radar_hidden: 0b10_1000_0001,
        };
        let mut back = Settings::default();
        for line in s.to_text().lines() {
            let (k, v) = line.split_once('=').expect("key=value");
            assert!(back.set(k, v));
        }
        assert_eq!(back, s);
        assert!(s.set("radar-rings", "sideways"));
        assert_eq!(s.radar_rings, RadarRings::Far);
        assert!(!s.set("radar-zoom", "2"));
        // Monsters, corpses and other things left out; the rest shown.
        assert!(!s.shows(Mark::Monster) && !s.shows(Mark::Corpse) && !s.shows(Mark::Thing));
        assert!(s.shows(Mark::Person) && s.shows(Mark::Door));
        assert!(s.set("radar-show-monsters", "true"));
        assert!(s.shows(Mark::Monster));
        assert!(Settings::default()
            .to_text()
            .contains("radar-show-doors=true\n"));
    }

    #[test]
    fn a_world_that_turns_a_feature_off_has_the_radar_draw_as_retail_does() {
        use pyreal_plugin_api::{FeatureRule, WorldPolicy};
        let s = Settings {
            radar_rings: RadarRings::Near,
            radar_markers: RadarMarkers::Shapes,
            mini_map: MiniMap::Outdoors,
            ..Settings::default()
        };
        let mut state = GameState {
            here: Some((42.0, 33.0)),
            ..GameState::default()
        };
        assert_eq!(s.rings(&state), &[10.0, 20.0]);
        assert!(s.shapes(&state) && s.land(&state));
        state.in_dungeon = true;
        assert!(!s.land(&state));
        state.in_dungeon = false;
        let mut policy = WorldPolicy::published(std::collections::BTreeMap::new());
        for key in [RINGS_FEATURE, MARKERS_FEATURE, LAND_FEATURE] {
            policy.features.insert(key.into(), FeatureRule::Deny);
        }
        state.world_policy = std::sync::Arc::new(policy);
        assert!(s.rings(&state).is_empty());
        assert!(!s.shapes(&state) && !s.land(&state));
    }

    #[test]
    fn a_corpse_s_name_tells_of_the_creature() {
        assert_eq!(
            corpse_of("Corpse of Drudge Skulker"),
            Some("Drudge Skulker")
        );
        assert_eq!(
            corpse_of("Treasure of the Olthoi Queen"),
            Some("Olthoi Queen")
        );
        assert_eq!(corpse_of("Drudge Skulker"), None);
        assert_eq!(corpse_of("Corpse of "), None);
    }

    #[test]
    fn the_corpses_of_the_player_s_kills_are_kept_and_no_others() {
        use crate::ui::game::{Blip, ChatLine};
        use pyreal_primitives::ObjectId;
        let corpse = |id: u32, name: &str| Blip {
            id: ObjectId(id),
            dx: 3.0,
            dy: 4.0,
            kind: BlipKind::Item,
            colour: 0,
            shape: 0,
            name: name.into(),
        };
        let frame = |corpses: &[Blip], lines: &[&str]| {
            let mut state = GameState {
                targets: corpses.to_vec(),
                ..GameState::default()
            };
            for c in corpses {
                state.blip_bits.insert(c.id, bits::CORPSE);
            }
            state.new_chat = lines
                .iter()
                .map(|t| ChatLine {
                    chat_type: 0,
                    text: (*t).into(),
                    window: 0,
                })
                .collect();
            state
        };
        let mut kills = Kills::default();
        // Someone else's corpse, there before any kill of that name.
        let old = corpse(1, "Corpse of Drudge Skulker");
        kills.follow(&frame(std::slice::from_ref(&old), &[]), 0.0);
        kills.follow(
            &frame(std::slice::from_ref(&old), &["You killed Drudge Skulker!"]),
            30.0,
        );
        assert!(kills.ours.is_empty());
        // The kill's corpse comes a few seconds after the line; a second of that name is not it.
        let mine = corpse(2, "Corpse of Drudge Skulker");
        let other = corpse(3, "Corpse of Drudge Skulker");
        kills.follow(&frame(&[old.clone(), mine.clone()], &[]), 33.0);
        kills.follow(
            &frame(&[old.clone(), mine.clone(), other.clone()], &[]),
            34.0,
        );
        assert_eq!(kills.ours, [ObjectId(2)].into_iter().collect());
        // A corpse that is not a creature's, or a kill of another name, is not matched.
        kills.follow(
            &frame(std::slice::from_ref(&mine), &["You killed Banderling!"]),
            40.0,
        );
        kills.follow(
            &frame(&[mine.clone(), corpse(4, "Corpse of Mosswart")], &[]),
            41.0,
        );
        assert_eq!(kills.ours.len(), 1);
        // Gone once the corpse is.
        kills.follow(&frame(&[], &[]), 50.0);
        assert!(kills.ours.is_empty());
    }

    #[test]
    fn a_marker_s_shape_follows_what_its_description_says_it_is() {
        assert_eq!(mark_of(BlipKind::Creature, 0, false), Mark::Monster);
        assert_eq!(mark_of(BlipKind::Npc, bits::VENDOR, false), Mark::Vendor);
        assert_eq!(mark_of(BlipKind::Npc, 0, false), Mark::Person);
        assert_eq!(mark_of(BlipKind::Player, 0, true), Mark::Fellow);
        assert_eq!(
            mark_of(BlipKind::Portal, bits::LIFESTONE, false),
            Mark::LifeStone
        );
        assert_eq!(mark_of(BlipKind::Item, bits::CORPSE, false), Mark::Corpse);
        assert_eq!(mark_of(BlipKind::Item, bits::DOOR, false), Mark::Door);
        // A player keeps the game's colour, which tells a player killer apart.
        assert_eq!(mark_colour(Mark::Player, 0xFFFF_0000), 0xFFFF_0000);
    }
}
