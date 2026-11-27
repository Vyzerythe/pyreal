//! Spell scrolls: the spell one teaches, whether the player knows it, and the unread ones carried.

use std::collections::BTreeSet;

use pyreal_primitives::ObjectId;
use pyreal_protocol::types::PublicWeenieDesc;

use crate::world::World;

/// The spell a scroll teaches, from its public description. `None` for anything not a scroll.
#[must_use]
pub fn scroll_spell(pwd: &PublicWeenieDesc) -> Option<u32> {
    if pwd.obj_type & pyreal_rules::weenie::item_type::WRITABLE == 0 {
        return None;
    }
    pwd.spell_id.map(u32::from).filter(|s| *s != 0)
}

impl World {
    /// Whether the player's spellbook holds `spell`. `None` before the player's description.
    #[must_use]
    pub fn knows_spell(&self, spell: u32) -> Option<bool> {
        self.login_player_desc()?;
        let q = self
            .player_qualities()
            .or_else(|| self.login_player_desc())?;
        Some(
            q.spell_book
                .as_ref()
                .is_some_and(|b| b.contains_key(&spell)),
        )
    }

    /// The spell scrolls in the main pack and the side packs whose spell the player does not
    /// know, the first of each spell, in pack order.
    #[must_use]
    pub fn unknown_scrolls(&self) -> Vec<ObjectId> {
        let Some(player) = self.player else {
            return Vec::new();
        };
        let Some(main) = self.inventory(player) else {
            return Vec::new();
        };
        let items = main.items.iter().chain(
            main.containers
                .iter()
                .filter_map(|c| self.inventory(*c))
                .flat_map(|i| i.items.iter()),
        );
        let mut seen = BTreeSet::new();
        items
            .copied()
            .filter(|id| {
                self.weenie(*id)
                    .and_then(|w| scroll_spell(&w.pwd))
                    .is_some_and(|s| self.knows_spell(s) == Some(false) && seen.insert(s))
            })
            .collect()
    }
}
