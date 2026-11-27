//! The interface's colour schemes: its own colours, and the original game's interfaces' colours
//! ([`pyreal_ui_kit::scheme`]), each from the game's own panels of its time.

use pyreal_ui_kit::scheme::Scheme;

/// A colour scheme the player can choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColourScheme {
    /// The interface's own teal stone and bronze.
    #[default]
    Horizon,
    /// End of Retail's panels: dark earth and gold (the panel grounds `0x06001421`, `0x0600128A`,
    /// `0x060022BA` and their gilt rules).
    ThroneOfDestiny,
    /// End of Retail's log-in and character list: night blue and gold (`0x0600195C` to
    /// `0x06001965`, `0x06004D26`).
    Midnight,
    /// The 1999 to 2005 panels: gunmetal and blue steel with copper (`0x060019E5`, `0x06000FA8`,
    /// the spellbook's rows and its rust scroll bar).
    ClassicSteel,
    /// The 1999 to 2005 log and log-in news: rust leather and gold (`0x06001115`, `0x060004BD`,
    /// `0x0600123A`).
    ClassicLeather,
}

impl ColourScheme {
    pub const ALL: [Self; 5] = [
        Self::Horizon,
        Self::ThroneOfDestiny,
        Self::Midnight,
        Self::ClassicSteel,
        Self::ClassicLeather,
    ];

    /// Its name in the settings.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Horizon => "Horizon",
            Self::ThroneOfDestiny => "Throne of Destiny",
            Self::Midnight => "Midnight",
            Self::ClassicSteel => "Classic Steel",
            Self::ClassicLeather => "Classic Leather",
        }
    }

    /// Its word in the settings file.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Horizon => "horizon",
            Self::ThroneOfDestiny => "throne-of-destiny",
            Self::Midnight => "midnight",
            Self::ClassicSteel => "classic-steel",
            Self::ClassicLeather => "classic-leather",
        }
    }

    /// The scheme a settings file's word names.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.word() == word.trim())
    }

    /// Its colours; none for the interface's own.
    #[must_use]
    pub fn scheme(self) -> Option<Scheme> {
        Some(match self {
            Self::Horizon => return None,
            Self::ThroneOfDestiny => Scheme {
                ground: 0xFF30_2619,
                ground_light: 0xFF64_5038,
                trim: 0xFFB0_8D4E,
                trim_light: 0xFFF2_D58C,
                text: 0xFFF3_EBD8,
                dim: 0xFFA9_9A80,
                heading: 0xFFF0_DCA4,
                heading_edge: 0xFF1C_1208,
                log: 0xFF2E_2614,
            },
            Self::Midnight => Scheme {
                ground: 0xFF18_2C4A,
                ground_light: 0xFF3E_5A82,
                trim: 0xFFB8_964E,
                trim_light: 0xFFF4_DC94,
                text: 0xFFE6_ECF5,
                dim: 0xFF8D_9AB0,
                heading: 0xFFF2_DDA2,
                heading_edge: 0xFF0A_1220,
                log: 0xFF13_223A,
            },
            Self::ClassicSteel => Scheme {
                ground: 0xFF35_3340,
                ground_light: 0xFF74_7888,
                trim: 0xFFA0_603C,
                trim_light: 0xFFE8_A878,
                text: 0xFFFF_FFFF,
                dim: 0xFFB4_B0BC,
                heading: 0xFFF4_ECE4,
                heading_edge: 0xFF00_0000,
                log: 0xFF2C_2A33,
            },
            Self::ClassicLeather => Scheme {
                ground: 0xFF52_2410,
                ground_light: 0xFF92_5430,
                trim: 0xFFC4_9A48,
                trim_light: 0xFFFC_E49A,
                text: 0xFFF6_EAD2,
                dim: 0xFFC4_A88C,
                heading: 0xFFFF_E6A0,
                heading_edge: 0xFF2A_0E04,
                log: 0xFF53_1E08,
            },
        })
    }

    /// The log window's ground at `opacity`.
    #[must_use]
    pub fn log_ground(scheme: Option<&Scheme>, opacity: f32) -> crate::draw::Argb {
        crate::draw::with_alpha(scheme.map_or(0xFF10_1010, |s| s.log), opacity)
    }

    /// The text colours it draws with.
    #[must_use]
    pub fn colours(self) -> pyreal_ui_kit::colours::Colours {
        self.scheme().map_or_else(Default::default, |s| {
            pyreal_ui_kit::colours::Colours::for_scheme(&s)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scheme_after_the_game_fills_every_colour_and_horizon_keeps_its_own() {
        assert!(ColourScheme::Horizon.scheme().is_none());
        assert_eq!(ColourScheme::default(), ColourScheme::Horizon);
        let mut grounds = Vec::new();
        for c in ColourScheme::ALL.into_iter().skip(1) {
            let s = c.scheme().expect("a scheme after the game has colours");
            for (slot, colour) in s.slots() {
                assert_eq!(colour >> 24, 0xFF, "{} {slot} is opaque", c.name());
            }
            for (slot, colour) in s.slots().into_iter().filter(|(n, _)| *n != "heading edge") {
                assert_ne!(colour & 0x00FF_FFFF, 0, "{} {slot} is set", c.name());
            }
            assert_ne!(s.ground, s.trim, "{}", c.name());
            grounds.push(s.ground);
        }
        grounds.dedup();
        assert_eq!(grounds.len(), 4, "each scheme has its own ground");
    }

    #[test]
    fn each_scheme_is_named_and_read_back_by_its_word() {
        for c in ColourScheme::ALL {
            assert_eq!(ColourScheme::from_word(c.word()), Some(c));
            assert!(!c.name().is_empty());
        }
        assert_eq!(ColourScheme::from_word("plaid"), None);
        assert_eq!(
            ColourScheme::log_ground(None, 1.0),
            0xFF10_1010,
            "Horizon's log keeps its ground"
        );
        let leather = ColourScheme::ClassicLeather.scheme();
        assert_eq!(
            ColourScheme::log_ground(leather.as_ref(), 1.0),
            leather.map(|s| s.log).unwrap()
        );
    }

    #[test]
    fn a_scheme_recolours_the_windows_pieces_and_leaves_the_tinted_and_lit_ones() {
        use std::sync::Arc;
        let own = crate::art::Art::new(Arc::new(crate::pieces::Pieces::built_in()));
        let steel = own.with_scheme(ColourScheme::ClassicSteel.scheme());
        let picture = |art: &crate::art::Art, name: &str| {
            art.piece_picture(name).expect(name).levels.remove(0)
        };
        for name in [
            "window.fill",
            "window.top",
            "button.normal.mid",
            "tab.selected.mid",
        ] {
            assert_ne!(
                picture(&own, name),
                picture(&steel, name),
                "{name} recoloured"
            );
        }
        for name in ["gauge.fill", "ring.outer", "cross.glow"] {
            assert_eq!(picture(&own, name), picture(&steel, name), "{name} kept");
        }
    }
}
