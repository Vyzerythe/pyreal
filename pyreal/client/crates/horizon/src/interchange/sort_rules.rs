//! The per-character sort rules file (`characters/<server>_<character>.json`, versions 1 to 3,
//! and the Lua script's file of the same shape) to and from Loot Sorting's rules.
//!
//! A rule in that file holds classes and name parts and one pack. A class is one of 43 numbers; an
//! item has exactly one, and a name match beats a class match. Pyreal's rules pick by kind
//! (any overlap of item types), by description bits, by name, or by part of a name, and the first
//! rule that picks an item wins. So an import puts every name rule first, then the description
//! kinds, then the type kinds, with Miscellaneous last, and an export reports where the two read
//! an item differently. The Scroll and Foci classes are name rules too, and go with the names.

use pyreal_primitives::ObjectId;
use pyreal_rules::weenie::{bitfield, item_type as t};
use serde_json::{json, Value};

use super::{cut, whole, Report, MAX_TEXT};
use crate::ui::panels::sort::{SortBy, SortRule};

/// The most rules a sort rules file holds.
pub const MAX_RULES: usize = 64;
/// The most classes in one rule.
pub const MAX_CLASSES: usize = 32;
/// The most name parts in one rule.
pub const MAX_NAMES: usize = 16;
/// The longest name part, in characters.
pub const MAX_NAME: usize = 64;
/// The side pack numbers a sort rules file allows.
pub const MAX_PACK: i64 = 32;

const BOOK: i64 = 33;
const SCROLL: i64 = 42;
const FOCI: i64 = 38;
const MISC: i64 = 8;
const HEALING_KIT: i64 = 29;
const LOCKPICK: i64 = 30;

/// The sort rules file's class names, by number.
const CLASS_NAMES: [&str; 43] = [
    "Unknown",
    "Melee Weapon",
    "Armor",
    "Clothing",
    "Jewelry",
    "Monster",
    "Food",
    "Money",
    "Misc",
    "Missile Weapon",
    "Container",
    "Gem",
    "Spell Component",
    "Key",
    "Portal",
    "Trade Note",
    "Mana Stone",
    "Plant",
    "Base Cooking",
    "Base Alchemy",
    "Base Fletching",
    "Crafted Cooking",
    "Crafted Alchemy",
    "Crafted Fletching",
    "Player",
    "Vendor",
    "Door",
    "Corpse",
    "Lifestone",
    "Healing Kit",
    "Lockpick",
    "Wand Staff Orb",
    "Bundle",
    "Book",
    "Journal",
    "Sign",
    "Housing",
    "Npc",
    "Foci",
    "Salvage",
    "Ust",
    "Services",
    "Scroll",
];

/// The classes that are an item type bit, with the bit.
const TYPE_CLASSES: &[(i64, u32)] = &[
    (1, t::MELEE_WEAPON),
    (2, t::ARMOR),
    (3, t::CLOTHING),
    (4, t::JEWELRY),
    (6, t::FOOD),
    (7, t::MONEY),
    (8, t::MISC),
    (9, t::MISSILE_WEAPON),
    (11, t::GEM),
    (12, t::SPELL_COMPONENTS),
    (13, t::KEY),
    (15, t::PROMISSORY_NOTE),
    (16, t::MANASTONE),
    (18, t::CRAFT_COOKING_BASE),
    (19, t::CRAFT_ALCHEMY_BASE),
    (20, t::CRAFT_FLETCHING_BASE),
    (22, t::CRAFT_ALCHEMY_INTERMEDIATE),
    (23, t::CRAFT_FLETCHING_INTERMEDIATE),
    (31, t::CASTER),
    (33, t::WRITABLE),
    (39, t::TINKERING_MATERIAL),
    (40, t::TINKERING_TOOL),
];

/// The classes the other tool's own classifier never returns, so a rule naming one matches nothing.
const DEAD: &[i64] = &[17, 21, 32, 34, 35];

/// The classes an item in a pack is never.
const NOT_CARRIED: &[i64] = &[0, 5, 10, 14, 24, 25, 26, 27, 28, 36, 37, 41];

/// A class by its name: "Gem", "Healing Kit"; a number the file has no class for by number.
fn class_name(c: i64) -> String {
    usize::try_from(c)
        .ok()
        .and_then(|i| CLASS_NAMES.get(i))
        .map_or_else(|| format!("class {c}"), |n| (*n).to_owned())
}

/// What an import made: the rules for the character, and what happened to the file's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Import {
    pub rules: Vec<SortRule>,
    pub report: Report,
}

/// What an export made: the file's text and what could not be said in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Export {
    pub text: String,
    pub report: Report,
}

/// One rule of a sort rules file, as read.
struct Read {
    on: bool,
    classes: Vec<i64>,
    names: Vec<String>,
    pack: i64,
    pack_id: u32,
}

fn read_rule(e: &Value) -> Option<Read> {
    let o = e.as_object()?;
    let mut classes = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let add_class = |classes: &mut Vec<i64>, c: i64| {
        if (0..=1000).contains(&c) && !classes.contains(&c) && classes.len() < MAX_CLASSES {
            classes.push(c);
        }
    };
    let add_name = |names: &mut Vec<String>, n: &str| {
        let n = cut(n.trim(), MAX_NAME);
        let n = n.trim_end().to_owned();
        if !n.is_empty()
            && !names.iter().any(|x| x.eq_ignore_ascii_case(&n))
            && names.len() < MAX_NAMES
        {
            names.push(n);
        }
    };
    let list_c = o.get("classes").and_then(Value::as_array);
    let list_n = o.get("names").and_then(Value::as_array);
    if list_c.is_some() || list_n.is_some() {
        for c in list_c.into_iter().flatten().filter_map(whole) {
            add_class(&mut classes, c);
        }
        for n in list_n.into_iter().flatten().filter_map(Value::as_str) {
            add_name(&mut names, n);
        }
    } else if o
        .get("kind")
        .and_then(Value::as_str)
        .is_some_and(|k| k.eq_ignore_ascii_case("name"))
    {
        add_name(
            &mut names,
            o.get("text").and_then(Value::as_str).unwrap_or(""),
        );
    } else {
        // The other tool reads a rule with no class as a spell component rule.
        add_class(&mut classes, o.get("class").and_then(whole).unwrap_or(12));
    }
    Some(Read {
        on: o.get("on").and_then(Value::as_bool).unwrap_or(true),
        classes,
        names,
        pack: o
            .get("pack")
            .and_then(whole)
            .unwrap_or(1)
            .clamp(1, MAX_PACK),
        pack_id: o
            .get("packId")
            .and_then(whole)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0),
    })
}

/// The pack a rule sends items to: its id while the character carries it, else its number among
/// the carried packs, else the id kept for when the pack comes back; `ObjectId(0)` with neither.
fn resolve(r: &Read, packs: &[ObjectId]) -> (ObjectId, bool) {
    if r.pack_id != 0 && packs.contains(&ObjectId(r.pack_id)) {
        return (ObjectId(r.pack_id), false);
    }
    let by_number = usize::try_from(r.pack - 1)
        .ok()
        .and_then(|i| packs.get(i))
        .copied();
    if let Some(p) = by_number {
        return (p, r.pack_id != 0);
    }
    (ObjectId(r.pack_id), false)
}

/// Loot Sorting's rules from a sort rules file's text; `packs` are the character's side packs, top
/// first, for rules that name a pack by number. An error says why the text is not such a file.
///
/// # Errors
/// Text over the limit, or that is not a JSON object.
pub fn import(text: &str, packs: &[ObjectId]) -> Result<Import, String> {
    if text.len() > MAX_TEXT {
        return Err("That text is too long to be a sort rules file.".to_owned());
    }
    let root: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| "That text is not a sort rules file.".to_owned())?;
    let Some(root) = root.as_object() else {
        return Err("That text is not a sort rules file.".to_owned());
    };
    if !root.contains_key("rules") {
        return Err("That text has no sort rules in it.".to_owned());
    }
    let list: &[Value] = root
        .get("rules")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);
    let mut out = Import::default();
    if list.len() > MAX_RULES {
        out.report
            .skipped
            .push(format!("{} rules over {MAX_RULES}", list.len() - MAX_RULES));
    }
    let (mut names, mut bits, mut kinds, mut misc) = (vec![], vec![], vec![], vec![]);
    for (i, e) in list.iter().take(MAX_RULES).enumerate() {
        let n = i + 1;
        let Some(r) = read_rule(e) else {
            out.report.skipped.push(format!("Rule {n}: unreadable"));
            continue;
        };
        if r.classes.is_empty() && r.names.is_empty() {
            out.report.skipped.push(format!("Rule {n}: empty"));
            continue;
        }
        if !r.on {
            out.report.skipped.push(format!("Rule {n}: switched off"));
            continue;
        }
        let (pack, by_number) = resolve(&r, packs);
        let mut notes: Vec<String> = Vec::new();
        let mut made = 0;
        for name in &r.names {
            names.push(SortRule {
                pack,
                by: SortBy::Has(name.clone()),
            });
            made += 1;
        }
        let (mut mask, mut bit_mask, mut want_misc) = (0, 0, false);
        let mut has_texts: Vec<&str> = Vec::new();
        let book = r.classes.contains(&BOOK);
        for &c in &r.classes {
            if let Some((_, m)) = TYPE_CLASSES.iter().find(|(k, _)| *k == c) {
                match c {
                    MISC => {
                        want_misc = true;
                        notes.push("Misc takes any Misc item".to_owned());
                    }
                    BOOK => {
                        mask |= m;
                        notes.push("books include scrolls".to_owned());
                    }
                    _ => mask |= m,
                }
            } else if c == HEALING_KIT {
                bit_mask |= bitfield::HEALER;
            } else if c == LOCKPICK {
                bit_mask |= bitfield::LOCKPICK;
            } else if c == SCROLL {
                if !book {
                    has_texts.push("Scroll");
                    notes.push("scrolls by name".to_owned());
                }
            } else if c == FOCI {
                has_texts.push("Foci of");
            } else if DEAD.contains(&c) {
                notes.push(format!("{} matches nothing", class_name(c)));
            } else if NOT_CARRIED.contains(&c) || c > 42 {
                notes.push(format!("{} is never in a pack", class_name(c)));
            }
        }
        if bit_mask != 0 {
            bits.push(SortRule {
                pack,
                by: SortBy::Bits(bit_mask),
            });
            made += 1;
        }
        for h in has_texts {
            names.push(SortRule {
                pack,
                by: SortBy::Has(h.to_owned()),
            });
            made += 1;
        }
        if mask != 0 {
            kinds.push(SortRule {
                pack,
                by: SortBy::Kind(mask),
            });
            made += 1;
        }
        if want_misc {
            misc.push(SortRule {
                pack,
                by: SortBy::Kind(t::MISC),
            });
            made += 1;
        }
        if made == 0 {
            let why = if notes.is_empty() {
                "nothing to sort by".to_owned()
            } else {
                notes.join(", ")
            };
            out.report.skipped.push(format!("Rule {n}: {why}"));
            continue;
        }
        if pack.0 == 0 {
            notes.push("no pack".to_owned());
        } else if !packs.contains(&pack) {
            notes.push("pack not with you".to_owned());
        } else if by_number {
            notes.push("pack by number".to_owned());
        }
        if notes.is_empty() {
            out.report.kept += 1;
        } else {
            out.report
                .changed
                .push(format!("Rule {n}: {}", notes.join(", ")));
        }
    }
    for part in [names, bits, kinds, misc] {
        out.rules.extend(part);
    }
    Ok(out)
}

/// The classes a Pyreal kind mask covers, and the bits of it that are in no class.
fn classes_of(mask: u32) -> (Vec<i64>, u32) {
    let mut classes = Vec::new();
    let mut left = mask;
    for (c, m) in TYPE_CLASSES {
        if mask & m != 0 {
            classes.push(*c);
            left &= !m;
            if *c == BOOK {
                classes.push(SCROLL);
            }
        }
    }
    (classes, left)
}

/// One rule of a sort rules file being filled.
struct Fill {
    pack: ObjectId,
    number: i64,
    classes: Vec<i64>,
    names: Vec<String>,
}

/// A sort rules file for a character's rules; `packs` are the character's side packs, top first.
#[must_use]
pub fn export(rules: &[SortRule], packs: &[ObjectId]) -> Export {
    let mut report = Report::default();
    let mut fills: Vec<Fill> = Vec::new();
    let mut order = precedence(rules, packs);
    for (i, rule) in rules.iter().enumerate() {
        let n = i + 1;
        let Some(number) = packs.iter().position(|p| *p == rule.pack) else {
            let why = if rule.pack.0 == 0 {
                "no pack"
            } else {
                "pack not with you"
            };
            report.skipped.push(format!("Rule {n}: {why}"));
            continue;
        };
        let number = i64::try_from(number + 1).unwrap_or(i64::MAX);
        if number > MAX_PACK {
            report
                .skipped
                .push(format!("Rule {n}: pack over {MAX_PACK}"));
            continue;
        }
        let mut notes = std::mem::take(&mut order[i]);
        let mut classes = Vec::new();
        let mut names = Vec::new();
        match &rule.by {
            SortBy::Kind(mask) => {
                let (found, left) = classes_of(*mask);
                classes = found;
                if left != 0 {
                    notes.push("some kinds have no match".to_owned());
                }
                if classes.contains(&MISC) {
                    notes.push("Misc only when nothing else fits".to_owned());
                }
            }
            SortBy::Bits(b) => {
                if b & bitfield::HEALER != 0 {
                    classes.push(HEALING_KIT);
                }
                if b & bitfield::LOCKPICK != 0 {
                    classes.push(LOCKPICK);
                }
                if b & !(bitfield::HEALER | bitfield::LOCKPICK) != 0 {
                    notes.push("some kinds have no match".to_owned());
                }
            }
            SortBy::Name(name) => {
                names.push(name.clone());
                notes.push("matches part of a name".to_owned());
            }
            SortBy::Has(name) => names.push(name.clone()),
            SortBy::Mark(_) => {
                report.skipped.push(format!("Rule {n}: marks"));
                continue;
            }
        }
        let names: Vec<String> = names
            .into_iter()
            .map(|name| {
                let cut_name = cut(name.trim(), MAX_NAME);
                if cut_name.chars().count() < name.trim().chars().count() {
                    notes.push(format!("name cut to {MAX_NAME}"));
                }
                cut_name.trim_end().to_owned()
            })
            .filter(|name| !name.is_empty())
            .collect();
        if classes.is_empty() && names.is_empty() {
            report.skipped.push(format!("Rule {n}: nothing to match"));
            continue;
        }
        // Rules one after another to the same pack are one rule in the file while it has room.
        if let Some(last) = fills.last_mut().filter(|f| {
            f.pack == rule.pack
                && f.names.len() + names.len() <= MAX_NAMES
                && f.classes.len() + classes.len() <= MAX_CLASSES
        }) {
            for c in classes {
                if !last.classes.contains(&c) {
                    last.classes.push(c);
                }
            }
            for name in names {
                if !last.names.iter().any(|x| x.eq_ignore_ascii_case(&name)) {
                    last.names.push(name);
                }
            }
        } else {
            fills.push(Fill {
                pack: rule.pack,
                number,
                classes,
                names,
            });
        }
        if notes.is_empty() {
            report.kept += 1;
        } else {
            report
                .changed
                .push(format!("Rule {n}: {}", notes.join(", ")));
        }
    }
    if fills.len() > MAX_RULES {
        report.skipped.push(format!(
            "{} rules over {MAX_RULES}",
            fills.len() - MAX_RULES
        ));
        fills.truncate(MAX_RULES);
    }
    Export {
        text: file_text(&fills),
        report,
    }
}

/// For each rule, where the other tool would take it ahead of a rule above it to another pack: it
/// tries names before classes, and healing kits and lockpicks before the other classes.
fn precedence(rules: &[SortRule], packs: &[ObjectId]) -> Vec<Vec<String>> {
    let live = |r: &&SortRule| packs.contains(&r.pack);
    rules
        .iter()
        .enumerate()
        .map(|(j, r)| {
            let above = |pick: fn(&SortBy) -> bool| {
                live(&r)
                    && rules[..j]
                        .iter()
                        .filter(live)
                        .any(|a| pick(&a.by) && a.pack != r.pack)
            };
            match r.by {
                SortBy::Name(_) | SortBy::Has(_)
                    if above(|b| matches!(b, SortBy::Kind(_) | SortBy::Bits(_))) =>
                {
                    vec!["names go first".to_owned()]
                }
                SortBy::Bits(_) if above(|b| matches!(b, SortBy::Kind(_))) => {
                    vec!["kits and picks go first".to_owned()]
                }
                _ => Vec::new(),
            }
        })
        .collect()
}

fn file_text(fills: &[Fill]) -> String {
    let rules: Vec<Value> = fills
        .iter()
        .map(|f| {
            let mut classes = f.classes.clone();
            classes.sort_unstable();
            let by_name = classes.is_empty();
            json!({
                "on": true,
                "classes": classes,
                "names": f.names,
                // The first entry the old way, for an older reader of the file.
                "kind": if by_name { "name" } else { "class" },
                "class": classes.first().copied().unwrap_or(12),
                "text": if by_name { f.names.first().cloned().unwrap_or_default() } else { String::new() },
                "pack": f.number,
                "packId": f.pack.0,
            })
        })
        .collect();
    let file = json!({
        "version": 3,
        "rules": rules,
        "settings": {
            "auto": true,
            "settleSec": 5,
            "gapMs": 300,
            "sortInCombat": false,
            "orderInPacks": true,
            "orderKindFirst": false,
            "windowOpen": false,
        },
        "packsFixed": true,
    });
    let mut text = serde_json::to_string_pretty(&file).unwrap_or_default();
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PACKS: [ObjectId; 3] = [
        ObjectId(0x8000_000A),
        ObjectId(0x8000_000B),
        ObjectId(0x8000_000C),
    ];

    fn file(rules: &Value) -> String {
        json!({"version": 3, "rules": rules, "packsFixed": true}).to_string()
    }

    fn rule(classes: &[i64], names: &[&str], pack: i64, pack_id: u32) -> Value {
        json!({"on": true, "classes": classes, "names": names, "pack": pack, "packId": pack_id})
    }

    #[test]
    fn name_rules_come_first_then_description_kinds_then_type_kinds_with_misc_last() {
        let text = file(&json!([
            rule(&[8, 11, 13], &[], 1, 0x8000_000A),
            rule(&[29, 30], &["Shield"], 2, 0x8000_000B),
            rule(&[42, 38], &[], 3, 0x8000_000C),
        ]));
        let got = import(&text, &PACKS).unwrap();
        let by: Vec<SortBy> = got.rules.iter().map(|r| r.by.clone()).collect();
        assert_eq!(
            by,
            [
                SortBy::Has("Shield".into()),
                SortBy::Has("Scroll".into()),
                SortBy::Has("Foci of".into()),
                SortBy::Bits(bitfield::HEALER | bitfield::LOCKPICK),
                SortBy::Kind(t::GEM | t::KEY),
                SortBy::Kind(t::MISC),
            ]
        );
        assert_eq!(got.rules[0].pack, PACKS[1]);
        assert_eq!(got.rules[5].pack, PACKS[0]);
    }

    #[test]
    fn a_pack_is_its_id_while_carried_then_its_number_then_the_id_kept() {
        let one = |pack, id| {
            import(&file(&json!([rule(&[11], &[], pack, id)])), &PACKS)
                .unwrap()
                .rules[0]
                .pack
        };
        assert_eq!(one(3, 0x8000_000A), PACKS[0]);
        assert_eq!(one(2, 0), PACKS[1]);
        assert_eq!(one(2, 0x7777), PACKS[1]);
        assert_eq!(one(9, 0x7777), ObjectId(0x7777));
        assert_eq!(one(9, 0), ObjectId(0));
    }

    #[test]
    fn dead_and_never_carried_classes_and_switched_off_rules_are_reported() {
        let text = file(&json!([
            rule(&[17, 5, 11], &[], 1, 0),
            {"on": false, "classes": [11], "names": [], "pack": 1},
            rule(&[17], &[], 1, 0),
        ]));
        let got = import(&text, &PACKS).unwrap();
        assert_eq!(got.rules.len(), 1);
        assert_eq!(
            got.report.changed,
            ["Rule 1: Plant matches nothing, Monster is never in a pack"]
        );
        assert_eq!(
            got.report.skipped,
            ["Rule 2: switched off", "Rule 3: Plant matches nothing"]
        );
    }

    #[test]
    fn older_files_and_the_lua_scripts_file_read_one_entry_a_rule() {
        let v1 = r#"{"rules":[{"kind":"class","class":11,"pack":2},{"kind":"name","text":"Ruby","pack":1}]}"#;
        let got = import(v1, &PACKS).unwrap();
        let by: Vec<SortBy> = got.rules.iter().map(|r| r.by.clone()).collect();
        assert_eq!(by, [SortBy::Has("Ruby".into()), SortBy::Kind(t::GEM)]);
        assert_eq!(got.rules[1].pack, PACKS[1]);
        // The Lua script saved no rules as an empty table.
        assert!(import(r#"{"rules":{}}"#, &PACKS).unwrap().rules.is_empty());
    }

    #[test]
    fn odd_input_is_refused_or_trimmed_without_a_panic() {
        assert!(import("", &PACKS).is_err());
        assert!(import("[1,2]", &PACKS).is_err());
        assert!(import(r#"{"settings":{}}"#, &PACKS).is_err());
        assert!(import(&"x".repeat(MAX_TEXT + 1), &PACKS).is_err());
        let deep = "[".repeat(5000);
        assert!(import(&deep, &PACKS).is_err());
        let odd = r#"{"rules":[7,null,"a",{"classes":"x"},{"classes":[1e300,-4,"z",11.4],"names":[3,"  "," ok "],"pack":"two","packId":-1}]}"#;
        let got = import(odd, &PACKS).unwrap();
        // A rule with no list reads as a spell component rule, as the other tool reads it.
        assert_eq!(got.rules.len(), 3);
        let long = "n".repeat(100);
        let text = file(&json!([rule(&[], &[long.as_str()], 1, 0)]));
        match &import(&text, &PACKS).unwrap().rules[0].by {
            SortBy::Has(n) => assert_eq!(n.chars().count(), MAX_NAME),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn rules_past_the_limits_are_dropped_and_reported() {
        let many: Vec<Value> = (0..70).map(|_| rule(&[11], &[], 1, 0)).collect();
        let got = import(&file(&Value::Array(many)), &PACKS).unwrap();
        assert_eq!(got.rules.len(), MAX_RULES);
        assert!(got.report.skipped.iter().any(|s| s == "6 rules over 64"));
        let names: Vec<String> = (0..30).map(|i| format!("name{i}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let got = import(&file(&json!([rule(&[], &refs, 1, 0)])), &PACKS).unwrap();
        assert_eq!(got.rules.len(), MAX_NAMES);
    }

    #[test]
    fn export_names_classes_and_packs_and_keeps_pack_ids() {
        let rules = vec![
            SortRule {
                pack: PACKS[1],
                by: SortBy::Kind(t::GEM | t::MONEY | t::PROMISSORY_NOTE),
            },
            SortRule {
                pack: PACKS[1],
                by: SortBy::Has("Shield".into()),
            },
            SortRule {
                pack: PACKS[2],
                by: SortBy::Kind(t::WRITABLE),
            },
        ];
        let out = export(&rules, &PACKS);
        let v: Value = serde_json::from_str(&out.text).unwrap();
        assert_eq!(v["version"], 3);
        assert_eq!(v["packsFixed"], true);
        assert_eq!(v["rules"].as_array().unwrap().len(), 2);
        assert_eq!(v["rules"][0]["classes"], json!([7, 11, 15]));
        assert_eq!(v["rules"][0]["names"], json!(["Shield"]));
        assert_eq!(v["rules"][0]["pack"], 2);
        assert_eq!(v["rules"][0]["packId"], 0x8000_000Bu32);
        assert_eq!(v["rules"][1]["classes"], json!([33, 42]));
        assert_eq!(v["rules"][1]["pack"], 3);
        assert!(out.report.skipped.is_empty());
    }

    #[test]
    fn export_skips_marks_missing_packs_and_says_where_the_tool_reads_differently() {
        let rules = vec![
            SortRule {
                pack: PACKS[0],
                by: SortBy::Kind(t::MISC | t::GAMEBOARD),
            },
            SortRule {
                pack: PACKS[1],
                by: SortBy::Name("Ruby".into()),
            },
            SortRule {
                pack: PACKS[2],
                by: SortBy::Mark(crate::ui::panels::marks::Mark::Junk),
            },
            SortRule {
                pack: ObjectId(0),
                by: SortBy::Kind(t::GEM),
            },
            SortRule {
                pack: ObjectId(9),
                by: SortBy::Kind(t::GEM),
            },
            SortRule {
                pack: PACKS[2],
                by: SortBy::Bits(bitfield::HEALER),
            },
        ];
        let out = export(&rules, &PACKS);
        let skipped = out.report.skipped.join("|");
        assert_eq!(
            skipped,
            "Rule 3: marks|Rule 4: no pack|Rule 5: pack not with you"
        );
        assert_eq!(
            out.report.changed,
            [
                "Rule 1: some kinds have no match, Misc only when nothing else fits",
                "Rule 2: names go first, matches part of a name",
                "Rule 6: kits and picks go first",
            ]
        );
    }

    #[test]
    fn export_stays_within_the_files_limits() {
        let many: Vec<SortRule> = (0..100)
            .map(|i| SortRule {
                pack: PACKS[i % 2],
                by: SortBy::Has(format!("part {i}")),
            })
            .collect();
        let out = export(&many, &PACKS);
        let v: Value = serde_json::from_str(&out.text).unwrap();
        assert_eq!(v["rules"].as_array().unwrap().len(), MAX_RULES);
        assert!(out
            .report
            .skipped
            .iter()
            .any(|s| s.ends_with("rules over 64")));
        let one_pack: Vec<SortRule> = (0..40)
            .map(|i| SortRule {
                pack: PACKS[0],
                by: SortBy::Has(format!("n{i}")),
            })
            .collect();
        let v: Value = serde_json::from_str(&export(&one_pack, &PACKS).text).unwrap();
        for r in v["rules"].as_array().unwrap() {
            assert!(r["names"].as_array().unwrap().len() <= MAX_NAMES);
        }
        let long = SortRule {
            pack: PACKS[0],
            by: SortBy::Has("m".repeat(90)),
        };
        let out = export(&[long], &PACKS);
        assert!(out.report.changed.iter().any(|s| s.contains("cut to 64")));
    }

    #[test]
    fn import_export_import_is_stable() {
        let text = file(&json!([
            rule(&[8, 11, 13, 33], &["Shield", "Axe"], 1, 0x8000_000A),
            rule(&[29, 30, 6], &[], 2, 0x8000_000B),
            rule(&[42, 38, 19, 22], &["Opal"], 3, 0x8000_000C),
            rule(&[39], &[], 1, 0x8000_000A),
        ]));
        let first = import(&text, &PACKS).unwrap();
        let exported = export(&first.rules, &PACKS);
        let second = import(&exported.text, &PACKS).unwrap();
        assert_eq!(first.rules, second.rules);
        // And once more: the file itself no longer changes.
        let again = export(&second.rules, &PACKS);
        assert_eq!(exported.text, again.text);
    }
}
