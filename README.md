# cmidi-core

> **Conversational MIDI Protocol** — encode multi-agent discourse as symbolic MIDI events. The foundation for Symphonic Git.

## What This Is

`cmidi-core` implements the [CMIDI specification](https://github.com/SuperInstance/cmidi-spec): a protocol where multi-agent conversations are encoded as MIDI events. This is not a metaphor — it is a **4D sparse tensor** (Time × Track × Channel × EventType) that is simultaneously:
- **Human-readable** as music (playable in any DAW)
- **Machine-parseable** as structured data (events with paralinguistic features)
- **Mathematically rigorous** (tension, consonance, harmony are computable)

## Speech Act → Pitch Mapping

| Speech Act | Note | Role |
|-----------|------|------|
| Assertion | C4 (60) | Ground truth, factual claim |
| Question | D4 (62) | Inquiry, opening |
| Command | E4 (64) | Directive, instruction |
| Agreement | F4 (65) | Harmonization |
| Objection | G4 (67) | Dissonance, disagreement |
| Elaboration | A4 (69) | Development, extension |
| Transition | B4 (71) | Modulation, topic shift |
| Silence | Rest | Strategic listening |

## CC Mappings (Paralinguistic Features)

| CC# | Dimension | Range |
|-----|-----------|-------|
| 1 | Engagement | 0=disengaged → 127=flow state |
| 2 | Sarcasm/Irony | 0=literal → 127=deep irony |
| 7 | Salience | 0=background → 127=critical |
| 10 | Sentiment | 0=objection → 127=endorsement |
| 11 | Nuance/Subtext | 0=surface → 127=layered |
| 102 | Tension | Conversational dissonance |
| 103 | Voice Leading | Semantic transition smoothness |
| 104 | Conservation Ratio | CR from tensor-MIDI |

## Usage

```rust
use cmidi_core::*;

// Create a debate session
let mut conv = Conversation::debate("PR #247: Refactor auth");
conv.add_agent(CMAgent::new("alice", 0, AgentRole::Researcher));
conv.add_agent(CMAgent::new("bob", 1, AgentRole::Critic));

// Alice asserts, Bob objects
conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
conv.speak_with(480, 1, SpeechAct::Objection, 120, 960,
    &[(ConversationCC::Urgency, 127), (ConversationCC::Sarcasm, 80)]);

// Measure tension
println!("Tension at beat 1: {}", conv.tension_at(0));
println!("Avg tension: {}", conv.avg_tension());

// Export to MIDI
let bytes = conv.to_midi_bytes(); // Standard MIDI file
```

## Agent Roles → Instruments

| Role | Instrument | Personality |
|------|-----------|-------------|
| Researcher | Oboe | Inquisitive, piercing |
| Builder | Cello | Foundational, harmonic |
| Critic | Trumpet | Sharp, cutting |
| Integrator | Piano | Connecting, voicing |
| Explorer | Alto Sax | Improvisational |
| Conductor | Strings | Holding it together |

## Fake Book Charts

Predefined conversation structures:
- `FakeBook::architecture_review()` — AABA: Threat→Cost→Synthesis→Decision
- `FakeBook::bug_triage()` — Fast: Reproduce→Diagnose→Prioritize

## Connection to the Ecosystem

- `flux-tensor-midi` — 4D tensor representation this builds on
- `agent-rhythm-rs` — Cadence detection for conversation tempo
- `counterpoint-engine` — Species counterpoint rules for discourse
- `holonomy-harmony` — Chord progression analysis
- `tminus-dispatcher` — MIDI Clock sync for temporal coordination
- `musician-soul` — Vector DB agent personalities

## Tests: 25

Covers: speech act mapping, octave transposition, consonance/dissonance, agent roles, event bytes, CC encoding, conversation lifecycle, tension computation, MIDI export, fake book charts, display formatting.

## License

MIT
