//! Fake Book charts — chord progressions for structured conversations.
//!
//! In jazz, a *fake book* gives musicians the chord changes for a tune.
//! CMIDI adapts this idea: a [`FakeBook`] defines the expected "chord
//! progression" of a structured conversation — which speech acts should
//! appear in each section, which agent leads, and how many bars each
//! section spans.
//!
//! ```text
//! ┌─────────────── Fake Book: Architecture Review ───────────────┐
//! │ Section A: Threat Model  │ Bars: 4 │ [Objection, Question]  │
//! │ Section B: Cost Analysis │ Bars: 4 │ [Assertion, Elab.]     │
//! │ Section C: Synthesis     │ Bars: 8 │ [All]                  │
//! │ Section D: Decision      │ Bars: 4 │ [Command, Agreement]   │
//! └──────────────────────────────────────────────────────────────┘
//! ```

use crate::agent::AgentRole;
use crate::speech_act::SpeechAct;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

// ═══════════════════════════════════════════════════════════════════════
// FakeBookSection — one section of a conversation chart
// ═══════════════════════════════════════════════════════════════════════

/// A single section of a fake book chart.
///
/// Defines which speech acts are "in the chord" for this section,
/// which agent (if any) takes the lead, and how many bars it spans.
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FakeBookSection {
    /// Human-readable label (e.g. `"Threat Model"`).
    pub label: String,
    /// Number of bars (measures) in this section.
    pub bars: u32,
    /// Expected speech acts — the "chord tones".
    pub chord: Vec<SpeechAct>,
    /// Agent who leads this section, if any.
    pub agent_role: Option<AgentRole>,
}

// ═══════════════════════════════════════════════════════════════════════
// FakeBook — full conversation chart
// ═══════════════════════════════════════════════════════════════════════

/// A fake book chart — the chord progression of a conversation.
///
/// Pre-built charts model common multi-agent workflows (architecture
/// reviews, bug triages, brainstorming sessions, etc.).
///
/// # Example
///
/// ```
/// use cmidi_core::FakeBook;
///
/// let chart = FakeBook::architecture_review();
/// assert_eq!(chart.form.len(), 4);
/// assert_eq!(chart.total_bars(), 20);
/// ```
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct FakeBook {
    /// Title of the chart / conversation template.
    pub title: String,
    /// Tonic speech act (key centre).
    pub key: SpeechAct,
    /// Tempo in BPM.
    pub tempo: f64,
    /// Ordered sections of the chart.
    pub form: Vec<FakeBookSection>,
}

impl FakeBook {
    /// Standard "Architecture Review" chart (AABA-like form).
    ///
    /// Four sections: Threat Model → Cost Analysis → Synthesis → Decision.
    pub fn architecture_review() -> Self {
        Self {
            title: "Architecture Review".into(),
            key: SpeechAct::Assertion,
            tempo: 100.0,
            form: vec![
                FakeBookSection {
                    label: "Threat Model".into(),
                    bars: 4,
                    chord: vec![SpeechAct::Objection, SpeechAct::Question],
                    agent_role: Some(AgentRole::Guardian),
                },
                FakeBookSection {
                    label: "Cost Analysis".into(),
                    bars: 4,
                    chord: vec![SpeechAct::Assertion, SpeechAct::Elaboration],
                    agent_role: Some(AgentRole::Builder),
                },
                FakeBookSection {
                    label: "Synthesis".into(),
                    bars: 8,
                    chord: SpeechAct::all(),
                    agent_role: None,
                },
                FakeBookSection {
                    label: "Decision".into(),
                    bars: 4,
                    chord: vec![SpeechAct::Command, SpeechAct::Agreement],
                    agent_role: Some(AgentRole::Conductor),
                },
            ],
        }
    }

    /// "Bug Triage" chart — fast, urgent, three sections.
    ///
    /// Reproduce → Diagnose → Prioritize.
    pub fn bug_triage() -> Self {
        Self {
            title: "Bug Triage".into(),
            key: SpeechAct::Objection,
            tempo: 140.0,
            form: vec![
                FakeBookSection {
                    label: "Reproduce".into(),
                    bars: 2,
                    chord: vec![SpeechAct::Question, SpeechAct::Assertion],
                    agent_role: Some(AgentRole::Researcher),
                },
                FakeBookSection {
                    label: "Diagnose".into(),
                    bars: 4,
                    chord: vec![SpeechAct::Elaboration],
                    agent_role: Some(AgentRole::Explorer),
                },
                FakeBookSection {
                    label: "Prioritize".into(),
                    bars: 2,
                    chord: vec![SpeechAct::Command],
                    agent_role: Some(AgentRole::Conductor),
                },
            ],
        }
    }

    /// Total number of bars across all sections.
    pub fn total_bars(&self) -> u32 {
        self.form
            .iter()
            .fold(0, |total, s| total.saturating_add(s.bars))
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fake_book_architecture() {
        let fb = FakeBook::architecture_review();
        assert_eq!(fb.form.len(), 4);
        assert_eq!(fb.total_bars(), 20);
        assert_eq!(fb.key, SpeechAct::Assertion);
    }

    #[test]
    fn test_fake_book_bug_triage() {
        let fb = FakeBook::bug_triage();
        assert_eq!(fb.form.len(), 3);
        assert!(fb.tempo > 130.0);
    }
}
