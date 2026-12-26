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

use std::collections::{HashMap, VecDeque};

use crate::agent::{AgentRole, CMAgent};
use crate::cc::ConversationCC;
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

/// The largest delta time a Standard MIDI File can hold (four bytes).
const MAX_DELTA: u32 = 0x0FFF_FFFF;
/// Used when the tempo is not a positive number (120 BPM).
const DEFAULT_MICROS_PER_BEAT: u32 = 500_000;

/// An event's channel, note, start and end, as written to the file.
struct Note {
    channel: u8,
    note: u8,
    start: u64,
    end: u64,
    velocity: u8,
    ccs: Vec<[u8; 3]>,
}

/// Export a conversation as raw MIDI bytes (SMF Format 0, single track).
///
/// The output is always a valid Standard MIDI File. What MIDI cannot hold is
/// adjusted: channels are taken modulo 16, velocities are kept in 1–127,
/// controller values are cut to 127, and a note is cut short where the same
/// speech act by the same channel starts again. Silence writes nothing.
/// Use [`try_conversation_to_midi`] to get an error instead.
///
/// Stored: events, tempo (to the microsecond per beat), resolution, and each
/// agent's channel and role. Not stored: title, key, time signature, agent
/// ids and confidence. Serialize with serde to keep everything.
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
    let mut notes: Vec<Note> = conv
        .events
        .iter()
        .filter(|e| e.speech_act != SpeechAct::Silence)
        .map(|e| Note {
            channel: e.agent_channel & 0x0F,
            note: e.speech_act.note(),
            start: u64::from(e.tick),
            end: u64::from(e.tick) + u64::from(e.duration),
            velocity: e.velocity.clamp(1, 127),
            ccs: e
                .cc_bytes()
                .iter()
                .map(|&[status, cc, value]| [status, cc, value.min(127)])
                .collect(),
        })
        .collect();
    // By start time; at one time, zero-length notes first. Stable otherwise.
    notes.sort_by_key(|n| (n.start, n.end > n.start));

    // One sounding note per channel and pitch: cut the earlier one short.
    let mut latest: HashMap<(u8, u8), usize> = HashMap::new();
    for i in 0..notes.len() {
        let (key, start) = ((notes[i].channel, notes[i].note), notes[i].start);
        if let Some(j) = latest.insert(key, i) {
            notes[j].end = notes[j].end.min(start);
        }
    }

    // (time, is a start, order, bytes): at one time, ends come before starts.
    let mut messages: Vec<(u64, bool, usize, Vec<[u8; 3]>)> = Vec::new();
    for (i, n) in notes.into_iter().enumerate() {
        let mut on = n.ccs;
        on.push([0x90 | n.channel, n.note, n.velocity]);
        let off = [0x80 | n.channel, n.note, 0];
        if n.end > n.start {
            messages.push((n.start, true, i, on));
            messages.push((n.end, false, i, vec![off]));
        } else {
            on.push(off);
            messages.push((n.start, true, i, on));
        }
    }
    messages.sort_by_key(|m| (m.0, m.1, m.2));

    let mut track_data = vec![0x00, 0xFF, 0x51, 0x03];
    let micros = micros_per_beat(conv.tempo_bpm).map_or(DEFAULT_MICROS_PER_BEAT, |m| {
        m.clamp(1.0, 16_777_215.0) as u32
    });
    track_data.extend_from_slice(&micros.to_be_bytes()[1..]);

    // Program Change events for each agent
    for agent in &conv.agents {
        track_data.push(0x00); // delta = 0
        track_data.extend_from_slice(&[0xC0 | (agent.channel & 0x0F), agent.instrument()]);
    }

    let mut now = 0u64;
    for (time, _, _, parts) in messages {
        for part in parts {
            let mut delta = time - now;
            // A longer gap is bridged with empty text events.
            while delta > u64::from(MAX_DELTA) {
                write_var_len(&mut track_data, MAX_DELTA);
                track_data.extend_from_slice(&[0xFF, 0x01, 0x00]);
                delta -= u64::from(MAX_DELTA);
            }
            write_var_len(&mut track_data, delta as u32);
            track_data.extend_from_slice(&part);
            now = time;
        }
    }

    // End-of-track meta-event
    track_data.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);

    let division = conv.ticks_per_beat.clamp(1, 0x7FFF) as u16;
    let mut bytes = b"MThd\x00\x00\x00\x06\x00\x00\x00\x01".to_vec();
    bytes.extend_from_slice(&division.to_be_bytes());
    bytes.extend_from_slice(b"MTrk");
    bytes.extend_from_slice(&(track_data.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&track_data);
    bytes
}

fn micros_per_beat(bpm: f64) -> Option<f64> {
    (bpm.is_finite() && bpm > 0.0).then(|| (60_000_000.0 / bpm).round())
}

/// Like [`conversation_to_midi`], but an error if any event would not load
/// back as it is, or the tempo, resolution or a channel is out of range.
pub fn try_conversation_to_midi(conv: &Conversation) -> Result<Vec<u8>, String> {
    if !micros_per_beat(conv.tempo_bpm).is_some_and(|m| (1.0..=16_777_215.0).contains(&m)) {
        return Err(format!(
            "tempo {} BPM cannot be stored in MIDI",
            conv.tempo_bpm
        ));
    }
    if !(1..=0x7FFF).contains(&conv.ticks_per_beat) {
        return Err("ticks_per_beat must be 1 to 32767".into());
    }
    if conv.agents.iter().any(|a| a.channel > 15) {
        return Err("agent channel above 15".into());
    }
    let mut spans = Vec::new();
    for e in &conv.events {
        if e.speech_act == SpeechAct::Silence {
            return Err("MIDI has no event for Silence".into());
        }
        if e.agent_channel > 15
            || !(1..=127).contains(&e.velocity)
            || e.cc_values.iter().any(|&(_, v)| v > 127)
        {
            return Err(format!(
                "event at tick {}: channel, velocity or controller value out of MIDI range",
                e.tick
            ));
        }
        let (start, length) = (u64::from(e.tick), u64::from(e.duration));
        spans.push((e.agent_channel, e.speech_act.note(), start, start + length));
    }
    spans.sort_unstable();
    if spans
        .windows(2)
        .any(|w| (w[0].0, w[0].1) == (w[1].0, w[1].1) && w[1].2 < w[0].3)
    {
        return Err("the same speech act overlaps itself on one channel".into());
    }
    Ok(conversation_to_midi(conv))
}

// ═══════════════════════════════════════════════════════════════════════
// MIDI bytes → Conversation (reverse parsing)
// ═══════════════════════════════════════════════════════════════════════

/// A bounds-checked reader over the track bytes.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if n > self.0.len() {
            return Err("MIDI data is cut short".into());
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Ok(head)
    }

    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn var_len(&mut self) -> Result<u32, String> {
        let (value, used) = read_var_len(self.0).ok_or("invalid variable-length number")?;
        self.take(used)?;
        Ok(value)
    }
}

fn role_of(program: u8) -> AgentRole {
    match program {
        68 => AgentRole::Researcher,
        42 => AgentRole::Builder,
        56 => AgentRole::Critic,
        65 => AgentRole::Explorer,
        48 => AgentRole::Conductor,
        47 => AgentRole::Guardian,
        52 => AgentRole::Narrator,
        _ => AgentRole::Integrator, // 0 and anything else
    }
}

fn cc_of(number: u8) -> Option<ConversationCC> {
    use ConversationCC::*;
    [
        Engagement,
        Sarcasm,
        Salience,
        Sentiment,
        Nuance,
        Expertise,
        Urgency,
        ReferenceDepth,
        Novelty,
        Tension,
        VoiceLeading,
        ConservationRatio,
    ]
    .into_iter()
    .find(|cc| cc.cc_number() == number)
}

fn add_agent(conv: &mut Conversation, channel: u8, program: u8) {
    conv.agents.push(CMAgent::new(
        &format!("agent-{channel}"),
        channel,
        role_of(program),
    ));
}

fn set_tempo(conv: &mut Conversation, body: &[u8]) -> Result<(), String> {
    let &[a, b, c] = body else {
        return Err("tempo event is not three bytes".into());
    };
    let micros = u32::from_be_bytes([0, a, b, c]);
    if micros == 0 {
        return Err("tempo is zero".into());
    }
    conv.tempo_bpm = 60_000_000.0 / f64::from(micros);
    Ok(())
}

/// Parse raw MIDI bytes (SMF Format 0) back into a [`Conversation`].
///
/// Only notes whose pitch class is a [`SpeechAct`] (the white keys) and the
/// controllers in [`ConversationCC`] are kept, the latter when they come just
/// before a note on the same channel at the same time. Other events are ignored.
///
/// Files written by cmidi-core 0.2.0 or earlier with controller values were not
/// valid MIDI; they are recognised and read.
///
/// # Errors
///
/// Returns a human-readable error string if the bytes are not a valid
/// one-track file, are cut short, or leave a note on.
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
    let mut file = Reader(data);
    if file.take(4)? != b"MThd" {
        return Err("missing MThd header".into());
    }
    let header = file.take(10)?;
    if header[..4] != [0, 0, 0, 6] {
        return Err("unexpected header length".into());
    }
    let tracks = u16::from_be_bytes([header[6], header[7]]);
    if tracks != 1 {
        return Err(format!("expected one track, found {tracks}"));
    }
    let division = u16::from_be_bytes([header[8], header[9]]);
    if division == 0 || division >= 0x8000 {
        return Err("unsupported time division".into());
    }

    let mut conv = Conversation::new("Imported", 120.0, SpeechAct::Assertion);
    conv.ticks_per_beat = u32::from(division);

    // Chunks of other types are skipped, as the format requires.
    let track = loop {
        let kind = file.take(4)?;
        let len = file.take(4)?;
        let len = u32::from_be_bytes([len[0], len[1], len[2], len[3]]) as usize;
        let body = file.take(len)?;
        if kind == b"MTrk" {
            break body;
        }
    };

    if let Some(old) = read_0_2(&conv, track) {
        return Ok(old);
    }
    read_track(&mut conv, track)?;
    Ok(conv)
}

fn read_track(conv: &mut Conversation, track: &[u8]) -> Result<(), String> {
    let mut track = Reader(track);
    let mut time = 0u64;
    let mut running = None;
    // Controllers seen at the current time, waiting for their note, per channel.
    let mut controls: [Vec<(ConversationCC, u8)>; 16] = Default::default();
    // Notes still on: (channel, note) → (order of the note on, event so far)
    let mut pending: HashMap<(u8, u8), VecDeque<(usize, CMidiEvent)>> = HashMap::new();
    let mut done: Vec<(usize, CMidiEvent)> = Vec::new();
    let mut order = 0;

    loop {
        let delta = track.var_len()?;
        if delta > 0 {
            controls.iter_mut().for_each(Vec::clear);
        }
        time = time.saturating_add(u64::from(delta));

        let first = track.byte()?;
        match first {
            0xFF => {
                let kind = track.byte()?;
                let len = track.var_len()? as usize;
                let body = track.take(len)?;
                running = None;
                match kind {
                    0x2F => break,
                    0x51 => set_tempo(conv, body)?,
                    _ => {}
                }
                continue;
            }
            0xF0 | 0xF7 => {
                let len = track.var_len()? as usize;
                track.take(len)?;
                running = None;
                continue;
            }
            0xF1..=0xFE => return Err(format!("unexpected status byte {first:#x}")),
            _ => {}
        }
        // A data byte here means the previous status applies again.
        let (status, mut one) = if first >= 0x80 {
            running = Some(first);
            (first, None)
        } else {
            (running.ok_or("data byte without a status")?, Some(first))
        };
        let channel = status & 0x0F;
        let mut data = || -> Result<u8, String> {
            let b = match one.take() {
                Some(b) => b,
                None => track.byte()?,
            };
            if b > 127 {
                return Err("data byte above 127".into());
            }
            Ok(b)
        };
        let a = data()?;
        if matches!(status & 0xF0, 0xC0 | 0xD0) {
            if status & 0xF0 == 0xC0 {
                add_agent(conv, channel, a);
            }
            continue;
        }
        let b = data()?;
        match status & 0xF0 {
            0x90 if b > 0 => {
                let cc_values = std::mem::take(&mut controls[usize::from(channel)]);
                if let Some(act) = SpeechAct::from_pitch_class(a % 12) {
                    let start = u32::try_from(time).map_err(|_| "note starts too late")?;
                    let mut event = CMidiEvent::new(start, channel, act, b, 0);
                    event.cc_values = cc_values;
                    pending
                        .entry((channel, a))
                        .or_default()
                        .push_back((order, event));
                    order += 1;
                }
            }
            // Note off, or note on with velocity 0
            0x80 | 0x90 => {
                if let Some((n, mut event)) =
                    pending.get_mut(&(channel, a)).and_then(VecDeque::pop_front)
                {
                    event.duration = u32::try_from(time - u64::from(event.tick))
                        .map_err(|_| "note is too long")?;
                    done.push((n, event));
                }
            }
            0xB0 => {
                if let Some(cc) = cc_of(a) {
                    controls[usize::from(channel)].push((cc, b));
                }
            }
            _ => {}
        }
    }

    if pending.values().any(|notes| !notes.is_empty()) {
        return Err("a note is never turned off".into());
    }
    done.sort_by_key(|&(n, _)| n);
    conv.events = done.into_iter().map(|(_, event)| event).collect();
    Ok(())
}

/// Read the layout written up to 0.2.0: for each event, one delta time, the
/// controllers and the note on with no delta between them, the duration and the
/// note off. Silence is two groups of three zero bytes.
///
/// `None` if the track is not exactly that, or if it has no controller or
/// silence, in which case it is ordinary MIDI.
fn read_0_2(header: &Conversation, track: &[u8]) -> Option<Conversation> {
    let mut conv = header.clone();
    let mut track = Reader(track);
    let [0, 0xFF, 0x51, 3, a, b, c] = *track.take(7).ok()? else {
        return None;
    };
    set_tempo(&mut conv, &[a, b, c]).ok()?;
    while let [0, status @ 0xC0..=0xCF, program, ..] = *track.0 {
        add_agent(&mut conv, status & 0x0F, program);
        track.take(3).ok()?;
    }
    let (mut time, mut marked) = (0u64, false);
    while track.0 != [0, 0xFF, 0x2F, 0] {
        time += u64::from(track.var_len().ok()?);
        let mut ccs = Vec::new();
        while let [status @ 0xB0..=0xBF, number, value, ..] = *track.0 {
            ccs.push((status & 0x0F, cc_of(number)?, value));
            track.take(3).ok()?;
        }
        let on = track.take(3).ok()?;
        let duration = track.var_len().ok()?;
        let off = track.take(3).ok()?;
        if on == [0, 0, 0] && off == [0, 0, 0] {
            marked = true;
        } else {
            let channel = on[0] & 0x0F;
            if on[0] & 0xF0 != 0x90 || off != [0x80 | channel, on[1], 0] {
                return None;
            }
            if ccs.iter().any(|&(ch, _, _)| ch != channel) {
                return None;
            }
            marked |= !ccs.is_empty();
            let mut event = CMidiEvent::new(
                u32::try_from(time).ok()?,
                channel,
                SpeechAct::from_pitch_class(on[1] % 12)?,
                on[2],
                duration,
            );
            event.cc_values = ccs.into_iter().map(|(_, cc, v)| (cc, v)).collect();
            conv.events.push(event);
        }
        time += u64::from(duration);
    }
    marked.then_some(conv)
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
