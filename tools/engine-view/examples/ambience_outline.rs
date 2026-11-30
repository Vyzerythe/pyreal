//! Prints an ambience's places and its outline, world metres east and north, one per line.
//!
//! Usage: `ambience_outline DAT_DIR AMBIENCE_TOML [LONGEST]` (LONGEST overrides the file's
//! `outline`). Lines are `place X Y` and `outline X Y`, the outline counter-clockwise.

use pyreal_assets::art_pack::ArtPackManifest;
use pyreal_dat::RetailDatStore;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let store = RetailDatStore::open_dir(std::path::Path::new(&a[1])).expect("dats");
    let text = std::fs::read_to_string(&a[2]).expect("the ambience file");
    let m = ArtPackManifest::parse(&format!("[pack]\nname = \"a\"\nformat = 1\n{text}"))
        .expect("an ambience");
    for z in &m.ambiences {
        let longest = a.get(3).map_or(z.outline, |l| l.parse().expect("longest"));
        let places = pyreal_engine::ambience::places(z, &store);
        for p in &places {
            println!("place {} {}", p.x, p.y);
        }
        for p in pyreal_engine::ambience::outline(&places, longest) {
            println!("outline {} {}", p.x, p.y);
        }
    }
}
