//! "Press the keys to bind" recording for the editor.

use crate::combo::{KeyCombo, MAX_CHORD_KEYS};
use crate::keys::{ESCAPE, KeyCode, keycode_is_valid};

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
    held: Vec<KeyCode>,
    peak: Vec<KeyCode>,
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
    pub fn on_key(&mut self, key: KeyCode, down: bool, taps: u8) -> RecordResult {
        if !keycode_is_valid(key) {
            return RecordResult::Pending;
        }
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
        if self.peak == [ESCAPE] {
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
        assert_eq!(r.on_key(42, true, 1), RecordResult::Pending);
        assert_eq!(r.on_key(2, true, 1), RecordResult::Pending);
        assert_eq!(r.on_key(2, false, 1), RecordResult::Pending);
        assert_eq!(r.on_key(42, false, 2), RecordResult::Done(KeyCombo::new(&[42, 2], 2)));
    }

    #[test]
    fn escape_cancels_and_stale_release_is_ignored() {
        let mut r = Recorder::new();
        assert_eq!(r.on_key(256, false, 1), RecordResult::Pending);
        r.on_key(ESCAPE, true, 1);
        assert_eq!(r.on_key(ESCAPE, false, 1), RecordResult::Cancelled);
    }
}
