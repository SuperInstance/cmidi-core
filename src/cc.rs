//! Paralinguistic features mapped to MIDI Continuous Controllers (CC).
//!
//! In the CMIDI protocol, conversational nuance beyond the speech-act
//! pitch is expressed through CC values on the same channel. This module
//! defines the standard CC number assignments and their semantic meaning.
//!
//! | CC # | Name              | Range Semantics                        |
//! |------|-------------------|----------------------------------------|
//! | 1    | Engagement        | 0 = disengaged, 127 = flow state       |
//! | 2    | Sarcasm           | 0 = sincere, 127 = maximum irony       |
//! | 7    | Salience          | Volume — importance weight             |
//! | 10   | Sentiment         | 0 = objecting, 127 = endorsing         |
//! | 11   | Nuance            | Subtext depth                          |
//! | 16   | Expertise         | Domain specialization level            |
//! | 17   | Urgency           | Time pressure                          |
//! | 18   | ReferenceDepth    | How deeply sourced                     |
//! | 19   | Novelty           | How new / original                     |
//! | 102  | Tension           | Conversational dissonance              |
//! | 103  | VoiceLeading      | Semantic transition smoothness         |
//! | 104  | ConservationRatio | CR from tensor-MIDI representation     |

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

// ═══════════════════════════════════════════════════════════════════════
// ConversationCC — paralinguistic CC assignments
// ═══════════════════════════════════════════════════════════════════════

/// Standard CC numbers for paralinguistic conversation dimensions.
///
/// Each variant's discriminant is the actual MIDI CC number, so you can
/// cast directly: `ConversationCC::Engagement as u8 == 1`.
///
/// # Example
///
/// ```
/// use cmidi_core::ConversationCC;
///
/// assert_eq!(ConversationCC::Engagement.cc_number(), 1);
/// assert_eq!(ConversationCC::Tension.cc_number(), 102);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum ConversationCC {
    /// Mod wheel — engagement level (0 = disengaged, 127 = flow state).
    Engagement = 1,
    /// Breath controller — irony / sarcasm depth.
    Sarcasm = 2,
    /// Channel volume — salience / importance weight.
    Salience = 7,
    /// Pan position — sentiment polarity (0 = objecting, 127 = endorsing).
    Sentiment = 10,
    /// Expression controller — subtext depth.
    Nuance = 11,
    /// General Purpose 1 — domain specialization.
    Expertise = 16,
    /// General Purpose 2 — time pressure / urgency.
    Urgency = 17,
    /// General Purpose 3 — how deeply sourced.
    ReferenceDepth = 18,
    /// General Purpose 4 — novelty / originality.
    Novelty = 19,
    /// Conversational dissonance level.
    Tension = 102,
    /// Semantic transition smoothness (voice leading).
    VoiceLeading = 103,
    /// Conservation Ratio from the tensor-MIDI representation.
    ConservationRatio = 104,
}

impl ConversationCC {
    /// Returns the MIDI CC number for this paralinguistic dimension.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::ConversationCC;
    ///
    /// assert_eq!(ConversationCC::Sarcasm.cc_number(), 2);
    /// ```
    pub fn cc_number(&self) -> u8 {
        *self as u8
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cc_numbers() {
        assert_eq!(ConversationCC::Engagement.cc_number(), 1);
        assert_eq!(ConversationCC::Sarcasm.cc_number(), 2);
        assert_eq!(ConversationCC::Salience.cc_number(), 7);
        assert_eq!(ConversationCC::Sentiment.cc_number(), 10);
        assert_eq!(ConversationCC::Nuance.cc_number(), 11);
        assert_eq!(ConversationCC::Expertise.cc_number(), 16);
        assert_eq!(ConversationCC::Urgency.cc_number(), 17);
        assert_eq!(ConversationCC::ReferenceDepth.cc_number(), 18);
        assert_eq!(ConversationCC::Novelty.cc_number(), 19);
        assert_eq!(ConversationCC::Tension.cc_number(), 102);
        assert_eq!(ConversationCC::VoiceLeading.cc_number(), 103);
        assert_eq!(ConversationCC::ConservationRatio.cc_number(), 104);
    }
}
