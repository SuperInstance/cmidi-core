//! Conversation sessions — the top-level CMIDI container.
//!
//! A [`Conversation`] is a multi-track CMIDI session that groups agents,
//! events, tempo, key, and time signature. It provides methods for
//! tension analysis, merging, transposition, filtering, and full
//! statistical analysis.
//!
//! ```text
//! Conversation
//! ├── title, tempo_bpm, key (tonic SpeechAct)
//! ├── time_signature (e.g. 4/4, 7/8)
//! ├── agents[]   — who's in the room
//! ├── events[]   — what was said, when, how
//! └── ticks_per_beat — MIDI resolution
//! ```

use std::collections::HashMap;

#[cfg(test)]
use crate::agent::AgentRole;
use crate::agent::CMAgent;
use crate::cc::ConversationCC;
use crate::event::CMidiEvent;
use crate::speech_act::SpeechAct;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// The most beats that `analyze` and `avg_tension` sample.
pub const MAX_ANALYSIS_BEATS: usize = 100_000;

/// Fraction of pairs of sounding speech acts that are dissonant, from the count
/// of each act (indexed by declaration order; Silence is ignored).
fn dissonance(counts: &[u64; 8]) -> f64 {
    let acts = SpeechAct::all();
    let (mut dissonant, mut total) = (0.0, 0.0);
    for (i, a) in acts.iter().enumerate() {
        for b in &acts[i..] {
            let (m, n) = (counts[*a as usize] as f64, counts[*b as usize] as f64);
            let pairs = if a == b { m * (m - 1.0) / 2.0 } else { m * n };
            total += pairs;
            if !a.is_consonant_with(b) {
                dissonant += pairs;
            }
        }
    }
    if total == 0.0 {
        0.0
    } else {
        dissonant / total
    }
}

// ═══════════════════════════════════════════════════════════════════════
// ConversationAnalysis — full statistical profile
// ═══════════════════════════════════════════════════════════════════════

/// A comprehensive analysis of a [`Conversation`].
///
/// Returned by [`Conversation::analyze`]. Contains the tension curve
/// sampled at every beat, a histogram of speech-act usage, the
/// dominant (most-used) speech act, and the tick at which tension peaks.
///
/// # Example
///
/// ```
/// use cmidi_core::*;
///
/// let mut conv = Conversation::debate("Analysis Demo");
/// conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
/// conv.speak(0, 1, SpeechAct::Objection, 120, 480);
/// conv.speak(480, 0, SpeechAct::Elaboration, 80, 480);
///
/// let analysis = conv.analyze();
/// assert!(!analysis.tension_curve.is_empty());
/// assert!(analysis.speech_act_histogram.contains_key(&SpeechAct::Assertion));
/// ```
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ConversationAnalysis {
    /// Tension value at each beat (sampled every `ticks_per_beat`).
    pub tension_curve: Vec<f64>,
    /// Count of each speech act used in the conversation.
    pub speech_act_histogram: HashMap<SpeechAct, usize>,
    /// The most frequently used speech act.
    pub dominant_key: SpeechAct,
    /// Tick at which tension reaches its maximum.
    pub peak_tension_tick: u32,
}

// ═══════════════════════════════════════════════════════════════════════
// EventIterator — iterate events sorted by tick
// ═══════════════════════════════════════════════════════════════════════

/// An iterator that yields [`CMidiEvent`]s in tick order.
///
/// Created by [`Conversation::events_sorted`].
pub struct EventIterator {
    events: Vec<CMidiEvent>,
    index: usize,
}

impl Iterator for EventIterator {
    type Item = CMidiEvent;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index < self.events.len() {
            let event = self.events[self.index].clone();
            self.index += 1;
            Some(event)
        } else {
            None
        }
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Conversation — the session container
// ═══════════════════════════════════════════════════════════════════════

/// A CMIDI conversation session with tempo, key, agents, and events.
///
/// This is the primary data structure. Create one with a preset
/// ([`Conversation::debate`], [`Conversation::exploration`],
/// [`Conversation::adversarial`]) or build from scratch with
/// [`Conversation::new`].
///
/// # Example
///
/// ```
/// use cmidi_core::*;
///
/// let mut conv = Conversation::debate("Sprint Retro");
/// conv.add_agent(CMAgent::new("alice", 0, AgentRole::Researcher));
/// conv.add_agent(CMAgent::new("bob", 1, AgentRole::Critic));
///
/// conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
/// conv.speak(480, 1, SpeechAct::Objection, 120, 960);
///
/// assert_eq!(conv.events.len(), 2);
/// ```
#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Conversation {
    /// Human-readable title of this conversation.
    pub title: String,
    /// Tempo in beats per minute.
    pub tempo_bpm: f64,
    /// Tonic speech act — the "key" of the conversation.
    pub key: SpeechAct,
    /// Time signature as (beats_per_measure, beat_unit).
    pub time_signature: (u8, u8),
    /// Registered agents (channels 0–15).
    pub agents: Vec<CMAgent>,
    /// All speech-act events in this conversation.
    pub events: Vec<CMidiEvent>,
    /// MIDI resolution: ticks per quarter note.
    pub ticks_per_beat: u32,
}

impl Conversation {
    /// Create a new conversation with full specification.
    ///
    /// Defaults to 4/4 time and 480 ticks per beat.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::{Conversation, SpeechAct};
    ///
    /// let conv = Conversation::new("My Chat", 100.0, SpeechAct::Question);
    /// assert_eq!(conv.title, "My Chat");
    /// assert_eq!(conv.tempo_bpm, 100.0);
    /// ```
    pub fn new(title: &str, bpm: f64, key: SpeechAct) -> Self {
        Self {
            title: title.into(),
            tempo_bpm: bpm,
            key,
            time_signature: (4, 4),
            agents: vec![],
            events: vec![],
            ticks_per_beat: 480,
        }
    }

    /// Create a standard **debate** session (4/4, 120 BPM, Assertion key).
    pub fn debate(title: &str) -> Self {
        Self::new(title, 120.0, SpeechAct::Assertion)
    }

    /// Create an **exploratory** session (7/8, 90 BPM, Question key).
    pub fn exploration(title: &str) -> Self {
        let mut c = Self::new(title, 90.0, SpeechAct::Question);
        c.time_signature = (7, 8);
        c
    }

    /// Create an **adversarial** session (fast, Objection key).
    pub fn adversarial(title: &str) -> Self {
        Self::new(title, 160.0, SpeechAct::Objection)
    }

    /// Register an agent in this conversation.
    pub fn add_agent(&mut self, agent: CMAgent) {
        self.agents.push(agent);
    }

    /// Append a raw event to the conversation.
    pub fn add_event(&mut self, event: CMidiEvent) {
        self.events.push(event);
    }

    /// Convenience: speak a speech act at a given tick.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::*;
    ///
    /// let mut conv = Conversation::debate("Quick");
    /// conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
    /// assert_eq!(conv.events.len(), 1);
    /// ```
    pub fn speak(&mut self, tick: u32, channel: u8, act: SpeechAct, velocity: u8, duration: u32) {
        self.add_event(CMidiEvent::new(tick, channel, act, velocity, duration));
    }

    /// Speak with paralinguistic features attached.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::*;
    ///
    /// let mut conv = Conversation::debate("Sarcastic");
    /// conv.speak_with(0, 0, SpeechAct::Objection, 120, 480,
    ///     &[(ConversationCC::Sarcasm, 90), (ConversationCC::Urgency, 127)]);
    /// assert_eq!(conv.events[0].cc_values.len(), 2);
    /// ```
    pub fn speak_with(
        &mut self,
        tick: u32,
        channel: u8,
        act: SpeechAct,
        velocity: u8,
        duration: u32,
        features: &[(ConversationCC, u8)],
    ) {
        let mut event = CMidiEvent::new(tick, channel, act, velocity, duration);
        for (cc, val) in features {
            event = event.with_cc(*cc, *val);
        }
        self.add_event(event);
    }

    // ══════════════════════════════════════════════════════════════
    // Duration helpers
    // ══════════════════════════════════════════════════════════════

    /// Total duration in ticks (end of the last event).
    pub fn duration_ticks(&self) -> u32 {
        self.events
            .iter()
            .map(|e| e.tick.saturating_add(e.duration))
            .max()
            .unwrap_or(0)
    }

    /// Total duration in seconds, derived from ticks and tempo.
    pub fn duration_seconds(&self) -> f64 {
        let beats = self.duration_ticks() as f64 / self.ticks_per_beat as f64;
        beats * 60.0 / self.tempo_bpm
    }

    // ══════════════════════════════════════════════════════════════
    // Tension analysis
    // ══════════════════════════════════════════════════════════════

    /// Measure harmonic tension at a given tick.
    ///
    /// Tension = fraction of dissonant pairs among all simultaneously
    /// active speech-act intervals. Returns 0.0 when fewer than two
    /// voices are active.
    pub fn tension_at(&self, tick: u32) -> f64 {
        let mut counts = [0u64; 8];
        for e in &self.events {
            if tick >= e.tick && tick < e.tick.saturating_add(e.duration) {
                counts[e.speech_act as usize] += 1;
            }
        }
        dissonance(&counts)
    }

    /// Tension at each of the first `samples` beats, in one pass over the events.
    fn beat_tensions(&self, samples: usize) -> Vec<f64> {
        let tpb = u64::from(self.ticks_per_beat.max(1));
        let beat = |tick: u32| ((u64::from(tick) + tpb - 1) / tpb).min(samples as u64) as usize;
        let mut changes = vec![[0i64; 8]; samples + 1];
        for e in &self.events {
            let act = e.speech_act as usize;
            changes[beat(e.tick)][act] += 1;
            changes[beat(e.tick.saturating_add(e.duration))][act] -= 1;
        }
        let mut now = [0i64; 8];
        changes[..samples]
            .iter()
            .map(|change| {
                now.iter_mut().zip(change).for_each(|(n, c)| *n += c);
                dissonance(&now.map(|n| n as u64))
            })
            .collect()
    }

    /// Beats that `analyze` and `avg_tension` sample.
    fn beats(&self) -> usize {
        let duration = self.duration_ticks();
        if duration == 0 {
            return 0;
        }
        let beats = (duration / self.ticks_per_beat.max(1)).max(1) as usize;
        beats.min(MAX_ANALYSIS_BEATS)
    }

    /// Average tension across the whole conversation (sampled at each beat).
    pub fn avg_tension(&self) -> f64 {
        let curve = self.beat_tensions(self.beats());
        if curve.is_empty() {
            return 0.0;
        }
        curve.iter().sum::<f64>() / curve.len() as f64
    }

    // ══════════════════════════════════════════════════════════════
    // MIDI serialization (delegated to crate::midi)
    // ══════════════════════════════════════════════════════════════

    /// Export to raw MIDI bytes (Format 0, single track).
    ///
    /// Delegates to [`crate::midi::conversation_to_midi`].
    pub fn to_midi_bytes(&self) -> Vec<u8> {
        crate::midi::conversation_to_midi(self)
    }

    /// Like [`to_midi_bytes`](Self::to_midi_bytes), but an error instead of
    /// adjusting anything MIDI cannot hold.
    pub fn try_to_midi_bytes(&self) -> Result<Vec<u8>, String> {
        crate::midi::try_conversation_to_midi(self)
    }

    /// Parse raw MIDI bytes back into a Conversation.
    ///
    /// Delegates to [`crate::midi::conversation_from_midi`].
    pub fn from_midi_bytes(data: &[u8]) -> Result<Conversation, String> {
        crate::midi::conversation_from_midi(data)
    }

    // ══════════════════════════════════════════════════════════════
    // Merge — combine two conversations
    // ══════════════════════════════════════════════════════════════

    /// Merge another conversation into a new combined conversation.
    ///
    /// Agents from both conversations are unioned. Events from `other`
    /// are appended. The title and metadata come from `self`.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::*;
    ///
    /// let mut a = Conversation::debate("Part A");
    /// a.speak(0, 0, SpeechAct::Assertion, 100, 480);
    ///
    /// let mut b = Conversation::debate("Part B");
    /// b.speak(480, 1, SpeechAct::Objection, 120, 480);
    ///
    /// let merged = a.merge(&b);
    /// assert_eq!(merged.events.len(), 2);
    /// ```
    pub fn merge(&self, other: &Conversation) -> Conversation {
        let mut combined = self.clone();

        // Merge agents — add any channel not already present
        let existing_channels: std::collections::HashSet<u8> =
            self.agents.iter().map(|a| a.channel).collect();
        for agent in &other.agents {
            if !existing_channels.contains(&agent.channel) {
                combined.agents.push(agent.clone());
            }
        }

        // Append all events from the other conversation
        combined.events.extend(other.events.iter().cloned());

        combined
    }

    // ══════════════════════════════════════════════════════════════
    // Transpose — shift all pitches
    // ══════════════════════════════════════════════════════════════

    /// Transpose all pitches by a number of semitones.
    ///
    /// Positive = up, negative = down. The resulting pitch is clamped
    /// to the valid MIDI range (0–127). Events that would transpose to
    /// pitch 0 are treated as silence.
    ///
    /// **Note:** This changes the raw MIDI note numbers but does *not*
    /// change the [`SpeechAct`] enum variant. It exists for musical
    /// exploration of the encoded conversation.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::*;
    ///
    /// let mut conv = Conversation::debate("Shift");
    /// conv.speak(0, 0, SpeechAct::Assertion, 100, 480); // C4 = 60
    ///
    /// let shifted = conv.transpose(12); // up one octave → C5 = 72
    /// // The speech act is unchanged, but to_midi_bytes will use the
    /// // transposed note. (See note above.)
    /// assert_eq!(shifted.events.len(), 1);
    /// ```
    pub fn transpose(&self, semitones: i8) -> Conversation {
        let mut transposed = self.clone();
        for event in &mut transposed.events {
            if event.speech_act == SpeechAct::Silence {
                continue;
            }
            let current = event.speech_act.note() as i16 + semitones as i16;
            let clamped = current.clamp(1, 127) as u8;
            // Update the speech act to the closest matching one at the new pitch
            let pitch_class = clamped % 12;
            if let Some(act) = SpeechAct::from_pitch_class(pitch_class) {
                event.speech_act = act;
            }
            // If the pitch class doesn't map to a speech act, keep the original
            // (the transposition still affects the raw note in MIDI output)
        }
        transposed
    }

    // ══════════════════════════════════════════════════════════════
    // Analyze — full statistical profile
    // ══════════════════════════════════════════════════════════════

    /// Produce a comprehensive statistical analysis of the conversation.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::*;
    ///
    /// let mut conv = Conversation::debate("Stats");
    /// conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
    /// conv.speak(0, 1, SpeechAct::Objection, 120, 480);
    /// conv.speak(480, 0, SpeechAct::Agreement, 80, 480);
    ///
    /// let analysis = conv.analyze();
    /// assert_eq!(analysis.speech_act_histogram[&SpeechAct::Assertion], 1);
    /// assert!(analysis.peak_tension_tick <= 480);
    /// ```
    pub fn analyze(&self) -> ConversationAnalysis {
        // Build the tension curve — one sample per beat
        let tension_curve = self.beat_tensions(self.beats());

        let peak_tension_tick = if tension_curve.is_empty() {
            0
        } else {
            let (idx, _) = tension_curve
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap();
            idx as u32 * self.ticks_per_beat.max(1)
        };

        // Build the speech-act histogram
        let mut histogram: HashMap<SpeechAct, usize> = HashMap::new();
        for event in &self.events {
            if event.speech_act != SpeechAct::Silence {
                *histogram.entry(event.speech_act).or_insert(0) += 1;
            }
        }

        // Determine the dominant speech act
        let dominant_key = histogram
            .iter()
            .max_by_key(|(act, &count)| (count, std::cmp::Reverse(act.note())))
            .map(|(act, _)| *act)
            .unwrap_or(SpeechAct::Silence);

        ConversationAnalysis {
            tension_curve,
            speech_act_histogram: histogram,
            dominant_key,
            peak_tension_tick,
        }
    }

    // ══════════════════════════════════════════════════════════════
    // EventIterator — iterate sorted by tick
    // ══════════════════════════════════════════════════════════════

    /// Return an iterator over all events sorted by tick position.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::*;
    ///
    /// let mut conv = Conversation::debate("Iter");
    /// conv.speak(480, 0, SpeechAct::Question, 80, 480);
    /// conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
    ///
    /// let sorted: Vec<_> = conv.events_sorted().collect();
    /// assert_eq!(sorted[0].tick, 0);
    /// assert_eq!(sorted[1].tick, 480);
    /// ```
    pub fn events_sorted(&self) -> EventIterator {
        let mut events = self.events.clone();
        events.sort_by_key(|e| e.tick);
        EventIterator { events, index: 0 }
    }

    // ══════════════════════════════════════════════════════════════
    // Filter by agent channel
    // ══════════════════════════════════════════════════════════════

    /// Extract a sub-conversation containing only events from the given channel.
    ///
    /// The returned conversation shares the same title, tempo, key, and
    /// time signature but contains only the filtered agent and events.
    ///
    /// # Example
    ///
    /// ```
    /// use cmidi_core::*;
    ///
    /// let mut conv = Conversation::debate("Filter");
    /// conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
    /// conv.speak(480, 1, SpeechAct::Objection, 120, 960);
    ///
    /// let ch0 = conv.filter_by_agent(0);
    /// assert_eq!(ch0.events.len(), 1);
    /// assert_eq!(ch0.events[0].agent_channel, 0);
    /// ```
    pub fn filter_by_agent(&self, channel: u8) -> Conversation {
        let mut filtered = Conversation::new(
            &format!("{} [ch{}]", self.title, channel),
            self.tempo_bpm,
            self.key,
        );
        filtered.time_signature = self.time_signature;
        filtered.ticks_per_beat = self.ticks_per_beat;

        // Keep only the matching agent
        for agent in &self.agents {
            if agent.channel == channel {
                filtered.agents.push(agent.clone());
            }
        }

        // Keep only events from this channel
        for event in &self.events {
            if event.agent_channel == channel {
                filtered.events.push(event.clone());
            }
        }

        filtered
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_conversation_basic() {
        let mut conv = Conversation::debate("Test Debate");
        conv.add_agent(CMAgent::new("alice", 0, AgentRole::Researcher));
        conv.add_agent(CMAgent::new("bob", 1, AgentRole::Critic));
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        conv.speak(480, 1, SpeechAct::Objection, 120, 960);
        assert_eq!(conv.events.len(), 2);
        assert!(conv.duration_ticks() > 0);
    }

    #[test]
    fn test_conversation_duration() {
        let mut conv = Conversation::debate("Test");
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        conv.speak(480, 0, SpeechAct::Elaboration, 80, 480);
        assert_eq!(conv.duration_ticks(), 960);
    }

    #[test]
    fn test_conversation_seconds() {
        let mut conv = Conversation::debate("Test"); // 120 BPM
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480); // 1 beat
                                                          // 60/120 = 0.5s per beat
        assert!((conv.duration_seconds() - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_exploration_session() {
        let conv = Conversation::exploration("Explore");
        assert_eq!(conv.time_signature, (7, 8));
        assert_eq!(conv.key, SpeechAct::Question);
    }

    #[test]
    fn test_adversarial_session() {
        let conv = Conversation::adversarial("Fight");
        assert_eq!(conv.key, SpeechAct::Objection);
        assert!(conv.tempo_bpm > 140.0);
    }

    #[test]
    fn test_tension_empty() {
        let conv = Conversation::debate("Empty");
        assert_eq!(conv.tension_at(0), 0.0);
    }

    #[test]
    fn test_tension_consonant() {
        let mut conv = Conversation::debate("Harmonious");
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480); // C4
        conv.speak(0, 1, SpeechAct::Objection, 100, 480); // G4 (P5)
        assert!(conv.tension_at(0) < 0.5);
    }

    #[test]
    fn test_tension_dissonant() {
        let mut conv = Conversation::debate("Tense");
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480); // C4
        conv.speak(0, 1, SpeechAct::Elaboration, 100, 480); // A4
        conv.speak(0, 2, SpeechAct::Command, 100, 480); // E4
        conv.speak(0, 3, SpeechAct::Transition, 100, 480); // B4 (M7 = dissonant!)
        assert!(conv.tension_at(0) > 0.0);
    }

    #[test]
    fn test_avg_tension() {
        let mut conv = Conversation::debate("Tense");
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        conv.speak(0, 1, SpeechAct::Transition, 100, 480);
        assert!(conv.avg_tension() > 0.0);
    }

    #[test]
    fn test_midi_bytes_valid() {
        let mut conv = Conversation::debate("MIDI Test");
        conv.add_agent(CMAgent::new("test", 0, AgentRole::Researcher));
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        let bytes = conv.to_midi_bytes();
        assert!(bytes.starts_with(b"MThd"));
        assert!(bytes.len() > 22);
    }

    #[test]
    fn test_midi_bytes_multi_agent() {
        let mut conv = Conversation::debate("Multi");
        conv.add_agent(CMAgent::new("a", 0, AgentRole::Researcher));
        conv.add_agent(CMAgent::new("b", 1, AgentRole::Critic));
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        conv.speak_with(
            480,
            1,
            SpeechAct::Objection,
            110,
            960,
            &[
                (ConversationCC::Urgency, 127),
                (ConversationCC::Sarcasm, 80),
            ],
        );
        let bytes = conv.to_midi_bytes();
        assert!(bytes.starts_with(b"MThd"));
        assert!(bytes.len() > 40);
    }

    #[test]
    fn test_speak_with_features() {
        let mut conv = Conversation::debate("Features");
        conv.speak_with(
            0,
            0,
            SpeechAct::Objection,
            120,
            480,
            &[
                (ConversationCC::Sarcasm, 90),
                (ConversationCC::Urgency, 127),
            ],
        );
        assert_eq!(conv.events.len(), 1);
        assert_eq!(conv.events[0].cc_values.len(), 2);
    }

    #[test]
    fn test_merge() {
        let mut a = Conversation::debate("A");
        a.add_agent(CMAgent::new("alice", 0, AgentRole::Researcher));
        a.speak(0, 0, SpeechAct::Assertion, 100, 480);

        let mut b = Conversation::debate("B");
        b.add_agent(CMAgent::new("bob", 1, AgentRole::Critic));
        b.speak(480, 1, SpeechAct::Objection, 120, 480);

        let merged = a.merge(&b);
        assert_eq!(merged.events.len(), 2);
        assert_eq!(merged.agents.len(), 2);
    }

    #[test]
    fn test_transpose() {
        let mut conv = Conversation::debate("Shift");
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480); // C4
        let shifted = conv.transpose(2); // up 2 semitones → D4
        assert_eq!(shifted.events[0].speech_act, SpeechAct::Question); // D = Question
    }

    #[test]
    fn test_transpose_silence_unchanged() {
        let mut conv = Conversation::debate("Silent Shift");
        conv.speak(0, 0, SpeechAct::Silence, 0, 480);
        let shifted = conv.transpose(5);
        assert_eq!(shifted.events[0].speech_act, SpeechAct::Silence);
    }

    #[test]
    fn test_analyze() {
        let mut conv = Conversation::debate("Stats");
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        conv.speak(0, 1, SpeechAct::Objection, 120, 480);
        conv.speak(480, 0, SpeechAct::Agreement, 80, 480);

        let analysis = conv.analyze();
        assert!(!analysis.tension_curve.is_empty());
        assert_eq!(analysis.speech_act_histogram[&SpeechAct::Assertion], 1);
        assert_eq!(analysis.speech_act_histogram[&SpeechAct::Objection], 1);
        assert_eq!(analysis.speech_act_histogram[&SpeechAct::Agreement], 1);
        // Dominant key should be one of the used acts
        assert_ne!(analysis.dominant_key, SpeechAct::Silence);
    }

    #[test]
    fn test_analyze_empty() {
        let conv = Conversation::debate("Empty");
        let analysis = conv.analyze();
        assert!(analysis.tension_curve.is_empty());
        assert_eq!(analysis.dominant_key, SpeechAct::Silence);
    }

    #[test]
    fn test_events_sorted() {
        let mut conv = Conversation::debate("Sort");
        conv.speak(480, 0, SpeechAct::Question, 80, 480);
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        conv.speak(240, 0, SpeechAct::Command, 90, 240);

        let sorted: Vec<_> = conv.events_sorted().collect();
        assert_eq!(sorted[0].tick, 0);
        assert_eq!(sorted[1].tick, 240);
        assert_eq!(sorted[2].tick, 480);
    }

    #[test]
    fn test_filter_by_agent() {
        let mut conv = Conversation::debate("Filter");
        conv.add_agent(CMAgent::new("alice", 0, AgentRole::Researcher));
        conv.add_agent(CMAgent::new("bob", 1, AgentRole::Critic));
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        conv.speak(480, 1, SpeechAct::Objection, 120, 960);
        conv.speak(960, 0, SpeechAct::Agreement, 80, 480);

        let ch0 = conv.filter_by_agent(0);
        assert_eq!(ch0.events.len(), 2);
        assert_eq!(ch0.agents.len(), 1);
        assert_eq!(ch0.agents[0].id, "alice");

        let ch1 = conv.filter_by_agent(1);
        assert_eq!(ch1.events.len(), 1);
    }

    #[test]
    fn test_from_midi_roundtrip() {
        let mut conv = Conversation::debate("Round-trip");
        conv.add_agent(CMAgent::new("alice", 0, AgentRole::Researcher));
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);

        let bytes = conv.to_midi_bytes();
        let restored = Conversation::from_midi_bytes(&bytes).unwrap();
        assert_eq!(restored.events.len(), 1);
        assert_eq!(restored.events[0].speech_act, SpeechAct::Assertion);
    }
}
