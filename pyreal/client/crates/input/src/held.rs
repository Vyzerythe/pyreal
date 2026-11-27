//! The keys a host has reported down, so none stays down once the window can no longer see it.
//!
//! A key let go of while another window has the keyboard sends this window no release. Windows'
//! `winit` makes one up as the focus goes; a Mac's does not, and says only that the modifiers
//! are now clear. Every copy of the keyboard's state (the input manager, the interface's Control
//! and Shift, the plugins' hotkey modifiers, explore mode's keys) follows the key events, so the
//! missing release is made here, once, as an ordinary key event.

use crate::host::HostEvent;
use crate::keys::Key;

/// One of the modifiers, as the window system counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modifier {
    Control,
    Shift,
    Alt,
}

impl Modifier {
    /// The modifier `key` is a key of, by its virtual key.
    #[must_use]
    pub const fn of(key: Key) -> Option<Self> {
        match key.virtual_key {
            0x10 | 0xA0 | 0xA1 => Some(Self::Shift),
            0x11 | 0xA2 | 0xA3 => Some(Self::Control),
            0x12 | 0xA4 | 0xA5 => Some(Self::Alt),
            _ => None,
        }
    }
}

/// Which modifiers the window system says are held.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Modifiers {
    /// Whether `m` is held.
    #[must_use]
    pub const fn holds(self, m: Modifier) -> bool {
        match m {
            Modifier::Control => self.control,
            Modifier::Shift => self.shift,
            Modifier::Alt => self.alt,
        }
    }
}

/// The keys pressed and not yet let go of, in the order they went down.
#[derive(Debug, Default)]
pub struct HeldKeys {
    keys: Vec<Key>,
}

impl HeldKeys {
    /// `event` onto `out`, noting a key going down or up; a focus loss lets every held key go
    /// first.
    pub fn pass(&mut self, event: HostEvent, out: &mut Vec<HostEvent>) {
        match &event {
            HostEvent::Focused(false) => out.extend(self.release_all()),
            HostEvent::KeyboardInput { key, pressed, .. } => self.note(*key, *pressed),
            _ => {}
        }
        out.push(event);
    }

    /// The release of each held key of a modifier `now` says is no longer held: one let go of
    /// out of the window's sight.
    pub fn release_lifted(&mut self, now: Modifiers) -> Vec<HostEvent> {
        let (lifted, kept) = std::mem::take(&mut self.keys)
            .into_iter()
            .partition(|k| Modifier::of(*k).is_some_and(|m| !now.holds(m)));
        self.keys = kept;
        lifted.into_iter().map(release).collect()
    }

    /// Whether a key of `m` is held.
    #[must_use]
    pub fn holds(&self, m: Modifier) -> bool {
        self.keys.iter().any(|k| Modifier::of(*k) == Some(m))
    }

    /// Whether any key is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    fn note(&mut self, key: Key, pressed: bool) {
        self.keys.retain(|k| *k != key);
        if pressed {
            self.keys.push(key);
        }
    }

    /// The release of every held key, last pressed first.
    fn release_all(&mut self) -> Vec<HostEvent> {
        std::mem::take(&mut self.keys)
            .into_iter()
            .rev()
            .map(release)
            .collect()
    }
}

fn release(key: Key) -> HostEvent {
    HostEvent::KeyboardInput {
        key,
        pressed: false,
        text: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT_LEFT: Key = Key::new(0xA0, 0x2A);
    const ALT_LEFT: Key = Key::new(0xA4, 0x38);

    fn key(key: Key, pressed: bool) -> HostEvent {
        HostEvent::KeyboardInput {
            key,
            pressed,
            text: None,
        }
    }

    fn pass_all(held: &mut HeldKeys, events: Vec<HostEvent>) -> Vec<HostEvent> {
        let mut out = Vec::new();
        for e in events {
            held.pass(e, &mut out);
        }
        out
    }

    #[test]
    fn a_focus_loss_lets_every_held_key_go_before_it() {
        let mut held = HeldKeys::default();
        let out = pass_all(
            &mut held,
            vec![
                key(Key::CONTROL_LEFT, true),
                key(Key::KEY_W, true),
                key(SHIFT_LEFT, true),
                key(SHIFT_LEFT, false),
                HostEvent::Focused(false),
            ],
        );
        assert_eq!(
            out[4..],
            [
                key(Key::KEY_W, false),
                key(Key::CONTROL_LEFT, false),
                HostEvent::Focused(false),
            ]
        );
        assert!(held.is_empty());
        // Back again with nothing held: the focus gain and the next release add nothing.
        let out = pass_all(
            &mut held,
            vec![HostEvent::Focused(true), key(Key::CONTROL_LEFT, false)],
        );
        assert_eq!(
            out,
            [HostEvent::Focused(true), key(Key::CONTROL_LEFT, false)]
        );
        assert!(held.is_empty());
    }

    #[test]
    fn a_focus_loss_with_nothing_held_adds_nothing() {
        let mut held = HeldKeys::default();
        let out = pass_all(
            &mut held,
            vec![
                key(Key::KEY_W, true),
                key(Key::KEY_W, false),
                HostEvent::Focused(false),
            ],
        );
        assert_eq!(out.len(), 3);
    }

    #[test]
    fn a_modifier_cleared_lets_its_keys_go_and_keeps_the_rest() {
        let mut held = HeldKeys::default();
        pass_all(
            &mut held,
            vec![
                key(Key::CONTROL_LEFT, true),
                key(ALT_LEFT, true),
                key(Key::KEY_W, true),
            ],
        );
        let alt_only = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        assert_eq!(
            held.release_lifted(alt_only),
            [key(Key::CONTROL_LEFT, false)]
        );
        assert!(!held.holds(Modifier::Control));
        assert!(held.holds(Modifier::Alt));
        assert_eq!(held.release_lifted(alt_only), []);
        assert_eq!(
            held.release_lifted(Modifiers::default()),
            [key(ALT_LEFT, false)]
        );
        // W is no modifier's: only the focus loss lets it go.
        assert!(!held.is_empty());
    }
}
