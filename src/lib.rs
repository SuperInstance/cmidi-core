//! # cmidi-core — Conversational MIDI Protocol
//!
//! Encodes multi-agent discourse as symbolic MIDI events.
//! Based on the CMIDI specification: speech acts map to pitch classes,
//! paralinguistic features map to CC values, agent identity = channel.
//!
//! This is not a metaphor. It is a tensor representation of conversation
//! that is simultaneously human-readable (as music) and machine-parseable
//! (as structured data).

use std::fmt;

// ═══════════════════════════════════════════════════
// Speech Acts → Pitch Classes
// ═══════════════════════════════════════════════════

/// Speech act types mapped to pitch classes.
/// Following Loom's CMIDI spec: C=assertion, D=question, etc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeechAct {
    Assertion,   // C — ground truth, factual claim
    Question,    // D — inquiry, opening
    Command,     // E — directive, instruction
    Agreement,   // F — harmonization, acknowledgment
    Objection,   // G — dissonance, disagreement
    Elaboration, // A — development, extension
    Transition,  // B — modulation, topic shift
    Silence,     // Rest — strategic listening
}

impl SpeechAct {
    /// MIDI note number for this speech act (octave 4 = middle).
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

    /// MIDI note in a specific octave (0-8).
    pub fn note_in_octave(&self, octave: u8) -> u8 {
        if *self == Self::Silence { return 0; }
        let base = self.note() % 12;
        (base + octave * 12).min(127)
    }

    /// Interval between two speech acts (in semitones).
    pub fn interval(&self, other: &SpeechAct) -> i8 {
        other.note() as i8 - self.note() as i8
    }

    /// Is this a consonant combination (stable harmony)?
    pub fn is_consonant_with(&self, other: &SpeechAct) -> bool {
        let interval = self.interval(other).abs();
        matches!(interval, 0|3|4|5|7|8|12) // unison, m3, M3, P4, P5, m6, octave
    }

    /// All speech acts (excluding silence).
    pub fn all() -> Vec<SpeechAct> {
        vec![Self::Assertion, Self::Question, Self::Command, Self::Agreement,
             Self::Objection, Self::Elaboration, Self::Transition]
    }
}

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

// ═══════════════════════════════════════════════════
// CC Mappings (Paralinguistic Features)
// ═══════════════════════════════════════════════════

/// Standard CC numbers for conversation dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationCC {
    Engagement = 1,       // Mod wheel: 0=disengaged, 127=flow state
    Sarcasm = 2,          // Breath: irony depth
    Salience = 7,         // Volume: importance weight
    Sentiment = 10,       // Pan: 0=left(objection) → 127=right(endorsement)
    Nuance = 11,          // Expression: subtext depth
    Expertise = 16,       // General Purpose 1: domain specialization
    Urgency = 17,         // General Purpose 2: time pressure
    ReferenceDepth = 18,  // General Purpose 3: how deeply sourced
    Novelty = 19,         // General Purpose 4: how new/original
    Tension = 102,        // Conversational dissonance
    VoiceLeading = 103,   // Semantic transition smoothness
    ConservationRatio = 104, // CR from tensor-MIDI
}

impl ConversationCC {
    pub fn cc_number(&self) -> u8 { *self as u8 }
}

// ═══════════════════════════════════════════════════
// Agent Identity
// ═══════════════════════════════════════════════════

/// Agent personality / role mapped to instrument patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentRole {
    Researcher = 68,   // Oboe — inquisitive, piercing
    Builder = 42,      // Cello — foundational, harmonic
    Critic = 56,       // Trumpet — sharp, cutting
    Integrator = 0,    // Piano — connecting, voicing
    Explorer = 65,     // Alto Sax — improvisational, wandering
    Conductor = 48,    // String Ensemble — holds everything together
    Guardian = 47,     // Timpani — sentinel, boundary
    Narrator = 52,     // Choir — storytelling
}

impl AgentRole {
    pub fn program_number(&self) -> u8 { *self as u8 }
}

/// An agent in a CMIDI conversation.
#[derive(Debug, Clone)]
pub struct CMAgent {
    pub id: String,
    pub channel: u8,       // MIDI channel (0-15)
    pub role: AgentRole,
    pub confidence: u8,    // Default velocity for this agent
}

impl CMAgent {
    pub fn new(id: &str, channel: u8, role: AgentRole) -> Self {
        Self { id: id.into(), channel, role, confidence: 100 }
    }

    /// The agent's "instrument" as GM program number.
    pub fn instrument(&self) -> u8 { self.role.program_number() }
}

// ═══════════════════════════════════════════════════
// CMIDI Events
// ═══════════════════════════════════════════════════

/// A single CMIDI event — a speech act by an agent at a specific time.
#[derive(Debug, Clone)]
pub struct CMidiEvent {
    pub tick: u32,          // MIDI tick position
    pub agent_channel: u8,  // Which agent spoke
    pub speech_act: SpeechAct,
    pub velocity: u8,       // Confidence/emphasis (1-127)
    pub duration: u32,      // In ticks (persistence of the idea)
    pub cc_values: Vec<(ConversationCC, u8)>, // Paralinguistic features
}

impl CMidiEvent {
    pub fn new(tick: u32, channel: u8, act: SpeechAct, velocity: u8, duration: u32) -> Self {
        Self { tick, agent_channel: channel, speech_act: act, velocity, duration, cc_values: vec![] }
    }

    pub fn with_cc(mut self, cc: ConversationCC, value: u8) -> Self {
        self.cc_values.push((cc, value));
        self
    }

    /// Standard MIDI Note On bytes: [0x90+channel, note, velocity]
    pub fn note_on_bytes(&self) -> [u8; 3] {
        if self.speech_act == SpeechAct::Silence { return [0, 0, 0]; }
        [0x90 | (self.agent_channel & 0x0F), self.speech_act.note(), self.velocity]
    }

    /// Standard MIDI Note Off bytes: [0x80+channel, note, 0]
    pub fn note_off_bytes(&self) -> [u8; 3] {
        if self.speech_act == SpeechAct::Silence { return [0, 0, 0]; }
        [0x80 | (self.agent_channel & 0x0F), self.speech_act.note(), 0]
    }

    /// CC bytes: [0xB0+channel, cc_number, value]
    pub fn cc_bytes(&self) -> Vec<[u8; 3]> {
        self.cc_values.iter().map(|(cc, val)| {
            [0xB0 | (self.agent_channel & 0x0F), cc.cc_number(), *val]
        }).collect()
    }
}

// ═══════════════════════════════════════════════════
// Conversation Session (Multi-track CMIDI)
// ═══════════════════════════════════════════════════

/// A CMIDI conversation session with tempo, key, and events.
#[derive(Debug, Clone)]
pub struct Conversation {
    pub title: String,
    pub tempo_bpm: f64,
    pub key: SpeechAct,     // Tonic speech act (C=matter-of-fact, G=adversarial, etc.)
    pub time_signature: (u8, u8), // beats/measure, beat-unit
    pub agents: Vec<CMAgent>,
    pub events: Vec<CMidiEvent>,
    pub ticks_per_beat: u32,
}

impl Conversation {
    pub fn new(title: &str, bpm: f64, key: SpeechAct) -> Self {
        Self {
            title: title.into(), tempo_bpm: bpm, key,
            time_signature: (4, 4),
            agents: vec![], events: vec![],
            ticks_per_beat: 480,
        }
    }

    /// Create a standard debate (4/4, 120 BPM, matter-of-fact key).
    pub fn debate(title: &str) -> Self {
        Self::new(title, 120.0, SpeechAct::Assertion)
    }

    /// Create an exploratory session (7/8, 90 BPM, inquisitive key).
    pub fn exploration(title: &str) -> Self {
        let mut c = Self::new(title, 90.0, SpeechAct::Question);
        c.time_signature = (7, 8);
        c
    }

    /// Create an adversarial session (fast, dissonant key).
    pub fn adversarial(title: &str) -> Self {
        Self::new(title, 160.0, SpeechAct::Objection)
    }

    pub fn add_agent(&mut self, agent: CMAgent) { self.agents.push(agent); }

    pub fn add_event(&mut self, event: CMidiEvent) { self.events.push(event); }

    /// Convenience: speak a speech act at a given tick.
    pub fn speak(&mut self, tick: u32, channel: u8, act: SpeechAct, velocity: u8, duration: u32) {
        self.add_event(CMidiEvent::new(tick, channel, act, velocity, duration));
    }

    /// Speak with paralinguistic features.
    pub fn speak_with(&mut self, tick: u32, channel: u8, act: SpeechAct,
                      velocity: u8, duration: u32, features: &[(ConversationCC, u8)]) {
        let mut event = CMidiEvent::new(tick, channel, act, velocity, duration);
        for (cc, val) in features { event = event.with_cc(*cc, *val); }
        self.add_event(event);
    }

    /// Total duration in ticks.
    pub fn duration_ticks(&self) -> u32 {
        self.events.iter().map(|e| e.tick + e.duration).max().unwrap_or(0)
    }

    /// Duration in seconds.
    pub fn duration_seconds(&self) -> f64 {
        let beats = self.duration_ticks() as f64 / self.ticks_per_beat as f64;
        beats * 60.0 / self.tempo_bpm
    }

    /// Measure harmonic tension at a given tick.
    /// Tension = number of dissonant intervals being played simultaneously.
    pub fn tension_at(&self, tick: u32) -> f64 {
        let active: Vec<&CMidiEvent> = self.events.iter()
            .filter(|e| tick >= e.tick && tick < e.tick + e.duration && e.speech_act != SpeechAct::Silence)
            .collect();
        if active.len() < 2 { return 0.0; }
        let mut dissonant_pairs = 0;
        let mut total_pairs = 0;
        for i in 0..active.len() {
            for j in (i+1)..active.len() {
                total_pairs += 1;
                if !active[i].speech_act.is_consonant_with(&active[j].speech_act) {
                    dissonant_pairs += 1;
                }
            }
        }
        if total_pairs == 0 { return 0.0; }
        dissonant_pairs as f64 / total_pairs as f64
    }

    /// Average tension across the whole conversation.
    pub fn avg_tension(&self) -> f64 {
        if self.events.is_empty() { return 0.0; }
        let dur = self.duration_ticks();
        if dur == 0 { return 0.0; }
        // Sample every beat
        let n_samples = (dur / self.ticks_per_beat).max(1);
        let total: f64 = (0..n_samples).map(|i| {
            self.tension_at(i * self.ticks_per_beat)
        }).sum();
        total / n_samples as f64
    }

    /// Export to raw MIDI bytes (Format 0, single track).
    pub fn to_midi_bytes(&self) -> Vec<u8> {
        let mut bytes = vec![];
        // Header chunk: MThd
        bytes.extend_from_slice(b"MThd");
        bytes.extend_from_slice(&[0, 0, 0, 6]); // header length
        bytes.extend_from_slice(&[0, 0]); // format 0
        bytes.extend_from_slice(&[0, 1]); // 1 track
        bytes.extend_from_slice(&(self.ticks_per_beat as u16).to_be_bytes());
        // Track chunk: MTrk
        let mut track_data = vec![];
        // Tempo meta event
        track_data.push(0x00); // delta time
        track_data.extend_from_slice(&[0xFF, 0x51, 0x03]);
        let micros_per_beat = (60_000_000.0 / self.tempo_bpm) as u32;
        track_data.push((micros_per_beat >> 16) as u8);
        track_data.push((micros_per_beat >> 8) as u8);
        track_data.push(micros_per_beat as u8);
        // Program changes for agents
        for agent in &self.agents {
            track_data.push(0x00);
            track_data.extend_from_slice(&[0xC0 | (agent.channel & 0x0F), agent.instrument()]);
        }
        // Sort events by tick
        let mut sorted = self.events.clone();
        sorted.sort_by_key(|e| e.tick);
        // Write events
        let mut last_tick = 0u32;
        for event in &sorted {
            let delta = event.tick.saturating_sub(last_tick);
            write_var_len(&mut track_data, delta);
            // CC values first
            for cc_bytes in event.cc_bytes() {
                track_data.extend_from_slice(&cc_bytes);
            }
            // Note on
            track_data.extend_from_slice(&event.note_on_bytes());
            // Note off after duration
            write_var_len(&mut track_data, event.duration);
            track_data.extend_from_slice(&event.note_off_bytes());
            last_tick = event.tick + event.duration;
        }
        // End of track
        track_data.push(0x00);
        track_data.extend_from_slice(&[0xFF, 0x2F, 0x00]);
        // Track header
        bytes.extend_from_slice(b"MTrk");
        bytes.extend_from_slice(&(track_data.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&track_data);
        bytes
    }
}

fn write_var_len(buf: &mut Vec<u8>, value: u32) {
    if value == 0 { buf.push(0); return; }
    let mut v = value;
    let mut bytes = vec![];
    bytes.push((v & 0x7F) as u8);
    v >>= 7;
    while v > 0 {
        bytes.push(((v & 0x7F) | 0x80) as u8);
        v >>= 7;
    }
    bytes.reverse();
    buf.extend_from_slice(&bytes);
}

// ═══════════════════════════════════════════════════
// Fake Book Charts
// ═══════════════════════════════════════════════════

/// A fake book chart — the chord progression of a conversation.
#[derive(Debug, Clone)]
pub struct FakeBook {
    pub title: String,
    pub key: SpeechAct,
    pub tempo: f64,
    pub form: Vec<FakeBookSection>,
}

#[derive(Debug, Clone)]
pub struct FakeBookSection {
    pub label: String,
    pub bars: u32,
    pub chord: Vec<SpeechAct>,   // The "chord" — which speech acts are expected
    pub agent_role: Option<AgentRole>,
}

impl FakeBook {
    /// Standard "Architecture Review" fake book (AABA form).
    pub fn architecture_review() -> Self {
        Self {
            title: "Architecture Review".into(),
            key: SpeechAct::Assertion,
            tempo: 100.0,
            form: vec![
                FakeBookSection { label: "Threat Model".into(), bars: 4, chord: vec![SpeechAct::Objection, SpeechAct::Question], agent_role: Some(AgentRole::Guardian) },
                FakeBookSection { label: "Cost Analysis".into(), bars: 4, chord: vec![SpeechAct::Assertion, SpeechAct::Elaboration], agent_role: Some(AgentRole::Builder) },
                FakeBookSection { label: "Synthesis".into(), bars: 8, chord: SpeechAct::all(), agent_role: None },
                FakeBookSection { label: "Decision".into(), bars: 4, chord: vec![SpeechAct::Command, SpeechAct::Agreement], agent_role: Some(AgentRole::Conductor) },
            ],
        }
    }

    /// "Bug Triage" fake book (fast, urgent).
    pub fn bug_triage() -> Self {
        Self {
            title: "Bug Triage".into(),
            key: SpeechAct::Objection,
            tempo: 140.0,
            form: vec![
                FakeBookSection { label: "Reproduce".into(), bars: 2, chord: vec![SpeechAct::Question, SpeechAct::Assertion], agent_role: Some(AgentRole::Researcher) },
                FakeBookSection { label: "Diagnose".into(), bars: 4, chord: vec![SpeechAct::Elaboration], agent_role: Some(AgentRole::Explorer) },
                FakeBookSection { label: "Prioritize".into(), bars: 2, chord: vec![SpeechAct::Command], agent_role: Some(AgentRole::Conductor) },
            ],
        }
    }

    pub fn total_bars(&self) -> u32 { self.form.iter().map(|s| s.bars).sum() }
}

// ═══════════════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_speech_act_notes() {
        assert_eq!(SpeechAct::Assertion.note(), 60); // C4
        assert_eq!(SpeechAct::Objection.note(), 67); // G4
        assert_eq!(SpeechAct::Silence.note(), 0);
    }

    #[test]
    fn test_speech_act_octave() {
        // base = 60 % 12 = 0; octave 5 = 0 + 60 = 60
        assert_eq!(SpeechAct::Assertion.note_in_octave(5), 60); // C5
        // Objection base = 67 % 12 = 7; octave 4 = 7 + 48 = 55
        assert_eq!(SpeechAct::Objection.note_in_octave(4), 55); // G4
    }

    #[test]
    fn test_consonance() {
        // Unison = consonant
        assert!(SpeechAct::Assertion.is_consonant_with(&SpeechAct::Assertion));
        // C-G = perfect fifth = consonant
        assert!(SpeechAct::Assertion.is_consonant_with(&SpeechAct::Objection));
        // C-B = major 7th (11 semitones) = dissonant
        assert!(!SpeechAct::Assertion.is_consonant_with(&SpeechAct::Transition));
    }

    #[test]
    fn test_interval() {
        assert_eq!(SpeechAct::Assertion.interval(&SpeechAct::Objection), 7); // C→G = P5
        assert_eq!(SpeechAct::Objection.interval(&SpeechAct::Assertion), -7);
    }

    #[test]
    fn test_agent_role_instruments() {
        assert_eq!(AgentRole::Researcher.program_number(), 68); // Oboe
        assert_eq!(AgentRole::Builder.program_number(), 42);   // Cello
    }

    #[test]
    fn test_event_note_on_bytes() {
        let event = CMidiEvent::new(0, 0, SpeechAct::Assertion, 100, 480);
        let bytes = event.note_on_bytes();
        assert_eq!(bytes[0], 0x90); // channel 0
        assert_eq!(bytes[1], 60);   // C4
        assert_eq!(bytes[2], 100);  // velocity
    }

    #[test]
    fn test_event_cc_bytes() {
        let event = CMidiEvent::new(0, 1, SpeechAct::Question, 80, 480)
            .with_cc(ConversationCC::Sarcasm, 90)
            .with_cc(ConversationCC::Urgency, 127);
        let cc = event.cc_bytes();
        assert_eq!(cc.len(), 2);
        assert_eq!(cc[0][0], 0xB1); // channel 1
        assert_eq!(cc[0][1], 2);    // Sarcasm CC
        assert_eq!(cc[1][2], 127);  // Urgency value
    }

    #[test]
    fn test_silence_event() {
        let event = CMidiEvent::new(0, 0, SpeechAct::Silence, 0, 480);
        assert_eq!(event.note_on_bytes(), [0, 0, 0]);
    }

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
        assert!((conv.duration_seconds() - 0.5).abs() < 0.01); // 60/120 = 0.5s per beat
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
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);   // C4
        conv.speak(0, 1, SpeechAct::Objection, 100, 480);   // G4 (P5 = consonant)
        assert!(conv.tension_at(0) < 0.5);
    }

    #[test]
    fn test_tension_dissonant() {
        let mut conv = Conversation::debate("Tense");
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);   // C4
        conv.speak(0, 1, SpeechAct::Elaboration, 100, 480);  // A4 (M6 = consonant actually)
        // Let's test with many simultaneous voices for higher tension
        conv.speak(0, 2, SpeechAct::Command, 100, 480);      // E4 (M3 = consonant)
        conv.speak(0, 3, SpeechAct::Transition, 100, 480);   // B4 (M7 = dissonant!)
        assert!(conv.tension_at(0) > 0.0);
    }

    #[test]
    fn test_midi_bytes_valid() {
        let mut conv = Conversation::debate("MIDI Test");
        conv.add_agent(CMAgent::new("test", 0, AgentRole::Researcher));
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        let bytes = conv.to_midi_bytes();
        assert!(bytes.starts_with(b"MThd"));
        assert!(bytes.len() > 22); // header + track header
    }

    #[test]
    fn test_midi_bytes_multi_agent() {
        let mut conv = Conversation::debate("Multi");
        conv.add_agent(CMAgent::new("a", 0, AgentRole::Researcher));
        conv.add_agent(CMAgent::new("b", 1, AgentRole::Critic));
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        conv.speak_with(480, 1, SpeechAct::Objection, 110, 960,
            &[(ConversationCC::Urgency, 127), (ConversationCC::Sarcasm, 80)]);
        let bytes = conv.to_midi_bytes();
        assert!(bytes.starts_with(b"MThd"));
        // Should contain program changes for both agents
        assert!(bytes.len() > 40);
    }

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

    #[test]
    fn test_speak_with_features() {
        let mut conv = Conversation::debate("Features");
        conv.speak_with(0, 0, SpeechAct::Objection, 120, 480,
            &[(ConversationCC::Sarcasm, 90), (ConversationCC::Urgency, 127)]);
        assert_eq!(conv.events.len(), 1);
        assert_eq!(conv.events[0].cc_values.len(), 2);
    }

    #[test]
    fn test_avg_tension() {
        let mut conv = Conversation::debate("Tense");
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        conv.speak(0, 1, SpeechAct::Transition, 100, 480); // B4 (M7 = dissonant)
        assert!(conv.avg_tension() > 0.0);
    }

    #[test]
    fn test_cc_numbers() {
        assert_eq!(ConversationCC::Engagement.cc_number(), 1);
        assert_eq!(ConversationCC::Tension.cc_number(), 102);
        assert_eq!(ConversationCC::VoiceLeading.cc_number(), 103);
    }

    #[test]
    fn test_all_speech_acts() {
        assert_eq!(SpeechAct::all().len(), 7); // excludes Silence
    }

    #[test]
    fn test_display() {
        assert!(SpeechAct::Assertion.to_string().contains("assert"));
        assert!(SpeechAct::Silence.to_string().contains("silence"));
    }
}
