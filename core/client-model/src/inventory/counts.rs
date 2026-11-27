//! Carried counts: how many of an item the player has, every stack in the main pack, the side
//! packs and worn added up. Item Counts on the HUD and the shortcut bar's supply numbers read it.

use pyreal_client_contract::view::CountBy;
use pyreal_primitives::ObjectId;

use crate::world::World;

impl World {
    /// How many of the items `by` names the player carries. An item with no stack size counts one.
    #[must_use]
    pub fn carried_count(&self, by: &CountBy) -> u32 {
        let Some(player) = self.player else {
            return 0;
        };
        self.carried_items(player)
            .filter_map(|id| self.weenie(id))
            .filter(|w| match by {
                CountBy::Name(name) => w.pwd.name.eq_ignore_ascii_case(name.trim()),
                CountBy::Class(wcid) => w.pwd.wcid == *wcid,
            })
            .map(|w| u32::from(w.pwd.stack_size.unwrap_or(1)).max(1))
            .sum()
    }

    /// Every item `player` carries: the main pack, each side pack's items, and what is worn.
    pub(super) fn carried_items(&self, player: ObjectId) -> impl Iterator<Item = ObjectId> + '_ {
        let main = self.inventory(player);
        let loose = main.into_iter().flat_map(|i| i.items.iter().copied());
        let packed = main
            .into_iter()
            .flat_map(|i| i.containers.iter())
            .filter_map(|c| self.inventory(*c))
            .flat_map(|i| i.items.iter().copied());
        let worn = main
            .into_iter()
            .flat_map(|i| i.placements.iter().map(|p| p.iid));
        loose.chain(packed).chain(worn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RecordingSink;
    use pyreal_protocol::types::{ContentProfile, PublicWeenieDesc};

    const PLAYER: ObjectId = ObjectId(1);
    const SACK: ObjectId = ObjectId(2);

    fn add(w: &mut World, id: u32, pwd: PublicWeenieDesc) {
        let mut wn = crate::weenie::Weenie::new(ObjectId(id));
        wn.pwd = pwd;
        wn.valid = true;
        w.tables.weenies.insert(ObjectId(id), wn);
    }

    fn arrows(stack: u16) -> PublicWeenieDesc {
        PublicWeenieDesc {
            name: "Arrow".into(),
            wcid: 300,
            stack_size: Some(stack),
            ..PublicWeenieDesc::default()
        }
    }

    fn profile(ids: &[u32], container_properties: u32) -> Vec<ContentProfile> {
        ids.iter()
            .map(|id| ContentProfile {
                iid: ObjectId(*id),
                container_properties,
            })
            .collect()
    }

    #[test]
    fn a_carried_count_adds_every_stack_in_every_pack_and_what_is_worn() {
        let mut w = World::new();
        add(&mut w, 1, PublicWeenieDesc::default());
        add(
            &mut w,
            2,
            PublicWeenieDesc {
                items_capacity: Some(24),
                ..PublicWeenieDesc::default()
            },
        );
        add(&mut w, 60, arrows(250));
        add(&mut w, 61, arrows(40));
        add(&mut w, 62, arrows(12));
        add(
            &mut w,
            63,
            PublicWeenieDesc {
                name: "Healing Kit".into(),
                wcid: 301,
                ..PublicWeenieDesc::default()
            },
        );
        w.player = Some(PLAYER);
        let mut sink = RecordingSink::default();
        let mut main = profile(&[60, 63], 0);
        main.extend(profile(&[2], 1));
        w.view_object_contents(PLAYER, &main, &mut sink);
        w.view_object_contents(SACK, &profile(&[61], 0), &mut sink);
        // The wielded arrows count too.
        w.tables
            .inventories
            .get_mut(PLAYER)
            .unwrap()
            .placements
            .push(crate::objects::InventoryPlacement {
                iid: ObjectId(62),
                loc: 0x0080_0000,
                priority: 0,
            });
        assert_eq!(w.carried_count(&CountBy::Name("arrow".into())), 302);
        assert_eq!(w.carried_count(&CountBy::Class(300)), 302);
        assert_eq!(w.carried_count(&CountBy::Name("Healing Kit".into())), 1);
        assert_eq!(w.carried_count(&CountBy::Name("Mana Potion".into())), 0);
    }
}
