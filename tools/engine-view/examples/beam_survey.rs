//! Lists every emitter Pyreal draws as a beam of light: its picture, the rod's length and colour, and
//! the setups whose default scripts make it, with how many times the landblocks place them.
//!
//! Usage: `beam_survey DAT_DIR` (End of Retail's files, or an older portal.dat and cell.dat)

use std::collections::HashMap;

use pyreal_assets::hook::HookData;
use pyreal_assets::motion::PhysicsScript;
use pyreal_assets::world::{EnvCell, LandblockInfo, ParticleEmitterInfo};
use pyreal_assets::Decode;
use pyreal_dat::{DbType, RetailDatStore};
use pyreal_primitives::DataId;

fn read<T: Decode>(store: &RetailDatStore, kind: DbType, id: DataId) -> Option<T> {
    let bytes = store.read_typed(kind, id).ok()?;
    T::decode_payload_in(store.era_of(id), id, &bytes).ok()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = std::path::Path::new(&a[1]);
    let store = if pyreal_dat::holds_modern_dats(dir) {
        RetailDatStore::open_dir(dir)
    } else {
        RetailDatStore::open_classic_dir(dir)
    }
    .expect("dats");
    // ORDER-OK: counted, then printed sorted.
    let mut placed: HashMap<u32, u32> = HashMap::new();
    // ORDER-OK: counted, then printed sorted.
    let mut blocks: HashMap<u32, std::collections::BTreeMap<u32, u32>> = HashMap::new();
    for id in store.ids_of(DbType::Lbi) {
        if let Some(info) = read::<LandblockInfo>(&store, DbType::Lbi, id) {
            for o in &info.objects {
                *placed.entry(o.id.0).or_insert(0) += 1;
                *blocks
                    .entry(o.id.0)
                    .or_default()
                    .entry(id.0 >> 16)
                    .or_insert(0) += 1;
            }
        }
    }
    for id in store.ids_of(DbType::Cell) {
        if let Some(cell) = read::<EnvCell>(&store, DbType::Cell, id) {
            for o in &cell.static_objects {
                *placed.entry(o.id.0).or_insert(0) += 1;
                *blocks.entry(o.id.0).or_default().entry(id.0).or_insert(0) += 1;
            }
        }
    }
    let mut beams = Vec::new();
    for id in store.ids_of(DbType::ParticleEmitter) {
        let Some(e) = read::<ParticleEmitterInfo>(&store, DbType::ParticleEmitter, id) else {
            continue;
        };
        let gfx = if e.hw_gfxobj_id.0 != 0 {
            e.hw_gfxobj_id
        } else {
            e.gfxobj_id
        };
        let Some(b) = pyreal_engine::beams::beam_of(&store, gfx) else {
            continue;
        };
        let moves = |v: pyreal_primitives::Vec3, most: f32| {
            most.abs() > 1e-4 && (v.x.abs() + v.y.abs() + v.z.abs()) > 1e-4
        };
        let still = !moves(e.a, e.max_a)
            && !moves(e.b, e.max_b)
            && !moves(e.c, e.max_c)
            && e.max_particles <= 4;
        beams.push((id.0, gfx.0, b, still, e.start_scale));
    }
    // Which setups' default scripts make each emitter.
    let mut users: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
    for id in store.ids_of(DbType::Setup) {
        let Some(setup) = read::<pyreal_assets::Setup>(&store, DbType::Setup, id) else {
            continue;
        };
        let script = setup.default_script_id;
        let Some(s) = read::<PhysicsScript>(&store, DbType::PhysicsScript, script) else {
            continue;
        };
        for step in &s.script_data {
            if let HookData::CreateParticle(c) = &step.hook.data {
                if beams.iter().any(|b| b.0 == c.emitter_info_id.0) {
                    users
                        .entry(c.emitter_info_id.0)
                        .or_default()
                        .push((id.0, placed.get(&id.0).copied().unwrap_or(0)));
                }
            }
        }
    }
    for (e, g, b, still, scale) in beams {
        let u: Vec<String> = users
            .get(&e)
            .map(|v| {
                v.iter()
                    .map(|(s, n)| {
                        let at: Vec<String> = blocks
                            .get(s)
                            .map(|b| b.iter().map(|(k, c)| format!("{k:#X}:{c}")).collect())
                            .unwrap_or_default();
                        format!("{s:#010X} x{n} [{}]", at.join(" "))
                    })
                    .collect()
            })
            .unwrap_or_default();
        println!(
            "emitter {e:#010X} rod {g:#010X} {:.2} m x {:.3} m at scale {scale:.1}, colour [{:.2} {:.2} {:.2}], {}; setups: {}",
            b.half * 2.0 * scale,
            b.radius * 2.0 * scale,
            b.colour.x,
            b.colour.y,
            b.colour.z,
            if still { "beam" } else { "moves: drawn as retail's" },
            u.join(", ")
        );
    }
}
