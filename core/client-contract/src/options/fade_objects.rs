//! Fade Objects In and Out: things coming into view ease in, portals open, spell bolts and
//! arrows that miss fade as they are taken away, and spell pieces that end with no impact of
//! their own (a ring's waves) fade out. This client's own check box, a boolean in the option value store, on at every preset.

use crate::view::PrefValue;

/// `[Display] FadeObjects`: whether objects ease in and out of view.
pub const FADE_OBJECTS: &str = crate::options::names::FADE_OBJECTS;

/// The check box's caption.
pub const CAPTION: &str = "Fade Objects In and Out";

/// What the check box does, for the row's tooltip.
pub const NOTE: &str =
    "Eases things into view as they come near, opens portals as they appear and \
     fades spell bolts and arrows that miss as they are taken away. The waves of ring spells \
     and the pieces of wall spells fade out as they end. The original game showed and removed \
     them at once and had no such setting.";

/// Register the check box in the option value store, on.
pub fn register() -> usize {
    usize::from(super::store::register_preference(
        FADE_OBJECTS,
        PrefValue::Bool(true),
        super::store::DataType::Bool,
    ))
}

/// Whether the store says objects fade in and out. On until it says otherwise.
#[must_use]
pub fn on() -> bool {
    !matches!(
        super::store::inq_value(FADE_OBJECTS),
        Some(PrefValue::Bool(false))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_fade_until_turned_off() {
        super::super::store::init();
        assert!(on());
        let _ = super::super::store::set_value(FADE_OBJECTS, PrefValue::Bool(false));
        assert!(!on());
        let _ = super::super::store::set_value(FADE_OBJECTS, PrefValue::Bool(true));
        assert!(on());
    }
}
