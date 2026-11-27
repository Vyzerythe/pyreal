//! Lists the physics script tables that carry an appear or disappear script (Create 0x58,
//! Destroy 0x59, Hide 0x74, UnHide 0x75, DisappearDestroy 0x77) and what those scripts do.
//!
//! Usage: `appear_probe DAT_DIR [SETUP...]`

use std::collections::BTreeMap;
use std::sync::Arc;

use pyreal_animation::data::AnimAssets;
use pyreal_dat::RetailDatStore;
use pyreal_primitives::DataId;

const KINDS: [(u32, &str); 5] = [
    (0x58, "Create"),
    (0x59, "Destroy"),
    (0x74, "Hide"),
    (0x75, "UnHide"),
    (0x77, "DisappearDestroy"),
];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::Path::new(&args[1]);
    let store = Arc::new(
        if pyreal_dat::holds_modern_dats(dir) {
            RetailDatStore::open_dir(dir)
        } else {
            RetailDatStore::open_classic_dir(dir)
        }
        .expect("dats"),
    );
    let a = pyreal_world_data::anim_assets::DatAnimAssets::new(Arc::clone(&store));
    let mut scripts: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut tables = 0;
    for id in 0x3400_0000u32..0x3400_0800 {
        let Some(t) = a.script_table(DataId(id)) else {
            continue;
        };
        tables += 1;
        for (k, name) in KINDS {
            if let Some(list) = t.scripts.get(&k) {
                for m in list {
                    println!(
                        "{id:#010X} {name} mod {:.2} -> {:#010X}",
                        m.modifier, m.script_id.0
                    );
                    scripts.entry(m.script_id.0).or_default().push(id);
                }
            }
        }
    }
    println!("== {tables} tables");
    for (s, users) in &scripts {
        let Some(d) = a.script(DataId(*s)) else {
            continue;
        };
        println!(
            "script {s:#010X} used by {} tables, length {:.2}",
            users.len(),
            d.length
        );
        for step in d.steps.iter().take(12) {
            let k = format!("{:?}", step.hook.kind);
            println!("   @{:.2} {}", step.start_time, &k[..k.len().min(160)]);
        }
    }
    for s in &args[2..] {
        let id = DataId(u32::from_str_radix(s.trim_start_matches("0x"), 16).expect("hex"));
        if let Some(setup) = a.setup(id) {
            println!(
                "setup {s}: parts {} script {:?} phs {:?}",
                setup.parts.len(),
                setup.default_script,
                setup.default_phs_table
            );
        }
    }
}
