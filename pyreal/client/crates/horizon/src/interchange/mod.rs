//! Moving settings between Pyreal and other tools' files as text. Those files are read as data
//! and never written: an import takes pasted text, an export makes text to copy. Each converter
//! is pure, returns what it kept, changed and skipped, and takes no more than
//! [`MAX_TEXT`] bytes of input.

pub mod chat_rules;
pub mod sense_list;
pub mod sort_rules;

/// The most text an import reads, in bytes.
pub const MAX_TEXT: usize = 4_000_000;

/// What an import or export did: how many things came across as they were, and a short line
/// for each that changed or was left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub kept: usize,
    pub changed: Vec<String>,
    pub skipped: Vec<String>,
}

/// `text` cut to `max` characters, each line break or other control character a space, so it
/// stays on its line of the file it is kept in.
pub(crate) fn cut(text: &str, max: usize) -> String {
    text.chars()
        .take(max)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// A JSON number as a whole number, rounded; `None` for anything else.
pub(crate) fn whole(v: &serde_json::Value) -> Option<i64> {
    let f = v.as_f64()?;
    (f.is_finite() && f.abs() < 1e15).then(|| {
        #[allow(clippy::cast_possible_truncation)]
        let n = f.round() as i64;
        n
    })
}
