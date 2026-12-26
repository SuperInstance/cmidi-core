//! CMIDI events: atomic conversational units encoded as MIDI notes.
//!
//! A [`CMidiEvent`] represents a single speech act by an agent at a
//! specific time. It carries velocity (confidence/emphasis), duration
//! (persistence of the idea), and optional CC values for paralinguistic
//! features.
//!
//! Event → MIDI byte encoding:
//!
//! ```text
//! ┌──────────────┬─────────────────────────────────────┐
//! │ Byte 0       │ 0x90 | channel   (Note On)          │
//! │ Byte 1       │ pitch (speech act → note)           │
//! │ Byte 2       │ velocity (confidence)               │
//! ├──────────────┼─────────────────────────────────────┤
//! │ CC bytes     │ 0xB0 | channel, cc#, value           │
//! └──────────────┴─────────────────────────────────────┘
//! ```

use crate::cc::ConversationCC;
use crate::speech_act::SpeechAct;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

// ═══════════════════════════════════════════════════════════════════════
// CMidiEvent — a speech act at a point in time
// ═══════════════════════════════════════════════════════════════════════

/// A single CMIDI event — a speech act by an agent at a specific tick.
///
/// # Example
///
/// ```
/// use cmidi_core::{CMidiEvent, SpeechAct, ConversationCC};
///
/// let event = CMidiEvent::new(0, 0, SpeechAct::Assertion, 100, 480)
///     .with_cc(ConversationCC::Engagement, 90)
///     .with_cc(ConversationCC::Urgency, 60);
///
/// assert_eq!(event.note_on_bytes(), [0x90, 60, 100]);
/// assert_eq!(event.cc_values.len(), 2);
/// ```
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CMidiEvent {
    /// MIDI tick position (delta-time anchor).
    pub tick: u32,
    /// Agent channel that produced this speech act (0–15).
    pub agent_channel: u8,
    /// The type of speech act (maps to pitch).
    pub speech_act: SpeechAct,
    /// Note velocity — confidence or emphasis (1–127).
    pub velocity: u8,
    /// Duration in ticks — how long the idea persists.
    pub duration: u32,
    /// Paralinguistic features as (CC number, value) pairs.
    pub cc_values: Vec<(ConversationCC, u8)>,
}

impl CMidiEvent {
    /// Create a new event without paralinguistic features.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::{CMidiEvent, SpeechAct};
    ///
    /// let event = CMidiEvent::new(480, 0, SpeechAct::Question, 80, 960);
    /// assert_eq!(event.tick, 480);
    /// assert_eq!(event.speech_act, SpeechAct::Question);
    /// ```
    pub fn new(tick: u32, channel: u8, act: SpeechAct, velocity: u8, duration: u32) -> Self {
        Self {
            tick,
            agent_channel: channel,
            speech_act: act,
            velocity,
            duration,
            cc_values: vec![],
        }
    }

    /// Attach a paralinguistic CC value (builder pattern).
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::{CMidiEvent, SpeechAct, ConversationCC};
    ///
    /// let event = CMidiEvent::new(0, 0, SpeechAct::Objection, 120, 480)
    ///     .with_cc(ConversationCC::Sarcasm, 90);
    /// assert_eq!(event.cc_values.len(), 1);
    /// ```
    pub fn with_cc(mut self, cc: ConversationCC, value: u8) -> Self {
        self.cc_values.push((cc, value));
        self
    }

    /// Standard MIDI Note On bytes: `[0x90 | channel, note, velocity]`.
    ///
    /// Returns `[0, 0, 0]` for [`SpeechAct::Silence`].
    pub fn note_on_bytes(&self) -> [u8; 3] {
        if self.speech_act == SpeechAct::Silence {
            return [0, 0, 0];
        }
        [
            0x90 | (self.agent_channel & 0x0F),
            self.speech_act.note(),
            self.velocity,
        ]
    }

    /// Standard MIDI Note Off bytes: `[0x80 | channel, note, 0]`.
    ///
    /// Returns `[0, 0, 0]` for [`SpeechAct::Silence`].
    pub fn note_off_bytes(&self) -> [u8; 3] {
        if self.speech_act == SpeechAct::Silence {
            return [0, 0, 0];
        }
        [
            0x80 | (self.agent_channel & 0x0F),
            self.speech_act.note(),
            0,
        ]
    }

    /// CC messages as raw MIDI byte triples.
    ///
    /// Each triple is `[0xB0 | channel, cc_number, value]`.
    pub fn cc_bytes(&self) -> Vec<[u8; 3]> {
        self.cc_values
            .iter()
            .map(|(cc, val)| [0xB0 | (self.agent_channel & 0x0F), cc.cc_number(), *val])
            .collect()
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_note_on_bytes() {
        let event = CMidiEvent::new(0, 0, SpeechAct::Assertion, 100, 480);
        let bytes = event.note_on_bytes();
        assert_eq!(bytes[0], 0x90); // channel 0 Note On
        assert_eq!(bytes[1], 60); // C4
        assert_eq!(bytes[2], 100); // velocity
    }

    #[test]
    fn test_event_cc_bytes() {
        let event = CMidiEvent::new(0, 1, SpeechAct::Question, 80, 480)
            .with_cc(ConversationCC::Sarcasm, 90)
            .with_cc(ConversationCC::Urgency, 127);
        let cc = event.cc_bytes();
        assert_eq!(cc.len(), 2);
        assert_eq!(cc[0][0], 0xB1); // channel 1 CC
        assert_eq!(cc[0][1], 2); // Sarcasm CC#
        assert_eq!(cc[1][2], 127); // Urgency value
    }

    #[test]
    fn test_silence_event() {
        let event = CMidiEvent::new(0, 0, SpeechAct::Silence, 0, 480);
        assert_eq!(event.note_on_bytes(), [0, 0, 0]);
        assert_eq!(event.note_off_bytes(), [0, 0, 0]);
    }

    #[test]
    fn test_builder_pattern() {
        let event = CMidiEvent::new(100, 2, SpeechAct::Elaboration, 90, 480)
            .with_cc(ConversationCC::Nuance, 80)
            .with_cc(ConversationCC::Expertise, 70);
        assert_eq!(event.cc_values.len(), 2);
        assert_eq!(event.agent_channel, 2);
    }
}
