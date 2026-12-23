//! Property tests: rt/src/control.rs against the Agda oracle (build/Main). Run via `make spec-check`.
//! Skipped (pass) unless OPENHORN_ORACLE is set; OPENHORN_REQUIRE_ORACLE=1 makes a missing oracle a failure.
use proptest::prelude::*;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use openhorn_rt::control::*;

struct Oracle {
    _child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

static ORACLE: Mutex<Option<Oracle>> = Mutex::new(None);

fn ask(line: &str) -> Option<serde_json::Value> {
    let path = match std::env::var("OPENHORN_ORACLE") {
        Ok(p) => p,
        Err(_) => {
            assert!(std::env::var("OPENHORN_REQUIRE_ORACLE").is_err(), "OPENHORN_ORACLE not set");
            return None;
        }
    };
    let mut g = ORACLE.lock().unwrap();
    if g.is_none() {
        let mut child = Command::new(&path).env_remove("LD_LIBRARY_PATH").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("start oracle");
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        *g = Some(Oracle { _child: child, stdin, stdout });
    }
    let o = g.as_mut().unwrap();
    writeln!(o.stdin, "{line}").unwrap();
    o.stdin.flush().unwrap();
    let mut out = String::new();
    o.stdout.read_line(&mut out).unwrap();
    let v: serde_json::Value = serde_json::from_str(&out).expect("oracle JSON");
    assert!(v.get("error").is_none(), "oracle rejected {line:?}: {out}");
    Some(v)
}

fn event_json(e: Event) -> serde_json::Value {
    use serde_json::json;
    match e {
        Event::NoteOn { key, vel } => json!({"ev":"on","key":key,"vel":vel}),
        Event::NoteOff { key } => json!({"ev":"off","key":key}),
        Event::Breath(v) => json!({"ev":"breath","v":v}),
        Event::Bend(v) => json!({"ev":"bend","v":v}),
        Event::Ignored => json!({"ev":"ignored"}),
    }
}

#[test]
fn vocabulary_handshake() {
    if let Some(v) = ask("ops") {
        let mut spec: Vec<String> = v["ops"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).filter(|x| x.starts_with("wx.")).collect();
        let mut ours: Vec<String> = OPS.iter().map(|s| s.to_string()).collect();
        spec.sort();
        ours.sort();
        assert_eq!(spec, ours, "vocabulary drifted between spec/Oracle.agda and rt/src/control.rs");
    }
}

/// The kinds by name, in the oracle's order; each kind's number is its place in that list.
#[test]
fn kinds_match() {
    if let Some(v) = ask("wx.kinds") {
        let spec: Vec<String> = v["kinds"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        assert_eq!(spec, KINDS.iter().map(|k| k.1.to_string()).collect::<Vec<_>>());
    }
    for (i, (k, name)) in KINDS.iter().enumerate() {
        assert_eq!(k.code(), i);
        assert_eq!(serde_json::to_value(k).unwrap(), serde_json::json!(name), "a horn file names the kind as the spec does");
    }
}

#[test]
fn default_air_matches() {
    if let Some(v) = ask("wx.air") { assert_eq!(v["v"].as_i64().unwrap(), DEFAULT_AIR); }
    assert!(!air_valid(-1));
}

#[test]
fn default_end_matches() {
    if let Some(v) = ask("wx.end") { assert_eq!(v["v"].as_i64().unwrap(), DEFAULT_END); }
    assert!(!end_valid(-1));
}

#[test]
fn default_reed_span_matches() {
    if let Some(v) = ask("wx.reed") { assert_eq!(v["v"].as_u64().unwrap() as usize, DEFAULT_REED_SPAN); }
}

#[test]
fn default_pitch_matches() {
    if let Some(v) = ask("wx.pitch") { assert_eq!(v["v"].as_i64().unwrap(), DEFAULT_PITCH); }
    assert!(pitch_valid(-24) && !pitch_valid(-25));
}

#[test]
fn default_listen_matches() {
    if let Some(v) = ask("wx.listen") { assert_eq!(v["v"].as_i64().unwrap(), DEFAULT_LISTEN); }
    assert!(!listen_valid(-1));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn place_matches(k in 0usize..KINDS.len(), n in 0u8..128, h in 0usize..=20) {
        let kind = KINDS[k].0;
        if let Some(v) = ask(&format!("wx.place {k} {n} {h}")) {
            let p = place(kind, n, top_note(kind, h));
            prop_assert_eq!(v["note"].as_u64().unwrap(), p.on_horn as u64);
            prop_assert_eq!(v["oct"].as_i64().unwrap(), p.oct as i64);
            prop_assert_eq!(v["down"].as_u64().unwrap(), p.down as u64);
            prop_assert_eq!(v["up"].as_u64().unwrap(), p.up as u64);
        }
    }

    #[test]
    fn holes_matches(k in 0usize..KINDS.len(), n in 0u8..128) {
        if let Some(v) = ask(&format!("wx.holes {k} {n}")) { prop_assert_eq!(v["v"].as_u64().unwrap(), holes(KINDS[k].0, n) as u64); }
    }

    #[test]
    fn half_matches(k in 0usize..KINDS.len(), n in 0u8..128) {
        if let Some(v) = ask(&format!("wx.half {k} {n}")) { prop_assert_eq!(v["v"].as_bool().unwrap(), half(KINDS[k].0, n)); }
    }

    #[test]
    fn lip_matches(k in 0usize..KINDS.len(), n in 0u8..128) {
        if let Some(v) = ask(&format!("wx.lip {k} {n}")) { prop_assert_eq!(v["v"].as_u64().unwrap(), lip_up(KINDS[k].0, n) as u64); }
    }

    #[test]
    fn slide_matches(k in 0usize..KINDS.len(), n in 0u8..128) {
        if let Some(v) = ask(&format!("wx.slide {k} {n}")) { prop_assert_eq!(v["v"].as_u64().unwrap(), slide(KINDS[k].0, n) as u64); }
    }

    #[test]
    fn chart_matches(k in 0usize..KINDS.len(), n in 0u8..128) {
        if let Some(v) = ask(&format!("wx.chart {k} {n}")) {
            let (c, h) = chart(KINDS[k].0, n).unwrap_or((0, 0));
            prop_assert_eq!((v["closed"].as_u64().unwrap(), v["half"].as_u64().unwrap()), (c as u64, h as u64));
        }
    }

    #[test]
    fn keyed_matches(k in 0usize..KINDS.len(), n in 0u8..128) {
        if let Some(v) = ask(&format!("wx.chart {k} {n} 1")) { prop_assert_eq!(v["closed"].as_u64().unwrap(), keyed(KINDS[k].0, n) as u64); }
    }

    #[test]
    fn overtone_matches(k in 0usize..KINDS.len(), n in 0u8..128) {
        if let Some(v) = ask(&format!("wx.overtone {k} {n}")) {
            prop_assert_eq!((v["k"].as_u64().unwrap(), v["stopped"].as_bool().unwrap(), v["scaled"].as_bool().unwrap()), (overtone(KINDS[k].0, n) as u64, stopped(KINDS[k].0, n), scaled(KINDS[k].0)));
        }
    }

    #[test]
    fn blown_matches(h in 0u32..40, b in 0u32..200) {
        if let Some(v) = ask(&format!("wx.overtone {h} {b} 0")) { prop_assert_eq!((v["blown"].as_u64().unwrap(), v["between"].as_bool().unwrap()), (blown(h, b) as u64, between(b))); }
    }

    #[test]
    fn vent_matches(k in 0usize..KINDS.len(), n in 0u8..128) {
        if let Some(v) = ask(&format!("wx.vent {k} {n}")) { prop_assert_eq!(v["v"].as_bool().unwrap(), vent(KINDS[k].0, n)); }
    }

    #[test]
    fn decode_matches(s in 128u8..=255, a in 0u8..128, b in 0u8..128) {
        if let Some(v) = ask(&format!("wx.midi {s} {a} {b}")) { prop_assert_eq!(v, event_json(decode(s, a, b))); }
    }

    #[test]
    fn decode_from_matches(f in 0usize..4, s in 128u8..=255, a in 0u8..128, b in 0u8..128) {
        if let Some(v) = ask(&format!("wx.midi {s} {a} {b} {f}")) { prop_assert_eq!(v, event_json(decode_from(BreathFrom::ALL[f], s, a, b))); }
    }

    #[test]
    fn horn_matches(k in 0usize..KINDS.len(), cells in 0usize..40, table in 0usize..3, off in 0usize..3, nh in 0usize..23, start in 0usize..60, gaps in proptest::collection::vec(0usize..4, 23), vents in proptest::collection::vec(0usize..45, 0..5)) {
        // holes mostly descending from `start` (a gap of 0 repeats a place); tables: none, right, or off by `off`
        let mut holes = Vec::new(); let mut p = start as i64;
        for g in gaps.iter().take(nh) { holes.push(p.max(0) as usize); p -= *g as i64; }
        let (rp, rh) = match table { 0 => (0, 0), 1 => (cells + 1, cells), _ => (cells + off, cells) };
        let line = format!("wx.horn {k} {cells} {rp} {rh} {} {} {}", holes.len(), holes.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "), vents.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "));
        if let Some(v) = ask(line.trim_end()) { prop_assert_eq!(v["v"].as_bool().unwrap(), horn_valid(KINDS[k].0, cells, rp, rh, &holes, &vents), "{}", line); }
    }

    #[test]
    fn air_matches(t in 0i64..700) {
        if let Some(v) = ask(&format!("wx.air {t}")) { prop_assert_eq!(v["v"].as_bool().unwrap(), air_valid(t)); }
    }

    #[test]
    fn end_matches(e in 0i64..1300) {
        if let Some(v) = ask(&format!("wx.end {e}")) { prop_assert_eq!(v["v"].as_bool().unwrap(), end_valid(e)); }
    }

    #[test]
    fn vent_of_matches(k in 0usize..KINDS.len(), n in 40u8..100, vs in proptest::collection::vec(60u8..90, 0..10)) {
        let line = format!("wx.ventof {k} {n} {}", vs.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" "));
        if let Some(v) = ask(line.trim_end()) { prop_assert_eq!(v["v"].as_u64().map(|i| i as usize), vent_of(KINDS[k].0, &vs, n)); }
    }

    #[test]
    fn reed_span_matches(c in 0usize..400, s in 0usize..400) {
        if let Some(v) = ask(&format!("wx.reed {c} {s}")) { prop_assert_eq!(v["v"].as_bool().unwrap(), reed_span_valid(c, s)); }
    }

    #[test]
    fn pitch_matches(p in -60i64..60) {
        if let Some(v) = ask(&format!("wx.pitch {}", p.abs())) { prop_assert_eq!(v["v"].as_bool().unwrap(), pitch_valid(p)); }
    }

    #[test]
    fn listen_matches(d in 0i64..400) {
        if let Some(v) = ask(&format!("wx.listen {d}")) { prop_assert_eq!(v["v"].as_bool().unwrap(), listen_valid(d)); }
    }

    #[test]
    fn fingered_matches(msgs in proptest::collection::vec((prop_oneof![Just(0x90u8), Just(0x80u8), Just(0xB0u8), Just(0xE0u8), 128u8..=255], 0u8..128, 0u8..128), 0..12)) {
        let line = msgs.iter().map(|(s, a, b)| format!("{s} {a} {b}")).collect::<Vec<_>>().join(" ");
        if let Some(v) = ask(format!("wx.fingered {line}").trim_end()) {
            let ours = msgs.iter().fold(None, |st, (s, a, b)| fingered(st, decode(*s, *a, *b)));
            prop_assert_eq!(v["v"].as_u64().map(|x| x as u8), ours);
        }
    }

    #[test]
    fn string_place_matches(b in 0usize..4, n in 0u8..128) {
        if let Some(v) = ask(&format!("wx.string {b} {n}")) {
            let p = string_place(BOWED[b].0, n);
            prop_assert_eq!((v["note"].as_u64().unwrap(), v["string"].as_u64().unwrap(), v["stop"].as_u64().unwrap(), v["above"].as_i64().unwrap() - v["below"].as_i64().unwrap()), (p.note as u64, p.string as u64, p.stop as u64, p.scale as i64));
        }
    }

    #[test]
    fn strings_file_matches(b in 0usize..4, own in proptest::bool::ANY, opens in proptest::collection::vec(20u8..90, 0..6)) {
        let opens = if own { BOWED[b].0.tuning().to_vec() } else { opens };
        let line = format!("wx.bowed {b} {}", opens.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "));
        if let Some(v) = ask(&line) { prop_assert_eq!(v["v"].as_bool().unwrap(), strings_valid(BOWED[b].0, &opens)); }
    }
}

/// The bowed instruments by name, in the oracle's order.
#[test]
fn bowed_match() {
    if let Some(v) = ask("wx.bowed") {
        let spec: Vec<String> = v["bowed"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        assert_eq!(spec, BOWED.iter().map(|k| k.1.to_string()).collect::<Vec<_>>());
    }
    for (i, (k, name)) in BOWED.iter().enumerate() {
        assert_eq!(k.code(), i);
        assert_eq!(serde_json::to_value(k).unwrap(), serde_json::json!(name));
    }
}
