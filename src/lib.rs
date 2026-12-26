//! # cmidi-core — Conversational MIDI Protocol
//!
//! **Encode multi-agent discourse as symbolic MIDI events.**
//!
//! CMIDI is a protocol that maps conversational speech acts to musical
//! pitch classes, paralinguistic features to MIDI continuous controllers,
//! and agent identity to channels and instruments. The result is a tensor
//! representation of conversation that is simultaneously human-readable
//! (as music) and machine-parseable (as structured data).
//!
//! This is not a metaphor. It is a dual representation: every valid CMIDI
//! file is a valid MIDI file, and every valid CMIDI conversation carries
//! full semantic information about who said what, how, and when.
//!
//! ## Quick Start
//!
//! ```
//! use cmidi_core::*;
//!
//! // Create a debate session
//! let mut conv = Conversation::debate("Sprint Retro");
//! conv.add_agent(CMAgent::new("alice", 0, AgentRole::Researcher));
//! conv.add_agent(CMAgent::new("bob", 1, AgentRole::Critic));
//!
//! // Agents speak — each speech act maps to a pitch
//! conv.speak(0, 0, SpeechAct::Assertion, 100, 480);       // alice: C4
//! conv.speak(480, 1, SpeechAct::Objection, 120, 960);     // bob:   G4
//! conv.speak(960, 0, SpeechAct::Agreement, 80, 480);      // alice: F4
//!
//! // Analyze the conversation
//! let analysis = conv.analyze();
//! println!("Dominant speech act: {:?}", analysis.dominant_key);
//! println!("Peak tension at tick: {}", analysis.peak_tension_tick);
//!
//! // Export as standard MIDI
//! let midi_bytes = conv.to_midi_bytes();
//! assert!(midi_bytes.starts_with(b"MThd"));
//! ```
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────┐
//! │                     Conversation                        │
//! │  ┌──────────┐  ┌──────────┐  ┌──────────┐             │
//! │  │  Agents   │  │  Events  │  │ FakeBook │             │
//! │  │ (ch 0-15) │  │ (sorted) │  │ (charts) │             │
//! │  └────┬─────┘  └────┬─────┘  └──────────┘             │
//! │       │              │                                  │
//! │  ┌────▼─────┐  ┌────▼──────────────────────┐           │
//! │  │ AgentRole │  │ SpeechAct + CC + Velocity  │          │
//! │  │ (instrument)│ │ (pitch)  (nuance) (conf)  │          │
//! │  └──────────┘  └────────────────────────────┘           │
//! │       │              │                                  │
//! │       ▼              ▼                                  │
//! │  ┌─────────────────────────────────────┐                │
//! │  │        MIDI Bytes (SMF Format 0)    │                │
//! │  │  MThd → MTrk → tempo → program →   │                │
//! │  │  CC → Note On → Note Off → EOT      │                │
//! │  └─────────────────────────────────────┘                │
//! └─────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Module Map
//!
//! | Module | Description |
//! |--------|-------------|
//! | [`speech_act`] | Speech act → pitch class mapping, consonance |
//! | [`cc`] | Paralinguistic features → CC assignments |
//! | [`agent`] | Agent identity, roles, instruments |
//! | [`event`] | Individual CMIDI events with MIDI byte encoding |
//! | [`conversation`] | Session container, tension analysis, merge/transpose/filter |
//! | [`fake_book`] | Conversation chart templates (like jazz fake books) |
//! | [`midi`] | MIDI file serialization and deserialization |
//!
//! ## Speech Act → Note Mapping
//!
//! | Speech Act | Note | Semantics |
//! |------------|------|-----------|
//! | `Assertion` | C | Ground truth, factual claim |
//! | `Question` | D | Inquiry, opening |
//! | `Command` | E | Directive, instruction |
//! | `Agreement` | F | Harmonization, acknowledgment |
//! | `Objection` | G | Dissonance, disagreement |
//! | `Elaboration` | A | Development, extension |
//! | `Transition` | B | Modulation, topic shift |
//! | `Silence` | Rest | Strategic listening |
//!
//! ## CC Mapping
//!
//! | CC# | Name | Semantics |
//! |-----|------|-----------|
//! | 1 | Engagement | 0=disengaged → 127=flow state |
//! | 2 | Sarcasm | Irony depth |
//! | 7 | Salience | Importance weight (volume) |
//! | 10 | Sentiment | 0=objecting → 127=endorsing (pan) |
//! | 11 | Nuance | Subtext depth |
//! | 16 | Expertise | Domain specialization |
//! | 17 | Urgency | Time pressure |
//! | 18 | ReferenceDepth | How deeply sourced |
//! | 19 | Novelty | Originality |
//! | 102 | Tension | Conversational dissonance |
//! | 103 | VoiceLeading | Transition smoothness |
//! | 104 | ConservationRatio | Tensor-MIDI CR |
//!
//! ## Agent Role → Instrument
//!
//! | Role | GM# | Instrument |
//! |------|-----|------------|
//! | Researcher | 68 | Oboe |
//! | Builder | 42 | Cello |
//! | Critic | 56 | Trumpet |
//! | Integrator | 0 | Piano |
//! | Explorer | 65 | Alto Sax |
//! | Conductor | 48 | String Ensemble |
//! | Guardian | 47 | Timpani |
//! | Narrator | 52 | Choir |
//!
//! ## Feature Flags
//!
//! - **`serde`** *(default)* — Enables `Serialize`/`Deserialize` for all public types.
//!
//! ## References
//!
//! - [CMIDI Specification](https://github.com/SuperInstance/cmidi-core)
//! - [MIDI Standard](https://www.midi.org/specifications)

// ═══════════════════════════════════════════════════════════════════════
// Module declarations
// ═══════════════════════════════════════════════════════════════════════

pub mod agent;
pub mod cc;
pub mod conversation;
pub mod event;
pub mod fake_book;
pub mod midi;
pub mod speech_act;

// ═══════════════════════════════════════════════════════════════════════
// Re-exports — flattened API for convenience
// ═══════════════════════════════════════════════════════════════════════

pub use agent::{AgentRole, CMAgent};
pub use cc::ConversationCC;
pub use conversation::{Conversation, ConversationAnalysis, EventIterator, MAX_ANALYSIS_BEATS};
pub use event::CMidiEvent;
pub use fake_book::{FakeBook, FakeBookSection};
pub use midi::{conversation_from_midi, conversation_to_midi, try_conversation_to_midi};
pub use speech_act::SpeechAct;
