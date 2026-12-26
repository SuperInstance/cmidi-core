//! Speech acts mapped to pitch classes.
//!
//! In the CMIDI protocol, every conversational move is classified as a
//! **speech act** and assigned a pitch class. The diatonic scale
//! (C–B, white keys) provides seven distinct speech-act categories;
//! silence maps to a musical rest (note number 0).
//!
//! | Speech Act   | Note | Interval from C |
//! |-------------|------|-----------------|
//! | Assertion   | C4   | unison          |
//! | Question    | D4   | M2              |
//! | Command     | E4   | M3              |
//! | Agreement   | F4   | P4              |
//! | Objection   | G4   | P5              |
//! | Elaboration | A4   | M6              |
//! | Transition  | B4   | M7              |
//! | Silence     | rest | —               |
//!
//! Two speech acts are **consonant** when the interval between them is
//! a traditional consonance (unison, m3, M3, P4, P5, m6, octave). This
//! models conversational harmony: agreement + assertion = stable chord;
//! objection + elaboration may introduce productive tension.

use std::fmt;
use std::str::FromStr;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

// ═══════════════════════════════════════════════════════════════════════
// SpeechAct enum
// ═══════════════════════════════════════════════════════════════════════

/// A speech-act category mapped to a diatonic pitch class.
///
/// Following the CMIDI specification, each variant occupies one white key
/// on the piano keyboard (C through B). Silence is encoded as a rest
/// (note number 0) and is excluded from harmonic analysis.
///
/// # Example
///
/// ```
/// use cmidi_core::SpeechAct;
///
/// let act = SpeechAct::Objection;
/// assert_eq!(act.note(), 67); // G4
/// assert!(act.is_consonant_with(&SpeechAct::Assertion)); // P5
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum SpeechAct {
    /// C — ground truth, factual claim.
    Assertion,
    /// D — inquiry, opening a topic.
    Question,
    /// E — directive, instruction.
    Command,
    /// F — harmonization, acknowledgment.
    Agreement,
    /// G — dissonance, disagreement.
    Objection,
    /// A — development, extension of an idea.
    Elaboration,
    /// B — modulation, topic shift.
    Transition,
    /// Rest — strategic listening.
    Silence,
}

impl SpeechAct {
    /// MIDI note number for this speech act in octave 4 (middle register).
    ///
    /// Returns 0 for [`SpeechAct::Silence`], which encodes a rest.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::SpeechAct;
    ///
    /// assert_eq!(SpeechAct::Assertion.note(), 60);  // C4
    /// assert_eq!(SpeechAct::Question.note(), 62);   // D4
    /// assert_eq!(SpeechAct::Silence.note(), 0);     // rest
    /// ```
    pub fn note(&self) -> u8 {
        match self {
            Self::Assertion => 60,   // C4
            Self::Question => 62,    // D4
            Self::Command => 64,     // E4
            Self::Agreement => 65,   // F4
            Self::Objection => 67,   // G4
            Self::Elaboration => 69, // A4
            Self::Transition => 71,  // B4
            Self::Silence => 0,      // rest
        }
    }

    /// MIDI note number in an arbitrary octave (0–8).
    ///
    /// Clamps the result to the valid MIDI range 0–127. Silence always
    /// returns 0 regardless of octave.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::SpeechAct;
    ///
    /// // Objection base pitch class is 7 (G); octave 5 → 7 + 60 = 67
    /// assert_eq!(SpeechAct::Objection.note_in_octave(5), 67);
    /// ```
    pub fn note_in_octave(&self, octave: u8) -> u8 {
        if *self == Self::Silence {
            return 0;
        }
        // Extract the pitch class (0–11) from the default note, then shift.
        let base = self.note() % 12;
        base.saturating_add(octave.saturating_mul(12)).min(127)
    }

    /// Signed interval in semitones from `self` to `other`.
    ///
    /// Positive = ascending, negative = descending.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::SpeechAct;
    ///
    /// // C→G = +7 semitones (perfect fifth)
    /// assert_eq!(SpeechAct::Assertion.interval(&SpeechAct::Objection), 7);
    /// ```
    pub fn interval(&self, other: &SpeechAct) -> i8 {
        other.note() as i8 - self.note() as i8
    }

    /// Returns `true` when the interval between `self` and `other`
    /// is a traditional consonance.
    ///
    /// Consonant intervals: unison (0), minor third (3), major third (4),
    /// perfect fourth (5), perfect fifth (7), minor sixth (8), octave (12).
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::SpeechAct;
    ///
    /// // C and G form a perfect fifth — consonant
    /// assert!(SpeechAct::Assertion.is_consonant_with(&SpeechAct::Objection));
    /// // C and B form a major seventh — dissonant
    /// assert!(!SpeechAct::Assertion.is_consonant_with(&SpeechAct::Transition));
    /// ```
    pub fn is_consonant_with(&self, other: &SpeechAct) -> bool {
        let interval = self.interval(other).abs();
        // Unison, m3, M3, P4, P5, m6, octave
        matches!(interval, 0 | 3 | 4 | 5 | 7 | 8 | 12)
    }

    /// All spoken (non-silence) speech acts in diatonic order.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::SpeechAct;
    ///
    /// assert_eq!(SpeechAct::all().len(), 7);
    /// ```
    pub fn all() -> Vec<SpeechAct> {
        vec![
            Self::Assertion,
            Self::Question,
            Self::Command,
            Self::Agreement,
            Self::Objection,
            Self::Elaboration,
            Self::Transition,
        ]
    }

    /// Look up a speech act by its MIDI pitch class (0–11).
    ///
    /// Returns `None` for pitch classes that don't map to any speech act
    /// (the "black keys" — C♯, D♯, F♯, G♯, A♯).
    pub fn from_pitch_class(pc: u8) -> Option<SpeechAct> {
        match pc {
            0 => Some(Self::Assertion),   // C
            2 => Some(Self::Question),    // D
            4 => Some(Self::Command),     // E
            5 => Some(Self::Agreement),   // F
            7 => Some(Self::Objection),   // G
            9 => Some(Self::Elaboration), // A
            11 => Some(Self::Transition), // B
            _ => None,
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Display
// ═══════════════════════════════════════════════════════════════════════

impl fmt::Display for SpeechAct {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Assertion => write!(f, "C (assert)"),
            Self::Question => write!(f, "D (question)"),
            Self::Command => write!(f, "E (command)"),
            Self::Agreement => write!(f, "F (agree)"),
            Self::Objection => write!(f, "G (object)"),
            Self::Elaboration => write!(f, "A (elaborate)"),
            Self::Transition => write!(f, "B (transition)"),
            Self::Silence => write!(f, "_ (silence)"),
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════
// FromStr — parse "assertion" → SpeechAct::Assertion
// ═══════════════════════════════════════════════════════════════════════

/// Parse a speech act from its lowercase English name.
///
/// Accepts the full name (e.g. `"assertion"`, `"question"`) or the
/// short note name (e.g. `"c"`, `"d"`, `"g"`). Case-insensitive.
///
/// # Example
///
/// ```
/// use cmidi_core::SpeechAct;
/// use std::str::FromStr;
///
/// assert_eq!(SpeechAct::from_str("assertion").unwrap(), SpeechAct::Assertion);
/// assert_eq!(SpeechAct::from_str("objection").unwrap(), SpeechAct::Objection);
/// assert_eq!(SpeechAct::from_str("silence").unwrap(), SpeechAct::Silence);
/// assert!(SpeechAct::from_str("banana").is_err());
/// ```
impl FromStr for SpeechAct {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "assertion" | "c" => Ok(Self::Assertion),
            "question" | "d" => Ok(Self::Question),
            "command" | "e" => Ok(Self::Command),
            "agreement" | "f" => Ok(Self::Agreement),
            "objection" | "g" => Ok(Self::Objection),
            "elaboration" | "a" => Ok(Self::Elaboration),
            "transition" | "b" => Ok(Self::Transition),
            "silence" | "_" | "rest" => Ok(Self::Silence),
            other => Err(format!("unknown speech act: {:?}", other)),
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn test_speech_act_notes() {
        assert_eq!(SpeechAct::Assertion.note(), 60); // C4
        assert_eq!(SpeechAct::Objection.note(), 67); // G4
        assert_eq!(SpeechAct::Silence.note(), 0);
    }

    #[test]
    fn test_speech_act_octave() {
        assert_eq!(SpeechAct::Assertion.note_in_octave(5), 60); // C5
        assert_eq!(SpeechAct::Objection.note_in_octave(4), 55); // G4
    }

    #[test]
    fn test_consonance() {
        assert!(SpeechAct::Assertion.is_consonant_with(&SpeechAct::Assertion));
        assert!(SpeechAct::Assertion.is_consonant_with(&SpeechAct::Objection));
        assert!(!SpeechAct::Assertion.is_consonant_with(&SpeechAct::Transition));
    }

    #[test]
    fn test_interval() {
        assert_eq!(SpeechAct::Assertion.interval(&SpeechAct::Objection), 7);
        assert_eq!(SpeechAct::Objection.interval(&SpeechAct::Assertion), -7);
    }

    #[test]
    fn test_all_speech_acts() {
        assert_eq!(SpeechAct::all().len(), 7);
    }

    #[test]
    fn test_display() {
        assert!(SpeechAct::Assertion.to_string().contains("assert"));
        assert!(SpeechAct::Silence.to_string().contains("silence"));
    }

    #[test]
    fn test_from_str_full_names() {
        assert_eq!(
            SpeechAct::from_str("assertion").unwrap(),
            SpeechAct::Assertion
        );
        assert_eq!(
            SpeechAct::from_str("question").unwrap(),
            SpeechAct::Question
        );
        assert_eq!(SpeechAct::from_str("command").unwrap(), SpeechAct::Command);
        assert_eq!(
            SpeechAct::from_str("agreement").unwrap(),
            SpeechAct::Agreement
        );
        assert_eq!(
            SpeechAct::from_str("objection").unwrap(),
            SpeechAct::Objection
        );
        assert_eq!(
            SpeechAct::from_str("elaboration").unwrap(),
            SpeechAct::Elaboration
        );
        assert_eq!(
            SpeechAct::from_str("transition").unwrap(),
            SpeechAct::Transition
        );
        assert_eq!(SpeechAct::from_str("silence").unwrap(), SpeechAct::Silence);
    }

    #[test]
    fn test_from_str_note_names() {
        assert_eq!(SpeechAct::from_str("c").unwrap(), SpeechAct::Assertion);
        assert_eq!(SpeechAct::from_str("g").unwrap(), SpeechAct::Objection);
    }

    #[test]
    fn test_from_str_case_insensitive() {
        assert_eq!(
            SpeechAct::from_str("ASSERTION").unwrap(),
            SpeechAct::Assertion
        );
        assert_eq!(
            SpeechAct::from_str("Objection").unwrap(),
            SpeechAct::Objection
        );
    }

    #[test]
    fn test_from_str_error() {
        assert!(SpeechAct::from_str("banana").is_err());
    }

    #[test]
    fn test_from_pitch_class() {
        assert_eq!(SpeechAct::from_pitch_class(0), Some(SpeechAct::Assertion));
        assert_eq!(SpeechAct::from_pitch_class(7), Some(SpeechAct::Objection));
        assert_eq!(SpeechAct::from_pitch_class(1), None); // C♯ — not mapped
    }
}
