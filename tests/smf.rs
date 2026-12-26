//! The output is checked with a small SMF reader written from the format's
//! rules, sharing no code with the writer.
use cmidi_core::*;

/// Division, then the absolute time and bytes of each event.
type Parsed = (u16, Vec<(u64, Vec<u8>)>);

/// Absolute time and bytes of each channel or meta event of a format 0 file.
fn parse(d: &[u8]) -> Result<Parsed, String> {
    fn take<'a>(d: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
        if d.len() < n {
            return Err("cut short".into());
        }
        let (a, b) = d.split_at(n);
        *d = b;
        Ok(a)
    }
    fn number(d: &mut &[u8]) -> Result<u32, String> {
        let mut v = 0;
        for _ in 0..4 {
            let b = take(d, 1)?[0];
            v = v * 128 + u32::from(b % 128);
            if b < 128 {
                return Ok(v);
            }
        }
        Err("number longer than four bytes".into())
    }
    let mut d = d;
    if take(&mut d, 12)? != [77, 84, 104, 100, 0, 0, 0, 6, 0, 0, 0, 1] {
        return Err("not a one-track format 0 header".into());
    }
    let division = u16::from_be_bytes(take(&mut d, 2)?.try_into().unwrap());
    if division == 0 || division >= 0x8000 {
        return Err("bad division".into());
    }
    if take(&mut d, 4)? != b"MTrk" {
        return Err("no track".into());
    }
    let len = u32::from_be_bytes(take(&mut d, 4)?.try_into().unwrap());
    if len as usize != d.len() {
        return Err("track length".into());
    }
    let (mut time, mut events) = (0u64, Vec::new());
    let mut held = [[0i32; 128]; 16];
    loop {
        time += u64::from(number(&mut d)?);
        let status = take(&mut d, 1)?[0];
        let mut event = vec![status];
        if status == 0xFF {
            event.push(take(&mut d, 1)?[0]);
            let n = number(&mut d)?;
            event.extend_from_slice(take(&mut d, n as usize)?);
            let end = event[1] == 0x2F;
            events.push((time, event));
            if end {
                break;
            }
            continue;
        }
        let n = match status >> 4 {
            0x8 | 0x9 | 0xB => 2,
            0xC => 1,
            _ => return Err(format!("unexpected status {status:#x}")),
        };
        let data = take(&mut d, n)?;
        if data.iter().any(|&b| b > 127) {
            return Err("data byte above 127".into());
        }
        event.extend_from_slice(data);
        let (ch, note) = ((status & 15) as usize, data[0] as usize);
        match status >> 4 {
            0x9 if data[1] > 0 => held[ch][note] += 1,
            0x8 | 0x9 => held[ch][note] -= 1,
            _ => {}
        }
        if matches!(status >> 4, 0x8 | 0x9) && !(0..=1).contains(&held[ch][note]) {
            return Err("note on and off do not alternate".into());
        }
        events.push((time, event));
    }
    if !d.is_empty() || held.iter().flatten().any(|&h| h != 0) {
        return Err("data after the end, or a note left on".into());
    }
    Ok((division, events))
}

fn rnd(seed: &mut u64, n: u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed % n
}
const CCS: [ConversationCC; 3] = [
    ConversationCC::Urgency,
    ConversationCC::Sarcasm,
    ConversationCC::ConservationRatio,
];
type Row = (u32, u8, u8, u8, u32, Vec<(u8, u8)>);
fn rows(c: &Conversation) -> Vec<Row> {
    let mut v: Vec<Row> = c
        .events
        .iter()
        .map(|e| {
            let cc = e.cc_values.iter().map(|(c, v)| (c.cc_number(), *v));
            (
                e.tick,
                e.agent_channel,
                e.speech_act.note(),
                e.velocity,
                e.duration,
                cc.collect(),
            )
        })
        .collect();
    v.sort();
    v
}
/// Slow check of whether two sounding notes of one channel and pitch overlap.
fn overlaps(c: &Conversation) -> bool {
    let e = &c.events;
    (0..e.len()).any(|i| {
        (0..e.len()).any(|j| {
            let (a, b) = (&e[i], &e[j]);
            i != j
                && a.agent_channel == b.agent_channel
                && a.speech_act == b.speech_act
                && a.tick <= b.tick
                && u64::from(b.tick) < u64::from(a.tick) + u64::from(a.duration)
        })
    })
}

#[test]
fn random_conversations_export_validly_and_load_back() {
    let mut seed = 0x6a09_e667_f3bc_c908u64;
    let acts = SpeechAct::all();
    let mut exact = 0;
    for case in 0..3000 {
        let mut c = Conversation::debate("r");
        let far = if case % 5 == 0 { u32::MAX } else { 2000 };
        for _ in 0..rnd(&mut seed, 8) {
            let features: Vec<_> = (0..rnd(&mut seed, 3))
                .map(|i| (CCS[i as usize], rnd(&mut seed, 128) as u8))
                .collect();
            c.speak_with(
                rnd(&mut seed, u64::from(far)) as u32,
                rnd(&mut seed, 2) as u8,
                acts[rnd(&mut seed, 3) as usize],
                1 + rnd(&mut seed, 127) as u8,
                rnd(&mut seed, u64::from(far) / 2) as u32,
                &features,
            );
        }
        let (_, events) = parse(&c.to_midi_bytes()).unwrap_or_else(|e| panic!("{case}: {e}"));
        let starts = events.iter().filter(|(_, e)| e[0] >> 4 == 9).count();
        assert_eq!(starts, c.events.len(), "case {case}");
        match c.try_to_midi_bytes() {
            Ok(bytes) => {
                assert!(!overlaps(&c), "case {case}");
                let back = Conversation::from_midi_bytes(&bytes).unwrap();
                assert_eq!(rows(&back), rows(&c), "case {case}");
                exact += 1;
            }
            Err(e) => assert!(overlaps(&c), "case {case}: {e}"),
        }
    }
    assert!(exact > 1000);
}

#[test]
fn values_midi_cannot_hold_still_give_a_valid_file() {
    let mut c = Conversation::new("x", 0.0, SpeechAct::Assertion);
    c.ticks_per_beat = 0;
    c.add_agent(CMAgent::new("a", 200, AgentRole::Critic));
    c.speak_with(
        u32::MAX,
        99,
        SpeechAct::Question,
        0,
        u32::MAX,
        &[(CCS[0], 255)],
    );
    c.speak(0, 0, SpeechAct::Silence, 0, 10);
    parse(&c.to_midi_bytes()).unwrap();
    assert!(c.try_to_midi_bytes().is_err());
    for bpm in [f64::NAN, -1.0, f64::INFINITY, 1e-30, 1e30] {
        c.tempo_bpm = bpm;
        parse(&c.to_midi_bytes()).unwrap();
    }
}

#[test]
fn damaged_input_is_an_error_not_a_panic() {
    let mut c = Conversation::debate("d");
    c.add_agent(CMAgent::new("a", 0, AgentRole::Critic));
    c.speak_with(0, 0, SpeechAct::Question, 9, 480, &[(CCS[0], 1)]);
    let good = c.to_midi_bytes();
    for n in 0..good.len() {
        assert!(Conversation::from_midi_bytes(&good[..n]).is_err(), "{n}");
    }
    let mut seed = 0x1f83_d9ab_fb41_bd6bu64;
    for _ in 0..50_000 {
        let mut bad = good.clone();
        for _ in 0..1 + rnd(&mut seed, 3) {
            let i = rnd(&mut seed, bad.len() as u64) as usize;
            bad[i] = rnd(&mut seed, 256) as u8;
        }
        if let Ok(back) = Conversation::from_midi_bytes(&bad) {
            back.analyze();
            back.avg_tension();
        }
    }
}

#[test]
fn a_file_from_0_2_0_with_controllers_loads() {
    let c =
        Conversation::from_midi_bytes(include_bytes!("data/v0.2.0-with-controllers.mid")).unwrap();
    assert_eq!(
        rows(&c),
        [
            (0, 0, 60, 100, 480, vec![(17, 127), (102, 5)]),
            (720, 1, 67, 90, 60, vec![(1, 40)]),
        ]
    );
}

#[test]
fn extreme_conversations_can_be_analysed() {
    let mut c = Conversation::debate("big");
    c.speak(u32::MAX, 0, SpeechAct::Question, 9, u32::MAX);
    c.ticks_per_beat = 0;
    assert!(c.analyze().tension_curve.len() <= MAX_ANALYSIS_BEATS);
    c.avg_tension();
    c.tension_at(u32::MAX - 1);
    SpeechAct::Question.note_in_octave(255);
}
