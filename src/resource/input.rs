//! Keyboard input tracking.
//!
//! Provides [`Input`], a resource for tracking keyboard state across
//! application updates, including currently pressed keys, key transitions,
//! typed characters, and active modifiers.
//!
//! The application updates this resource automatically using keyboard
//! events received during each update. Systems can access it through
//! [`Res`](crate::system::param::res::Res) or [`ResMut`](crate::system::param::res::ResMut).
//!
//! The [`Key`], [`KeyEvent`], [`KeyEventKind`], and [`KeyModifiers`] types are
//! re-exported from `crossterm::event`. Their definitions and event semantics
//! are provided by `crossterm`.
//!
//! Character keys are normalized to lowercase when tracking their state.
//! Typed characters retain their original case and exclude characters
//! received with Control or Alt modifiers.
//!
//! # Key release events
//!
//! When the terminal supports key release events, the input resource uses
//! them to track when keys are released. Otherwise, key presses are treated
//! as taps and are released automatically during the next update.

pub use crossterm::event::{KeyCode as Key, KeyEvent, KeyEventKind, KeyModifiers};
use std::collections::HashSet;
use worldweft_macros::Resource;

/// Tracks keyboard input across application updates.
///
/// Stores the current state of pressed keys, key presses and releases
/// detected during the most recent update, typed characters, and active
/// modifier keys.
///
/// The application updates this resource automatically from keyboard events
/// received during each update. Systems can access it through
/// [`Res`](crate::system::param::res::Res) or [`ResMut`](crate::system::param::res::ResMut).
///
/// Character keys are normalized to lowercase when tracking their state.
/// The [`typed`](Self::typed) string preserves the original character case
/// and excludes characters received with Control or Alt modifiers.
///
/// When key release events are unavailable, pressed keys are treated as
/// taps and automatically released during the next update.
#[derive(Debug, Resource)]
pub struct Input {
    /// Keys currently held down.
    ///
    /// Character keys are normalized to lowercase.
    down: HashSet<Key>,

    /// Keys that transitioned from released to pressed during the latest update.
    just_pressed: HashSet<Key>,

    /// Keys that transitioned from pressed to released during the latest update.
    just_released: HashSet<Key>,

    /// Modifier keys reported by press and repeat events during the latest update.
    modifiers: KeyModifiers,

    /// Characters typed during the latest update, preserving their original case.
    ///
    /// Characters received with Control or Alt modifiers are excluded.
    typed: String,

    /// Whether the input source reports key release events.
    release_events: bool,

    /// Keys awaiting automatic release during the next update.
    tapped: Vec<Key>,
}

impl Input {
    // --- Construction ---

    /// Creates an input resource with no keys pressed and no typed characters.
    ///
    /// Key release events are initially assumed to be unavailable.
    pub fn new() -> Self {
        Self {
            down: HashSet::new(),
            just_pressed: HashSet::new(),
            just_released: HashSet::new(),
            modifiers: KeyModifiers::NONE,
            typed: String::new(),
            release_events: false,
            tapped: Vec::new(),
        }
    }

    // --- One specific key ---

    /// Returns whether the specified key is currently pressed.
    ///
    /// Character keys are compared case-insensitively because they are
    /// normalized to lowercase when tracked.
    pub fn pressed(&self, key: Key) -> bool {
        self.down.contains(&normalize(key))
    }

    /// Returns whether the specified key was pressed during the most recent
    /// update.
    ///
    /// A key is reported only when it transitions from released to pressed.
    /// Repeated press events do not produce additional press transitions.
    pub fn just_pressed(&self, key: Key) -> bool {
        self.just_pressed.contains(&normalize(key))
    }

    /// Returns whether the specified key was released during the most recent
    /// update.
    ///
    /// A key is reported only when it transitions from pressed to released.
    /// When key release events are unavailable, a key press is treated as a tap
    /// and its release is reported during the following update.
    pub fn just_released(&self, key: Key) -> bool {
        self.just_released.contains(&normalize(key))
    }

    // --- Any key ---

    /// Returns whether any key is currently pressed.
    pub fn any_pressed(&self) -> bool {
        !self.down.is_empty()
    }

    /// Returns whether any key was pressed during the most recent update.
    pub fn any_just_pressed(&self) -> bool {
        !self.just_pressed.is_empty()
    }

    /// Returns whether any key was released during the most recent update.
    pub fn any_just_released(&self) -> bool {
        !self.just_released.is_empty()
    }

    /// Returns an iterator over all currently pressed keys.
    ///
    /// Character keys yielded by the iterator are normalized to lowercase.
    /// The iteration order is unspecified.
    pub fn get_pressed(&self) -> impl Iterator<Item = Key> + '_ {
        self.down.iter().copied()
    }

    /// Returns an iterator over all keys pressed during the most recent update.
    ///
    /// Character keys yielded by the iterator are normalized to lowercase.
    /// The iteration order is unspecified.
    pub fn get_just_pressed(&self) -> impl Iterator<Item = Key> + '_ {
        self.just_pressed.iter().copied()
    }

    /// Returns an iterator over all keys released during the most recent update.
    ///
    /// Character keys yielded by the iterator are normalized to lowercase.
    /// The iteration order is unspecified.
    pub fn get_just_released(&self) -> impl Iterator<Item = Key> + '_ {
        self.just_released.iter().copied()
    }

    // --- Text and modifiers ---

    /// Returns the characters typed during the most recent update.
    ///
    /// Characters are appended in the order their press or repeat events are
    /// processed. Their original case is preserved. Characters received with
    /// Control or Alt modifiers are excluded.
    pub fn typed(&self) -> &str {
        &self.typed
    }

    /// Returns the modifier keys active during the most recent update.
    ///
    /// The returned value combines the modifiers reported by the press and
    /// repeat events processed during that update. It is reset at the beginning
    /// of each update.
    ///
    /// The modifier type is [`KeyModifiers`] from `crossterm::event`.
    pub fn modifiers(&self) -> KeyModifiers {
        self.modifiers
    }

    // --- Updating ---

    /// Sets whether the input source reports key release events.
    ///
    /// When disabled, key presses are treated as taps and automatically released
    /// during the next update. Receiving a release event enables release-event
    /// tracking.
    pub(crate) fn set_release_events(&mut self, reported: bool) {
        self.release_events = reported;
    }

    /// Updates the input state using the keyboard events received for this frame.
    ///
    /// Clears the previous frame's transitions, typed characters, and modifiers.
    /// Processes pending tap releases before the new events, then updates pressed
    /// keys, transitions, typed characters, and modifiers.
    pub(crate) fn update(&mut self, events: Vec<KeyEvent>) {
        self.just_pressed.clear();
        self.just_released.clear();
        self.typed.clear();
        self.modifiers = KeyModifiers::NONE;
        for key in self.tapped.clone() {
            self.release(key);
        }
        self.tapped.clear();
        for event in events {
            let key = normalize(event.code);
            match event.kind {
                KeyEventKind::Press | KeyEventKind::Repeat => {
                    self.modifiers |= event.modifiers;
                    if let Key::Char(c) = event.code {
                        let command = KeyModifiers::CONTROL | KeyModifiers::ALT;
                        if !event.modifiers.intersects(command) {
                            self.typed.push(c);
                        }
                    }
                    self.press(key);
                    if !self.release_events {
                        self.tapped.push(key);
                    }
                }
                KeyEventKind::Release => {
                    self.release_events = true;
                    if self.just_pressed.contains(&key) {
                        self.tapped.push(key);
                    } else {
                        self.release(key);
                    }
                }
            }
        }
    }

    /// Marks a key as pressed.
    ///
    /// Records a press transition only if the key was not already pressed.
    fn press(&mut self, key: Key) {
        if self.down.insert(key) {
            self.just_pressed.insert(key);
        }
    }

    /// Marks a key as released.
    ///
    /// Records a release transition only if the key was previously pressed.
    fn release(&mut self, key: Key) {
        if self.down.remove(&key) {
            self.just_released.insert(key);
        }
    }
}

impl Default for Input {
    fn default() -> Self {
        Self::new()
    }
}

/// Normalizes character keys to lowercase.
///
/// Other key codes are returned unchanged.
fn normalize(key: Key) -> Key {
    match key {
        Key::Char(c) => Key::Char(c.to_ascii_lowercase()),
        other => other,
    }
}
