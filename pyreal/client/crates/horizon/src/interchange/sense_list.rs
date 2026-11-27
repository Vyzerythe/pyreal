//! Sense's watch list to and from a keyed `sense.txt` Sense list (`alertChat`, `alertBeep`, `view`,
//! `term=1|name`) and Virindi Sense's `patterns.txt` (a count line, then one name a line).
//!
//! Both programs read a name with `*` or `?` as a whole-name match and any other name as a part of
//! a name, in any case, so names keep their meaning in both directions. Virindi Sense's names
//! have no wildcards, so one that has them is reported.

use super::{cut, Report, MAX_TEXT};
use crate::ui::sense::{LONGEST_NAME, MOST_NAMES};

/// What a file was read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    SenseTxt,
    Virindi,
}

/// What an import made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub source: Source,
    /// The names, each on or off.
    pub names: Vec<(String, bool)>,
    /// `alertChat`, when the file says.
    pub chat: Option<bool>,
    pub report: Report,
}

/// What an export made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Export {
    pub text: String,
    pub report: Report,
}

/// One line, trimmed, at most [`LONGEST_NAME`] characters, as both programs clean a name.
fn clean(text: &str) -> String {
    let one: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    cut(one.trim(), LONGEST_NAME)
}

fn has_key(text: &str) -> bool {
    text.lines().any(|l| {
        let l = l.trim_start_matches('\u{feff}').trim();
        ["term=", "alertChat=", "alertBeep=", "view="]
            .iter()
            .any(|k| l.starts_with(k))
    })
}

/// The names in `text`: a keyed `sense.txt` when it has its keys, else a Virindi Sense list.
///
/// # Errors
/// Text over the limit, or with no names in it.
pub fn import(text: &str) -> Result<Import, String> {
    if text.len() > MAX_TEXT {
        return Err("That text is too long to be a Sense list.".to_owned());
    }
    let mut out = if has_key(text) {
        read_sense_txt(text)
    } else {
        read_virindi(text)
    };
    if out.names.is_empty() {
        return Err("That text has no names to look for in it.".to_owned());
    }
    if out.names.len() > MOST_NAMES {
        let over = out.names.len() - MOST_NAMES;
        out.names.truncate(MOST_NAMES);
        out.report
            .skipped
            .push(format!("{over} names past the {MOST_NAMES} Sense holds."));
        out.report.kept = out.report.kept.saturating_sub(over);
    }
    Ok(out)
}

fn push(out: &mut Import, name: String, on: bool) {
    if name.is_empty() {
        return;
    }
    if out
        .names
        .iter()
        .any(|(n, _)| n.to_lowercase() == name.to_lowercase())
    {
        out.report
            .skipped
            .push(format!("\"{name}\" is on the list twice."));
        return;
    }
    out.names.push((name, on));
    out.report.kept += 1;
}

fn read_sense_txt(text: &str) -> Import {
    let mut out = Import {
        source: Source::SenseTxt,
        names: Vec::new(),
        chat: None,
        report: Report::default(),
    };
    let (mut beep, mut look) = (false, false);
    for raw in text.lines().take(100_000) {
        let line = raw.trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "alertChat" => out.chat = Some(val.trim() == "1"),
            "alertBeep" => beep |= val.trim() == "1",
            "view" => look |= !val.trim().eq_ignore_ascii_case("full"),
            "term" => {
                let (on, name) = match val.as_bytes() {
                    [b'0' | b'1', b'|', ..] => (val.starts_with('1'), &val[2..]),
                    _ => (true, val),
                };
                push(&mut out, clean(name), on);
            }
            _ => {}
        }
    }
    if beep {
        out.report
            .skipped
            .push("The beep on a find: Sense tells you in chat or over the world only.".to_owned());
    }
    if look {
        out.report
            .skipped
            .push("The compact or collapsed look of the panel.".to_owned());
    }
    out
}

fn read_virindi(text: &str) -> Import {
    let mut out = Import {
        source: Source::Virindi,
        names: Vec::new(),
        chat: None,
        report: Report::default(),
    };
    let mut left = usize::MAX;
    let mut wild = 0;
    for (i, raw) in text.lines().take(100_000).enumerate() {
        let line = raw.trim_start_matches('\u{feff}').trim();
        if i == 0 {
            if let Ok(n) = line.parse::<usize>() {
                left = n;
                continue;
            }
        }
        if left == 0 {
            break;
        }
        left = left.saturating_sub(1);
        let name = clean(line);
        if name.contains(['*', '?']) {
            wild += 1;
        }
        push(&mut out, name, true);
    }
    if wild > 0 {
        out.report.changed.push(format!(
            "{wild} names have * or ?, which Sense reads as a match of the whole name."
        ));
    }
    out
}

/// What the player's list does with an import added to it: the new list and what came of it.
#[must_use]
pub fn merged(
    current: &[(String, bool)],
    names: &[(String, bool)],
) -> (Vec<(String, bool)>, usize) {
    let mut list = current.to_vec();
    let mut added = 0;
    for (n, on) in names {
        if list.len() >= MOST_NAMES {
            break;
        }
        if !list
            .iter()
            .any(|(x, _)| x.to_lowercase() == n.to_lowercase())
        {
            list.push((n.clone(), *on));
            added += 1;
        }
    }
    (list, added)
}

/// A keyed `sense.txt` for Sense's names and the Tell Me in Chat switch.
#[must_use]
pub fn export(names: &[(String, bool)], chat: bool, in_world: bool) -> Export {
    let mut report = Report::default();
    let mut text = String::from("# Sense watch list from Pyreal.\nalertChat=");
    text.push_str(if chat { "1\n" } else { "0\n" });
    text.push_str("alertBeep=0\nview=full\n");
    for (name, on) in names.iter().take(MOST_NAMES) {
        let n = clean(name);
        if n.is_empty() {
            continue;
        }
        text.push_str(if *on { "term=1|" } else { "term=0|" });
        text.push_str(&n);
        text.push('\n');
        report.kept += 1;
    }
    if in_world {
        report
            .skipped
            .push("Show in the World has no place in that file.".to_owned());
    }
    Export { text, report }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sense_txt_file_gives_its_names_switches_and_what_is_left_out() {
        let text = "# list\r\nalertChat=1\r\nalertBeep=1\r\nview=compact\r\nterm=1|Olthoi\r\nterm=0|Drake*\r\nterm=Banderling\r\nterm=1|olthoi\r\nterm=\r\nterm=1|a|b\r\n";
        let got = import(text).unwrap();
        assert_eq!(got.source, Source::SenseTxt);
        assert_eq!(
            got.names,
            [
                ("Olthoi".to_owned(), true),
                ("Drake*".to_owned(), false),
                ("Banderling".to_owned(), true),
                ("a|b".to_owned(), true),
            ]
        );
        assert_eq!(got.chat, Some(true));
        assert_eq!(got.report.kept, 4);
        assert_eq!(got.report.skipped.len(), 3, "{:?}", got.report.skipped);
    }

    #[test]
    fn a_virindi_list_has_a_count_line_then_a_name_a_line() {
        let got = import("3\r\nOlthoi\r\nDrudge Skulker\r\nolthoi\r\nExtra beyond the count\r\n")
            .unwrap();
        assert_eq!(got.source, Source::Virindi);
        assert_eq!(
            got.names,
            [
                ("Olthoi".to_owned(), true),
                ("Drudge Skulker".to_owned(), true)
            ]
        );
        assert_eq!(got.report.skipped.len(), 1);
        // Without a count line every line is a name, and a wildcard changes meaning.
        let got = import("Olthoi*\nBanderling\n").unwrap();
        assert_eq!(got.names.len(), 2);
        assert_eq!(got.report.changed.len(), 1);
    }

    #[test]
    fn export_then_import_is_stable_and_keeps_the_switches() {
        let names = vec![
            ("Olthoi".to_owned(), true),
            ("Drake*".to_owned(), false),
            ("Mana\tStone".to_owned(), true),
        ];
        let out = export(&names, false, true);
        assert!(out.text.contains("alertChat=0\n"));
        assert!(out.text.contains("term=0|Drake*\n"));
        assert_eq!(out.report.skipped.len(), 1);
        let back = import(&out.text).unwrap();
        assert_eq!(back.chat, Some(false));
        assert_eq!(back.names[2].0, "Mana Stone");
        let again = export(&back.names, false, true);
        assert_eq!(out.text.replace("Mana\tStone", "Mana Stone"), again.text);
    }

    #[test]
    fn limits_and_odd_text_are_handled() {
        assert!(import("").is_err());
        assert!(import("# nothing\nalertChat=1\n").is_err());
        assert!(import(&"x".repeat(MAX_TEXT + 1)).is_err());
        let many: String = (0..300).map(|i| format!("term=1|name{i}\n")).collect();
        let got = import(&many).unwrap();
        assert_eq!(got.names.len(), MOST_NAMES);
        assert!(got
            .report
            .skipped
            .iter()
            .any(|s| s.contains("50 names past")));
        let long = format!("term=1|{}\n", "n".repeat(100));
        assert_eq!(
            import(&long).unwrap().names[0].0.chars().count(),
            LONGEST_NAME
        );
        assert!(import("\u{feff}1\n\0\u{7}weird\n").is_ok());
    }

    #[test]
    fn adding_keeps_the_list_and_skips_what_it_has() {
        let have = vec![("Olthoi".to_owned(), false)];
        let (list, added) = merged(
            &have,
            &[("olthoi".to_owned(), true), ("Drake".to_owned(), true)],
        );
        assert_eq!(added, 1);
        assert_eq!(
            list,
            [("Olthoi".to_owned(), false), ("Drake".to_owned(), true)]
        );
    }

    #[test]
    fn a_name_with_wildcards_means_the_same_in_both() {
        use crate::ui::sense::matches;
        assert!(matches("Drake*", "Drake Hatchling"));
        assert!(!matches("Drake*", "Great Drake"));
        assert!(matches("*olt*i", "Olthoi"));
        assert!(matches("Olt", "Great Olthoi"));
        // A term of many stars and a near miss comes back at once.
        let t = "*a".repeat(30) + "b";
        assert!(!matches(&t, &"a".repeat(60)));
    }
}
