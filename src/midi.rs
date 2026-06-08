//! MIDI byte-level encoding and decoding utilities.
//!
//! This module handles the low-level serialization of CMIDI conversations
//! into standard MIDI file bytes (SMF Format 0) and the reverse — parsing
//! raw MIDI bytes back into a [`Conversation`].
//!
//! ## MIDI File Structure (Format 0, single track)
//!
//! ```text
//! ┌─────────────────────────────────────────────────────┐
//! │ MThd chunk (6 bytes)                                │
//! │   format=0, tracks=1, division=ticks_per_beat       │
//! ├─────────────────────────────────────────────────────┤
//! │ MTrk chunk                                          │
//! │   Tempo meta-event (0xFF 0x51 0x03)                 │
//! │   Program Change per agent                          │
//! │   Events (CC + Note On / delta / Note Off)          │
//! │   End-of-track meta-event (0xFF 0x2F 0x00)         │
//! └─────────────────────────────────────────────────────┘
//! ```

use crate::agent::{AgentRole, CMAgent};
use crate::conversation::Conversation;
use crate::event::CMidiEvent;
use crate::speech_act::SpeechAct;

// ═══════════════════════════════════════════════════════════════════════
// Variable-length quantity encoding (MIDI standard)
// ═══════════════════════════════════════════════════════════════════════

/// Encode a 28-bit value as a MIDI variable-length quantity.
///
/// Each byte carries 7 bits of data; the MSB is a continuation flag
/// (1 = more bytes follow, 0 = final byte).
pub fn write_var_len(buf: &mut Vec<u8>, value: u32) {
    if value == 0 {
        buf.push(0);
        return;
    }
    let mut v = value;
    let mut bytes = vec![];
    // Grab the lowest 7 bits first (they'll be at the end).
    bytes.push((v & 0x7F) as u8);
    v >>= 7;
    while v > 0 {
        // Set continuation bit on all but the last group.
        bytes.push(((v & 0x7F) | 0x80) as u8);
        v >>= 7;
    }
    // Reverse so the MSB group comes first.
    bytes.reverse();
    buf.extend_from_slice(&bytes);
}

/// Decode a MIDI variable-length quantity from the byte stream.
///
/// Returns `(decoded_value, bytes_consumed)`.
fn read_var_len(data: &[u8]) -> Option<(u32, usize)> {
    let mut value: u32 = 0;
    let mut i = 0;
    loop {
        if i >= data.len() {
            return None;
        }
        let byte = data[i];
        value = (value << 7) | (byte & 0x7F) as u32;
        i += 1;
        if byte & 0x80 == 0 {
            break;
        }
    }
    Some((value, i))
}

// ═══════════════════════════════════════════════════════════════════════
// Conversation → MIDI bytes
// ═══════════════════════════════════════════════════════════════════════

/// Export a conversation as raw MIDI bytes (SMF Format 0, single track).
///
/// This is the primary serialization pathway. The output is a valid
/// Standard MIDI File that any MIDI player can render.
///
/// # Example
///
/// ```
/// use cmidi_core::*;
///
/// let mut conv = Conversation::debate("Test");
/// conv.add_agent(CMAgent::new("alice", 0, AgentRole::Researcher));
/// conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
///
/// let bytes = conv.to_midi_bytes();
/// assert!(bytes.starts_with(b"MThd"));
/// ```
pub fn conversation_to_midi(conv: &Conversation) -> Vec<u8> {
    let mut bytes = vec![];

    // ── Header chunk: MThd ──────────────────────────────────────
    bytes.extend_from_slice(b"MThd");
    bytes.extend_from_slice(&[0, 0, 0, 6]); // header length is always 6
    bytes.extend_from_slice(&[0, 0]); // format 0 (single track)
    bytes.extend_from_slice(&[0, 1]); // 1 track
    bytes.extend_from_slice(&(conv.ticks_per_beat as u16).to_be_bytes());

    // ── Track chunk: MTrk ──────────────────────────────────────
    let mut track_data = vec![];

    // Tempo meta-event: FF 51 03 + 3-byte microseconds-per-beat
    track_data.push(0x00); // delta time = 0
    track_data.extend_from_slice(&[0xFF, 0x51, 0x03]);
    let micros_per_beat = (60_000_000.0 / conv.tempo_bpm) as u32;
    track_data.push((micros_per_beat >> 16) as u8);
    track_data.push((micros_per_beat >> 8) as u8);
    track_data.push(micros_per_beat as u8);

    // Program Change events for each agent
    for agent in &conv.agents {
        track_data.push(0x00); // delta = 0
        track_data.extend_from_slice(&[0xC0 | (agent.channel & 0x0F), agent.instrument()]);
    }

    // Sort events by tick for correct delta-time ordering
    let mut sorted = conv.events.clone();
    sorted.sort_by_key(|e| e.tick);

    // Write each event: CC values → Note On → duration delta → Note Off
    let mut last_tick = 0u32;
    for event in &sorted {
        let delta = event.tick.saturating_sub(last_tick);
        write_var_len(&mut track_data, delta);

        // CC messages precede the note they modify
        for cc_bytes in event.cc_bytes() {
            track_data.extend_from_slice(&cc_bytes);
        }

        // Note On
        track_data.extend_from_slice(&event.note_on_bytes());

        // Duration delta before Note Off
        write_var_len(&mut track_data, event.duration);
        track_data.extend_from_slice(&event.note_off_bytes());

        last_tick = event.tick + event.duration;
    }

    // End-of-track meta-event
    track_data.push(0x00);
    track_data.extend_from_slice(&[0xFF, 0x2F, 0x00]);

    // Track header
    bytes.extend_from_slice(b"MTrk");
    bytes.extend_from_slice(&(track_data.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&track_data);

    bytes
}

// ═══════════════════════════════════════════════════════════════════════
// MIDI bytes → Conversation (reverse parsing)
// ═══════════════════════════════════════════════════════════════════════

/// Parse raw MIDI bytes (SMF Format 0) back into a [`Conversation`].
///
/// This is a best-effort reverse mapping. Only events whose pitch class
/// maps to a known [`SpeechAct`] are retained; all others are silently
/// ignored.
///
/// # Errors
///
/// Returns a human-readable error string if the bytes are not a valid
/// SMF Format 0 file.
///
/// # Example
///
/// ```
/// use cmidi_core::*;
///
/// let mut conv = Conversation::debate("Round-trip");
/// conv.add_agent(CMAgent::new("alice", 0, AgentRole::Researcher));
/// conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
///
/// let bytes = conv.to_midi_bytes();
/// let restored = Conversation::from_midi_bytes(&bytes).unwrap();
/// assert_eq!(restored.events.len(), 1);
/// assert_eq!(restored.events[0].speech_act, SpeechAct::Assertion);
/// ```
pub fn conversation_from_midi(data: &[u8]) -> Result<Conversation, String> {
    // ── Validate and parse MThd header ──────────────────────────
    if data.len() < 14 {
        return Err("data too short for MIDI header".into());
    }
    if &data[0..4] != b"MThd" {
        return Err("missing MThd header".into());
    }
    let header_len = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;
    if header_len != 6 {
        return Err(format!("unexpected header length: {}", header_len));
    }
    // format and tracks
    let _format = u16::from_be_bytes([data[8], data[9]]);
    let _tracks = u16::from_be_bytes([data[10], data[11]]);
    let ticks_per_beat = u16::from_be_bytes([data[12], data[13]]) as u32;

    let mut conv = Conversation::new("Imported", 120.0, SpeechAct::Assertion);
    conv.ticks_per_beat = ticks_per_beat;

    // ── Parse MTrk chunk ────────────────────────────────────────
    let track_offset = 8 + header_len;
    if data.len() < track_offset + 8 {
        return Err("missing MTrk chunk".into());
    }
    if &data[track_offset..track_offset + 4] != b"MTrk" {
        return Err("missing MTrk chunk".into());
    }
    let track_len = u32::from_be_bytes([
        data[track_offset + 4],
        data[track_offset + 5],
        data[track_offset + 6],
        data[track_offset + 7],
    ]) as usize;
    let track_start = track_offset + 8;
    let track_data = &data[track_start..track_start + track_len];

    // Walk the track byte by byte
    let mut pos = 0usize;
    let mut abs_tick = 0u32;
    // Track pending note-ons so we can compute duration on note-off
    // Key: (channel, note) → (tick, velocity)
    let mut pending: std::collections::HashMap<(u8, u8), (u32, u8)> =
        std::collections::HashMap::new();

    while pos < track_data.len() {
        // Read delta time
        let (delta, consumed) = read_var_len(&track_data[pos..]).ok_or("invalid var-len")?;
        pos += consumed;
        abs_tick += delta;

        let status = track_data[pos];

        // Meta-event
        if status == 0xFF {
            let meta_type = track_data[pos + 1];
            let (meta_len, lc) = read_var_len(&track_data[pos + 2..]).ok_or("invalid meta len")?;
            if meta_type == 0x51 {
                // Tempo: 3 bytes big-endian microseconds per beat
                let body_start = pos + 2 + lc;
                if meta_len == 3 && body_start + 3 <= track_data.len() {
                    let micros = u32::from_be_bytes([
                        0,
                        track_data[body_start],
                        track_data[body_start + 1],
                        track_data[body_start + 2],
                    ]);
                    conv.tempo_bpm = 60_000_000.0 / micros as f64;
                }
            }
            pos += 2 + lc + meta_len as usize;
            continue;
        }

        // Running status: if MSB is 0, reuse previous status byte
        // (For simplicity, we assume fresh status bytes in CMIDI output.)
        let event_type = status & 0xF0;
        let channel = status & 0x0F;

        match event_type {
            // Program Change: 0xC0–0xCF
            0xC0 => {
                let program = track_data[pos + 1];
                // Try to match to an AgentRole
                let role = match program {
                    68 => AgentRole::Researcher,
                    42 => AgentRole::Builder,
                    56 => AgentRole::Critic,
                    0 => AgentRole::Integrator,
                    65 => AgentRole::Explorer,
                    48 => AgentRole::Conductor,
                    47 => AgentRole::Guardian,
                    52 => AgentRole::Narrator,
                    _ => AgentRole::Integrator, // fallback
                };
                let agent = CMAgent::new(&format!("agent-{}", channel), channel, role);
                conv.agents.push(agent);
                pos += 2;
            }
            // Note On: 0x90–0x9F (velocity 0 = note off)
            0x90 => {
                let note = track_data[pos + 1];
                let velocity = track_data[pos + 2];
                if velocity == 0 {
                    // Velocity 0 is equivalent to Note Off
                    if let Some((start_tick, _vel)) = pending.remove(&(channel, note)) {
                        let pitch_class = note % 12;
                        if let Some(act) = SpeechAct::from_pitch_class(pitch_class) {
                            let event = CMidiEvent::new(
                                start_tick,
                                channel,
                                act,
                                _vel,
                                abs_tick - start_tick,
                            );
                            conv.events.push(event);
                        }
                    }
                } else {
                    pending.insert((channel, note), (abs_tick, velocity));
                }
                pos += 3;
            }
            // Note Off: 0x80–0x8F
            0x80 => {
                let note = track_data[pos + 1];
                let _velocity = track_data[pos + 2]; // usually 0
                if let Some((start_tick, vel)) = pending.remove(&(channel, note)) {
                    let pitch_class = note % 12;
                    if let Some(act) = SpeechAct::from_pitch_class(pitch_class) {
                        let event = CMidiEvent::new(
                            start_tick,
                            channel,
                            act,
                            vel,
                            abs_tick - start_tick,
                        );
                        conv.events.push(event);
                    }
                }
                pos += 3;
            }
            // CC: 0xB0–0xBF
            0xB0 => {
                let _cc_num = track_data[pos + 1];
                let _cc_val = track_data[pos + 2];
                // Attach to the most recent pending note on this channel, if any.
                // This is a heuristic — CMIDI writes CC before Note On.
                pos += 3;
            }
            // Anything else: skip (sys-ex, etc.)
            _ => {
                pos += 1;
            }
        }
    }

    Ok(conv)
}

// ═══════════════════════════════════════════════════════════════════════
// Tests
// ═══════════════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_write_var_len_zero() {
        let mut buf = vec![];
        write_var_len(&mut buf, 0);
        assert_eq!(buf, vec![0]);
    }

    #[test]
    fn test_write_var_len_small() {
        let mut buf = vec![];
        write_var_len(&mut buf, 127);
        assert_eq!(buf, vec![127]);
    }

    #[test]
    fn test_write_var_len_two_bytes() {
        let mut buf = vec![];
        write_var_len(&mut buf, 128);
        // 128 = 0x80 → 0x81 0x00
        assert_eq!(buf, vec![0x81, 0x00]);
    }

    #[test]
    fn test_read_var_len_roundtrip() {
        for &val in &[0, 1, 127, 128, 255, 480, 16383, 65535] {
            let mut buf = vec![];
            write_var_len(&mut buf, val);
            let (decoded, consumed) = read_var_len(&buf).unwrap();
            assert_eq!(decoded, val);
            assert_eq!(consumed, buf.len());
        }
    }

    #[test]
    fn test_from_midi_roundtrip() {
        let mut conv = Conversation::debate("Round-trip");
        conv.add_agent(CMAgent::new("alice", 0, AgentRole::Researcher));
        conv.add_agent(CMAgent::new("bob", 1, AgentRole::Critic));
        conv.speak(0, 0, SpeechAct::Assertion, 100, 480);
        conv.speak(480, 1, SpeechAct::Objection, 120, 960);

        let bytes = conv.to_midi_bytes();
        let restored = Conversation::from_midi_bytes(&bytes).unwrap();

        assert_eq!(restored.events.len(), 2);
        assert_eq!(restored.events[0].speech_act, SpeechAct::Assertion);
        assert_eq!(restored.events[1].speech_act, SpeechAct::Objection);
        // Duration should survive the round-trip
        assert_eq!(restored.events[0].duration, 480);
        assert_eq!(restored.events[1].duration, 960);
    }

    #[test]
    fn test_from_midi_invalid() {
        assert!(Conversation::from_midi_bytes(&[]).is_err());
        assert!(Conversation::from_midi_bytes(b"NOPE").is_err());
    }
}
