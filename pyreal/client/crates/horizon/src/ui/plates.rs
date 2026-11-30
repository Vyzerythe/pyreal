//! Health bars in the names over creatures: what each bar may show, from what the player has
//! seen. The game sends a creature's health only for the selection, so a bar is live for the
//! target alone; another keeps the share it had when it was last the target, greyed. An assess
//! gives the creature's level and, when it succeeds, its maximum health, so the bar can read
//! "118 / 190". The player's own debuffs on it come from the game's "You cast ... on ..." lines,
//! timed by the spell's duration in the data.

use std::collections::HashMap;
use std::sync::Arc;

use pyreal_primitives::ObjectId;

use crate::art::AcArt as _;
use crate::ui::awareness::{HealthBars, Settings, PLATES_FEATURE};
use crate::ui::game::{BlipKind, GameState, Nameplate, Relation};

/// How long a creature that hit the player counts as an attacker, in seconds.
pub const ATTACKER_SECONDS: f64 = 20.0;
/// How long a creature's last seen health is kept, in seconds.
const SEEN_SECONDS: f64 = 600.0;
/// The spell bit for a beneficial spell, which never shows as a debuff.
const BENEFICIAL: u32 = 0x4;

/// What the game's assess told of a creature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Assessed {
    /// Its maximum health, from an assess that succeeded.
    pub max_health: Option<u32>,
    pub level: Option<u32>,
}

/// One of the player's own debuffs on a creature.
#[derive(Debug, Clone, PartialEq)]
pub struct Debuff {
    /// The creature's name, as the game's line gives it.
    pub on: String,
    pub spell: String,
    /// The spell's icon in the data, and its category: a newer spell of the same category
    /// replaces the older.
    pub icon: u32,
    pub category: u32,
    pub ends: f64,
    pub lasts: f64,
}

/// A spell's facts a debuff needs.
#[derive(Debug, Clone, Copy)]
struct SpellFacts {
    icon: u32,
    category: u32,
    duration: f64,
    beneficial: bool,
}

/// What a creature's bar shows this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    /// Its health share, live for the target; `None` shows the name and level alone.
    pub share: Option<f32>,
    /// Its health and maximum, once an assess has given the maximum.
    pub numbers: Option<(u32, u32)>,
    /// The share is the one it had when last the target.
    pub stale: bool,
    pub level: Option<u32>,
    /// The player's own debuffs on it: icon, share of its time left.
    pub debuffs: Vec<(u32, f32)>,
}

/// What the health bars remember across frames.
#[derive(Debug, Default)]
pub struct Plates {
    /// Each creature's health share as it was last the target, and when.
    seen: HashMap<ObjectId, (f32, f64)>,
    /// Who hit the player, by name, and when.
    hits: Vec<(String, f64)>,
    debuffs: Vec<Debuff>,
    spells: Option<Arc<HashMap<String, SpellFacts>>>,
}

impl Plates {
    /// The character left the world: what it cast and what hit it are not the next one's.
    pub fn left_world(&mut self) {
        self.seen.clear();
        self.hits.clear();
        self.debuffs.clear();
    }

    /// Keep up with this frame: the target's health, who hit the player and the player's casts.
    pub fn follow(&mut self, state: &GameState, time: f64, art: &crate::art::Art) {
        if let Some(t) = &state.target {
            if let Some(h) = t.health {
                self.seen.insert(t.id, (h, time));
            }
        }
        self.seen.retain(|_, (_, at)| time - *at < SEEN_SECONDS);
        self.hits.retain(|(_, at)| time - *at < ATTACKER_SECONDS);
        self.debuffs.retain(|d| d.ends > time);
        for line in crate::ui::combat_numbers::frame_lines(state) {
            if let Some(r) = crate::ui::combat_numbers::read(line.chat_type, &line.text) {
                use crate::ui::combat_numbers::{Over, Side};
                if let (Side::Incoming, Some(Over::Named(name))) = (r.hit.side, &r.by) {
                    self.hits.push((name.clone(), time));
                }
                continue;
            }
            if let Some((spell, on)) = cast_on(&line.text) {
                let facts = self.spell(spell, art);
                if let Some(f) = facts.filter(|f| !f.beneficial && f.duration > 0.0) {
                    self.debuffs.retain(|d| {
                        !(d.on == on && (d.category == f.category || d.spell == spell))
                    });
                    self.debuffs.push(Debuff {
                        on: on.to_owned(),
                        spell: spell.to_owned(),
                        icon: f.icon,
                        category: f.category,
                        ends: time + f.duration,
                        lasts: f.duration,
                    });
                }
            }
        }
    }

    /// The facts of the spell named `name`, from the data's spell table, read once.
    fn spell(&mut self, name: &str, art: &crate::art::Art) -> Option<SpellFacts> {
        if self.spells.is_none() {
            self.spells = Some(Arc::new(spell_facts(art).unwrap_or_default()));
        }
        self.spells.as_ref()?.get(name).copied()
    }

    /// Whether `name` hit the player in the last [`ATTACKER_SECONDS`].
    #[must_use]
    pub fn attacked_by(&self, name: &str) -> bool {
        self.hits.iter().any(|(n, _)| n == name)
    }

    /// The bar over `plate`, where the settings and the world have one there.
    #[must_use]
    pub fn bar(
        &self,
        plate: &Nameplate,
        state: &GameState,
        settings: Settings,
        time: f64,
    ) -> Option<Bar> {
        if !state.allows_feature(PLATES_FEATURE) || settings.health_bars == HealthBars::Off {
            return None;
        }
        let target = state.target.as_ref().filter(|t| t.id == plate.id);
        let creature = match plate.kind {
            BlipKind::Creature => true,
            BlipKind::Selected => {
                target.is_some_and(|t| matches!(t.relation, Relation::Hostile | Relation::Engaged))
            }
            _ => false,
        };
        if !creature {
            return None;
        }
        let shown = match settings.health_bars {
            HealthBars::Off => false,
            HealthBars::Target => plate.selected,
            HealthBars::Attackers => plate.selected || self.attacked_by(&plate.name),
            HealthBars::All => true,
        };
        if !shown {
            return None;
        }
        let assessed = state.assessed.get(&plate.id).copied().unwrap_or_default();
        let (share, stale) = match target.and_then(|t| t.health) {
            Some(h) => (Some(h), false),
            None => match self.seen.get(&plate.id) {
                Some((h, _)) => (Some(*h), true),
                None => (None, false),
            },
        };
        let numbers = share.zip(assessed.max_health).map(|(s, max)| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // LINT-OK: health.
            let now = (s.clamp(0.0, 1.0) * max as f32).round() as u32;
            (now, max)
        });
        let debuffs = if settings.bar_debuffs {
            self.debuffs
                .iter()
                .filter(|d| d.on == plate.name)
                .map(|d| {
                    #[allow(clippy::cast_possible_truncation)] // LINT-OK: a share.
                    let left = ((d.ends - time) / d.lasts.max(1.0)).clamp(0.0, 1.0) as f32;
                    (d.icon, left)
                })
                .collect()
        } else {
            Vec::new()
        };
        Some(Bar {
            share,
            numbers,
            stale,
            level: assessed.level.or_else(|| target.and_then(|t| t.level)),
            debuffs,
        })
    }
}

/// The spell and its target in the game's line for a spell the player cast on someone:
/// "You cast Imperil Other VI on Drudge Ravener" and what may follow after a comma.
#[must_use]
pub fn cast_on(text: &str) -> Option<(&str, &str)> {
    let s = crate::ui::combat_numbers::without_timestamp(text.trim());
    let rest = s.strip_prefix("You cast ")?;
    let (spell, on) = rest.split_once(" on ")?;
    let on = on.split(',').next()?.trim_end_matches(['.', '!']).trim();
    (on != "yourself" && !on.is_empty() && !spell.is_empty()).then_some((spell, on))
}

/// Each spell's facts by name, from the spell table of the data the art holds.
fn spell_facts(art: &crate::art::Art) -> Option<HashMap<String, SpellFacts>> {
    use pyreal_assets::Decode as _;
    use pyreal_primitives::AssetSource as _;
    let store = art.ac_data()?;
    let id = pyreal_primitives::DataId(0x0E00_000E);
    let table =
        pyreal_assets::tables::SpellTable::decode_payload(id, &store.read(id).ok()?).ok()?;
    Some(
        table
            .spells
            .values()
            .map(|s| {
                (
                    s.name.clone(),
                    SpellFacts {
                        icon: s.icon,
                        category: s.category,
                        duration: s.duration.map_or(0.0, |d| d.0),
                        beneficial: s.bitfield & BENEFICIAL != 0,
                    },
                )
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::awareness::Settings;
    use crate::ui::game::{ChatLine, Target};

    fn plate(id: u32, name: &str, kind: BlipKind, selected: bool) -> Nameplate {
        Nameplate {
            id: ObjectId(id),
            name: name.into(),
            x: 0.0,
            y: 0.0,
            kind,
            selected,
            bounds: crate::draw::Rect::new(0.0, 0.0, 1.0, 1.0),
            distance: None,
            nearness: 1.0,
        }
    }

    #[test]
    fn leaving_the_world_forgets_the_casts_and_the_attackers() {
        let mut plates = Plates::default();
        plates.debuffs.push(Debuff {
            on: "Drudge Ravener".into(),
            spell: "Imperil Other VI".into(),
            icon: 1,
            category: 2,
            ends: 100.0,
            lasts: 60.0,
        });
        plates.hits.push(("Drudge Ravener".into(), 1.0));
        plates.left_world();
        assert!(plates.debuffs.is_empty() && !plates.attacked_by("Drudge Ravener"));
    }

    #[test]
    fn a_cast_line_names_the_spell_and_who_it_went_on() {
        assert_eq!(
            cast_on("You cast Imperil Other VI on Drudge Ravener"),
            Some(("Imperil Other VI", "Drudge Ravener"))
        );
        assert_eq!(
            cast_on("12:01:02 You cast Fire Vulnerability Other V on Flamma, surpassing Fire Vulnerability Other IV"),
            Some(("Fire Vulnerability Other V", "Flamma"))
        );
        assert_eq!(cast_on("You cast Heal Self VI on yourself"), None);
        assert_eq!(cast_on("Flamma casts Flame Bolt on you"), None);
    }

    #[test]
    fn the_target_s_bar_is_live_and_another_keeps_its_last_share_greyed() {
        let art = crate::art::Art::empty();
        let mut plates = Plates::default();
        let settings = Settings::default();
        let mut state = GameState {
            target: Some(Target {
                id: ObjectId(7),
                name: "Flamma".into(),
                relation: Relation::Engaged,
                health: Some(0.5),
                ..Target::default()
            }),
            ..GameState::default()
        };
        state.assessed.insert(
            ObjectId(7),
            Assessed {
                max_health: Some(190),
                level: Some(48),
            },
        );
        plates.follow(&state, 1.0, &art);
        let live = plates
            .bar(
                &plate(7, "Flamma", BlipKind::Selected, true),
                &state,
                settings,
                1.0,
            )
            .expect("the target's bar");
        assert_eq!(
            (live.share, live.numbers, live.stale, live.level),
            (Some(0.5), Some((95, 190)), false, Some(48))
        );
        // Another selected: Flamma keeps the half it had, greyed, while it is an attacker.
        state.target = None;
        state.new_chat = vec![ChatLine {
            chat_type: u8::try_from(pyreal_client_model::chat::text_type::COMBAT_ENEMY)
                .unwrap_or(0),
            text: "Flamma burns your chest for 27 points of fire damage!".into(),
            window: 0,
        }];
        plates.follow(&state, 2.0, &art);
        let stale = plates
            .bar(
                &plate(7, "Flamma", BlipKind::Creature, false),
                &state,
                settings,
                2.0,
            )
            .expect("an attacker's bar");
        assert_eq!((stale.share, stale.stale), (Some(0.5), true));
        // A creature that neither is the target nor hit the player has no bar by default.
        assert_eq!(
            plates.bar(
                &plate(8, "Drudge", BlipKind::Creature, false),
                &state,
                settings,
                2.0
            ),
            None
        );
        // Past the attacker time it drops out too.
        state.new_chat.clear();
        plates.follow(&state, 2.0 + ATTACKER_SECONDS, &art);
        assert_eq!(
            plates.bar(
                &plate(7, "Flamma", BlipKind::Creature, false),
                &state,
                settings,
                30.0
            ),
            None
        );
    }

    #[test]
    fn people_and_a_world_that_turns_bars_off_have_none() {
        use pyreal_plugin_api::{FeatureRule, WorldPolicy};
        let plates = Plates::default();
        let settings = Settings {
            health_bars: HealthBars::All,
            ..Settings::default()
        };
        let mut state = GameState::default();
        assert!(plates
            .bar(
                &plate(1, "Drudge", BlipKind::Creature, false),
                &state,
                settings,
                0.0
            )
            .is_some());
        assert_eq!(
            plates.bar(
                &plate(2, "Guard", BlipKind::Npc, false),
                &state,
                settings,
                0.0
            ),
            None
        );
        let mut policy = WorldPolicy::published(std::collections::BTreeMap::new());
        policy
            .features
            .insert(PLATES_FEATURE.into(), FeatureRule::Deny);
        state.world_policy = Arc::new(policy);
        assert_eq!(
            plates.bar(
                &plate(1, "Drudge", BlipKind::Creature, false),
                &state,
                settings,
                0.0
            ),
            None
        );
    }
}
