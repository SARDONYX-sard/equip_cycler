//! Turns key edges into gestures on bound [`KeyCombo`]s.
//!
//! - **Chords**: a chord completes when its last key goes down while the
//!   others are held, in any order. When several bound chords complete at
//!   once only the largest count (`LShift + 1` wins over `1`).
//! - **Multi-taps**: completing the same chord again within the tap window
//!   counts as another tap. A press fires right away when no binding of the
//!   chord needs more taps; otherwise it waits until the window passes
//!   ([`ComboDetector::tick`]).
//! - **Hold**: keeping the chord held for the hold threshold after its last
//!   tap fires [`Gesture::Hold`] for that tap count.

use crate::{combo::KeyCombo, keys::Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    /// The combo was pressed (after its last tap).
    Press,
    /// The combo was held for the hold threshold.
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fired<A> {
    pub action: A,
    pub gesture: Gesture,
}

#[derive(Debug, Clone, Copy)]
struct Binding<A> {
    combo: KeyCombo,
    action: A,
}

#[derive(Debug, Clone, Copy)]
struct TapState {
    /// Single-tap form of the chord.
    chord: KeyCombo,
    /// Taps in the running sequence (0: no sequence).
    count: u8,
    /// Time of the last completion.
    last: f64,
    /// A press waiting for more taps fires at this time.
    deadline: Option<f64>,
    /// The chord is held right now.
    held: bool,
    held_since: f64,
    /// Tap count of the press being held.
    held_taps: u8,
    hold_fired: bool,
}

#[derive(Debug, Clone)]
pub struct ComboDetector<A> {
    bindings: Vec<Binding<A>>,
    held: Vec<Key>,
    states: Vec<TapState>,
    /// Seconds allowed between taps.
    pub tap_window: f64,
    /// Seconds a chord must be held to fire [`Gesture::Hold`].
    pub hold_threshold: f64,
}

impl<A: Copy> Default for ComboDetector<A> {
    fn default() -> Self {
        Self::new(0.25, 0.5)
    }
}

impl<A: Copy> ComboDetector<A> {
    pub fn new(tap_window: f64, hold_threshold: f64) -> Self {
        Self {
            bindings: Vec::new(),
            held: Vec::new(),
            states: Vec::new(),
            tap_window,
            hold_threshold,
        }
    }

    /// Adds a binding. Empty combos are ignored.
    pub fn bind(&mut self, combo: KeyCombo, action: A) {
        if !combo.is_empty() {
            self.bindings.push(Binding { combo, action });
        }
    }

    /// Removes all bindings, keeping key state.
    pub fn clear_bindings(&mut self) {
        self.bindings.clear();
        self.states.clear();
    }

    /// Forgets held keys and tap sequences (keys released while input went
    /// elsewhere would otherwise stay "held").
    pub fn reset_keys(&mut self) {
        self.held.clear();
        self.states.clear();
    }

    pub fn is_key_bound(&self, key: Key) -> bool {
        self.bindings.iter().any(|b| b.combo.contains(key))
    }

    /// Keys currently held, in press order.
    pub fn held_keys(&self) -> &[Key] {
        &self.held
    }

    fn max_taps(&self, chord: &KeyCombo) -> u8 {
        self.bindings
            .iter()
            .filter(|b| b.combo.chord() == *chord)
            .map(|b| b.combo.taps())
            .max()
            .unwrap_or(0)
    }

    fn fire(&self, chord: KeyCombo, taps: u8, gesture: Gesture, out: &mut Vec<Fired<A>>) {
        let combo = chord.with_taps(taps);
        out.extend(
            self.bindings
                .iter()
                .filter(|b| b.combo == combo)
                .map(|b| Fired { action: b.action, gesture }),
        );
    }

    fn fire_deferred(&mut self, i: usize, out: &mut Vec<Fired<A>>) {
        let state = self.states[i];
        self.fire(state.chord, state.count, Gesture::Press, out);
        self.states[i].deadline = None;
        self.states[i].count = 0;
    }

    /// Feeds one key edge at `now` (seconds); returns what fired.
    pub fn on_key(&mut self, key: Key, down: bool, now: f64) -> Vec<Fired<A>> {
        let mut out = self.tick(now);
        if down {
            // Callers pass edges only, so a press of a key we think is held
            // means its release was missed (e.g. during a loading screen).
            if self.held.contains(&key) {
                self.on_release(key);
            }
            self.held.push(key);
            self.on_press(key, now, &mut out);
        } else {
            self.on_release(key);
        }
        out
    }

    fn on_press(&mut self, key: Key, now: f64, out: &mut Vec<Fired<A>>) {
        let mut completed: Vec<KeyCombo> = Vec::new();
        for b in &self.bindings {
            let chord = b.combo.chord();
            if chord.contains(key)
                && chord.keys().iter().all(|k| self.held.contains(k))
                && !completed.contains(&chord)
            {
                completed.push(chord);
            }
        }
        let largest: Vec<KeyCombo> = completed
            .iter()
            .filter(|c| !completed.iter().any(|o| o.len() > c.len() && c.is_subset_of(o)))
            .copied()
            .collect();

        for chord in largest {
            let i = match self.states.iter().position(|s| s.chord == chord) {
                Some(i) => i,
                None => {
                    self.states.push(TapState {
                        chord,
                        count: 0,
                        last: f64::NEG_INFINITY,
                        deadline: None,
                        held: false,
                        held_since: 0.0,
                        held_taps: 0,
                        hold_fired: false,
                    });
                    self.states.len() - 1
                }
            };
            let window = self.tap_window;
            let state = &mut self.states[i];
            if now - state.last > window {
                state.count = 0;
            }
            state.count += 1;
            state.last = now;
            state.held = true;
            state.held_since = now;
            state.held_taps = state.count;
            state.hold_fired = false;

            if state.count >= self.max_taps(&chord) {
                self.fire_deferred(i, out);
            } else {
                self.states[i].deadline = Some(now + window);
            }
        }
    }

    fn on_release(&mut self, key: Key) {
        self.held.retain(|&k| k != key);
        for state in &mut self.states {
            if state.held && state.chord.contains(key) {
                state.held = false;
            }
        }
    }

    /// Fires deferred presses whose tap window passed and holds that reached
    /// the threshold. Call regularly (every input batch or frame).
    pub fn tick(&mut self, now: f64) -> Vec<Fired<A>> {
        let mut out = Vec::new();
        for i in 0..self.states.len() {
            if self.states[i].deadline.is_some_and(|d| now >= d) {
                self.fire_deferred(i, &mut out);
            }
            let state = self.states[i];
            if state.held && !state.hold_fired && now - state.held_since >= self.hold_threshold {
                if state.deadline.is_some() {
                    // Holding ends the tap sequence.
                    self.fire_deferred(i, &mut out);
                }
                self.states[i].hold_fired = true;
                self.fire(state.chord, state.held_taps, Gesture::Hold, &mut out);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    const SHIFT: Key = Key::LShift;
    const ONE: Key = Key::Digit1;
    const UP: Key = Key::DpadUp;

    fn press(a: &'static str) -> Fired<&'static str> {
        Fired { action: a, gesture: Gesture::Press }
    }
    fn hold(a: &'static str) -> Fired<&'static str> {
        Fired { action: a, gesture: Gesture::Hold }
    }

    #[test]
    fn single_key_press_and_hold() {
        let mut d = ComboDetector::new(0.25, 0.5);
        d.bind(KeyCombo::new(&[ONE], 1), "one");
        assert_eq!(d.on_key(ONE, true, 0.0), vec![press("one")]);
        assert!(d.tick(0.4).is_empty());
        assert_eq!(d.tick(0.5), vec![hold("one")]);
        assert!(d.tick(1.0).is_empty()); // hold fires once
        d.on_key(ONE, false, 1.1);
        assert_eq!(d.on_key(ONE, true, 2.0), vec![press("one")]);
        d.on_key(ONE, false, 2.1);
        assert!(d.tick(3.0).is_empty()); // released before the threshold
    }

    #[test]
    fn largest_chord_wins() {
        let mut d = ComboDetector::new(0.25, 0.5);
        d.bind(KeyCombo::new(&[ONE], 1), "one");
        d.bind(KeyCombo::new(&[SHIFT, ONE], 1), "shift+one");
        assert!(d.on_key(SHIFT, true, 0.0).is_empty());
        assert_eq!(d.on_key(ONE, true, 0.1), vec![press("shift+one")]);
        d.on_key(ONE, false, 0.2);
        d.on_key(SHIFT, false, 0.2);
        assert_eq!(d.on_key(ONE, true, 1.0), vec![press("one")]);
    }

    #[test]
    fn double_tap_defers_single() {
        let mut d = ComboDetector::new(0.25, 0.5);
        d.bind(KeyCombo::new(&[UP], 1), "single");
        d.bind(KeyCombo::new(&[UP], 2), "double");

        assert!(d.on_key(UP, true, 0.0).is_empty());
        d.on_key(UP, false, 0.05);
        assert_eq!(d.on_key(UP, true, 0.15), vec![press("double")]);
        d.on_key(UP, false, 0.2);

        assert!(d.on_key(UP, true, 1.0).is_empty());
        d.on_key(UP, false, 1.05);
        assert!(d.tick(1.2).is_empty());
        assert_eq!(d.tick(1.26), vec![press("single")]);
    }

    #[test]
    fn triple_tap_and_hold_after_taps() {
        let mut d = ComboDetector::new(0.3, 0.5);
        d.bind(KeyCombo::new(&[SHIFT, ONE], 3), "triple");
        d.on_key(SHIFT, true, 0.0);
        assert!(d.on_key(ONE, true, 0.1).is_empty());
        d.on_key(ONE, false, 0.15);
        assert!(d.on_key(ONE, true, 0.3).is_empty());
        d.on_key(ONE, false, 0.35);
        assert_eq!(d.on_key(ONE, true, 0.5), vec![press("triple")]);
        assert_eq!(d.tick(1.0), vec![hold("triple")]);
    }

    #[test]
    fn hold_flushes_pending_press() {
        let mut d = ComboDetector::new(1.0, 0.5);
        d.bind(KeyCombo::new(&[UP], 1), "single");
        d.bind(KeyCombo::new(&[UP], 2), "double");
        assert!(d.on_key(UP, true, 0.0).is_empty());
        assert_eq!(d.tick(0.5), vec![press("single"), hold("single")]);
    }

    #[test]
    fn missed_release_does_not_swallow_press() {
        let mut d = ComboDetector::new(0.25, 0.5);
        d.bind(KeyCombo::new(&[ONE], 1), "one");
        assert_eq!(d.on_key(ONE, true, 0.0), vec![press("one")]);
        assert_eq!(d.on_key(ONE, true, 0.1), vec![press("one")]);
    }
}
