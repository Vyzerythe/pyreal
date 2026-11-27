//! The channels a player joins and leaves with `/join`, `/leave` and `/allegiance chat on|off`.
//! The client stays subscribed to every one of them for the whole session, so the commands act
//! here instead: a channel left has its lines hidden in every tab and its talk refused, as the
//! original game refused talk on a channel not listened to, and joining shows them again. The
//! channels left are kept in this interface's settings.

use std::collections::BTreeSet;

use pyreal_client_contract::view::PlayerOption;

/// A channel the world sends only to characters listening to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Channel {
    Allegiance,
    General,
    Trade,
    Lfg,
    Roleplay,
    Society,
}

impl Channel {
    /// Every channel, in the order the game lists them.
    pub const ALL: [Self; 6] = [
        Self::Allegiance,
        Self::General,
        Self::Trade,
        Self::Lfg,
        Self::Roleplay,
        Self::Society,
    ];

    /// Its name, as the game writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Allegiance => "Allegiance",
            Self::General => "General",
            Self::Trade => "Trade",
            Self::Lfg => "LFG",
            Self::Roleplay => "Roleplay",
            Self::Society => "Society",
        }
    }

    /// The channel a word names, as `/join` and `/leave` take it.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        let w = word.trim();
        if w.eq_ignore_ascii_case("soc") {
            return Some(Self::Society);
        }
        Self::ALL
            .into_iter()
            .find(|c| c.name().eq_ignore_ascii_case(w))
    }

    /// The chat type its lines come as.
    #[must_use]
    pub const fn chat_type(self) -> u8 {
        match self {
            Self::Allegiance => 18,
            Self::General => 27,
            Self::Trade => 28,
            Self::Lfg => 29,
            Self::Roleplay => 30,
            Self::Society => 32,
        }
    }

    /// The talk focus that speaks on it.
    #[must_use]
    pub const fn focus(self) -> u32 {
        match self {
            Self::Allegiance => 7,
            Self::General => 8,
            Self::Trade => 9,
            Self::Lfg => 10,
            Self::Roleplay => 11,
            Self::Society => 12,
        }
    }

    /// The channel talk focus `focus` speaks on.
    #[must_use]
    pub fn of_focus(focus: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.focus() == focus)
    }

    /// The character's option that subscribes to it.
    #[must_use]
    pub const fn option(self) -> PlayerOption {
        match self {
            Self::Allegiance => PlayerOption::HearAllegianceChat,
            Self::General => PlayerOption::HearGeneralChat,
            Self::Trade => PlayerOption::HearTradeChat,
            Self::Lfg => PlayerOption::HearLFGChat,
            Self::Roleplay => PlayerOption::HearRoleplayChat,
            Self::Society => PlayerOption::HearSocietyChat,
        }
    }
}

/// What a typed listening command asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listen {
    Join(Channel),
    Leave(Channel),
}

/// The listening command `text` is: `/join general`, `@leave Trade`, `/allegiance chat off`.
/// Anything else, a channel the game has no such name for among it, is not one.
#[must_use]
pub fn command(text: &str) -> Option<Listen> {
    let rest = text.trim().strip_prefix(['/', '@'])?;
    let mut words = rest.split_whitespace();
    let verb = words.next()?.to_ascii_lowercase();
    let first = words.next();
    let second = words.next();
    let extra = words.next();
    match verb.as_str() {
        "join" | "leave" if second.is_none() => {
            let channel = Channel::from_word(first?)?;
            Some(if verb == "join" {
                Listen::Join(channel)
            } else {
                Listen::Leave(channel)
            })
        }
        "allegiance" if extra.is_none() => {
            let sub = first?.to_ascii_lowercase();
            if sub != "chat" && sub != "ch" {
                return None;
            }
            match second?.to_ascii_lowercase().as_str() {
                "on" => Some(Listen::Join(Channel::Allegiance)),
                "off" => Some(Listen::Leave(Channel::Allegiance)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// What the chat says when a listening command is done.
#[must_use]
pub fn said(listen: Listen) -> String {
    match listen {
        Listen::Join(c) => format!("You have entered the {} channel.", c.name()),
        Listen::Leave(c) => format!(
            "You have left the {0} channel. Its lines are hidden until you type /join {0}.",
            c.name()
        ),
    }
}

/// What the chat says to talk on channel `c` while it is left, the original game's words.
#[must_use]
pub fn not_listening(c: Channel) -> String {
    format!("You are not listening to the {} channel!", c.name())
}

/// The channels left, as the settings file writes them: their names, commas between.
#[must_use]
pub fn word(left: &BTreeSet<Channel>) -> String {
    left.iter().map(|c| c.name()).collect::<Vec<_>>().join(",")
}

/// The channels a settings file's word names.
#[must_use]
pub fn parse(word: &str) -> BTreeSet<Channel> {
    word.split(',').filter_map(Channel::from_word).collect()
}

/// Whether a line of chat type `ty` is from a channel in `left`.
#[must_use]
pub fn hidden(left: &BTreeSet<Channel>, ty: u8) -> bool {
    left.iter().any(|c| c.chat_type() == ty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_leave_and_allegiance_chat_name_their_channels() {
        assert_eq!(
            command("/join general"),
            Some(Listen::Join(Channel::General))
        );
        assert_eq!(command("@leave LFG"), Some(Listen::Leave(Channel::Lfg)));
        assert_eq!(command("/leave soc"), Some(Listen::Leave(Channel::Society)));
        assert_eq!(
            command("/allegiance chat off"),
            Some(Listen::Leave(Channel::Allegiance))
        );
        assert_eq!(
            command("@allegiance ch on"),
            Some(Listen::Join(Channel::Allegiance))
        );
        for not in [
            "/join",
            "/join olthoi",
            "/leave general now",
            "/allegiance chat gag Bob",
            "/allegiance info",
            "join general",
            "/joined general",
        ] {
            assert_eq!(command(not), None, "{not}");
        }
    }

    #[test]
    fn the_channels_left_read_back_and_hide_their_lines_only() {
        let left: BTreeSet<Channel> = [Channel::Trade, Channel::Allegiance].into();
        assert_eq!(word(&left), "Allegiance,Trade");
        assert_eq!(parse(&word(&left)), left);
        assert_eq!(parse(" trade, nonsense ,"), [Channel::Trade].into());
        assert!(hidden(&left, 28) && hidden(&left, 18));
        assert!(
            !hidden(&left, 27) && !hidden(&left, 10),
            "patron lines stay"
        );
        assert_eq!(Channel::of_focus(9), Some(Channel::Trade));
        assert_eq!(
            said(Listen::Join(Channel::General)),
            "You have entered the General channel."
        );
        assert_eq!(
            not_listening(Channel::Trade),
            "You are not listening to the Trade channel!"
        );
    }
}
