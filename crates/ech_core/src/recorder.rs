//! "Press the keys to bind" recording for the editor.

use crate::{
    combo::{KeyCombo, MAX_CHORD_KEYS},
    keys::Key,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordResult {
    Pending,
    Done(KeyCombo),
    Cancelled,
}

/// Records the largest chord held while keys are pressed; finishes when every
/// key is released. Escape alone cancels.
#[derive(Debug, Clone, Default)]
pub struct Recorder {
    held: Vec<Key>,
    peak: Vec<Key>,
}

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// The chord recorded so far, for live display.
    pub fn peak(&self) -> KeyCombo {
        KeyCombo::new(&self.peak, 1)
    }

    /// Feeds one key edge; `taps` is applied to the result.
    pub fn on_key(&mut self, key: Key, down: bool, taps: u8) -> RecordResult {
        if down {
            if !self.held.contains(&key) {
                self.held.push(key);
            }
            if self.held.len() > self.peak.len() && self.held.len() <= MAX_CHORD_KEYS {
                self.peak = self.held.clone();
            }
            return RecordResult::Pending;
        }
        if !self.held.contains(&key) {
            return RecordResult::Pending; // pressed before recording started
        }
        self.held.retain(|&k| k != key);
        if !self.held.is_empty() {
            return RecordResult::Pending;
        }
        if self.peak == [Key::Esc] {
            return RecordResult::Cancelled;
        }
        RecordResult::Done(KeyCombo::new(&self.peak, taps))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_largest_chord() {
        let mut r = Recorder::new();
        assert_eq!(r.on_key(Key::LShift, true, 1), RecordResult::Pending);
        assert_eq!(r.on_key(Key::Digit1, true, 1), RecordResult::Pending);
        assert_eq!(r.on_key(Key::Digit1, false, 1), RecordResult::Pending);
        assert_eq!(
            r.on_key(Key::LShift, false, 2),
            RecordResult::Done(KeyCombo::new(&[Key::LShift, Key::Digit1], 2))
        );
    }

    #[test]
    fn escape_cancels_and_stale_release_is_ignored() {
        let mut r = Recorder::new();
        assert_eq!(r.on_key(Key::LMouse, false, 1), RecordResult::Pending);
        r.on_key(Key::Esc, true, 1);
        assert_eq!(r.on_key(Key::Esc, false, 1), RecordResult::Cancelled);
    }
}
