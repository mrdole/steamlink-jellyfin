//! "Start from the top" channels: a channel whose `start` is `top` reads the schedule at its own time
//! `v = wall - shift` instead of the wall clock. While it plays the shift is fixed (so cuts, fetch-ahead, rejoins and
//! the guide work unchanged); while nobody watches it, its time stands still at a resume point, kept in
//! `resume.json` beside config.json. A `clock` channel has shift 0 always.
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{json, Value};

use crate::sched::{ChannelDef, Rules, Slot};

/// Less than this far into an episode when leaving = start it over next time.
const RESTART_UNDER_S: f64 = 120.0;
/// Past this share of an episode when leaving = next time starts with the next item.
const DONE_SHARE: f64 = 0.9;
/// A resume in the middle backs up this much, so the last line before leaving is heard again.
const BACK_UP_S: f64 = 5.0;

#[derive(Default)]
struct State {
    /// box-wide default: true = every channel starts from the top unless `modes` says otherwise
    top_default: bool,
    modes: HashMap<u32, bool>,
    /// channel number -> schedule time it resumes at
    points: HashMap<u32, f64>,
    /// the `top` channel playing now and its shift
    playing: Option<(u32, f64)>,
    file: Option<PathBuf>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.lock().unwrap();
    f(g.get_or_insert_with(State::default))
}

/// `channel_start` ("clock"/"top") and `channel_starts` ({"14": "top"}) from config.json; `dir` holds resume.json.
pub fn init(default: &str, per: &Value, dir: Option<PathBuf>) {
    let modes: HashMap<u32, bool> = per.as_object().map(|o| {
        o.iter().filter_map(|(k, v)| Some((k.trim().parse().ok()?, v.as_str()? == "top"))).collect()
    }).unwrap_or_default();
    let file = dir.map(|d| d.join("resume.json"));
    let points = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| parse_points(&t)).unwrap_or_default();
    with(|s| {
        s.top_default = default == "top";
        s.modes = modes;
        s.points = points;
        s.file = file;
    });
}

fn parse_points(text: &str) -> HashMap<u32, f64> {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    v.as_object().map(|o| {
        o.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_f64().filter(|x| x.is_finite())?))).collect()
    }).unwrap_or_default()
}

pub fn is_top(number: u32) -> bool {
    with(|s| *s.modes.get(&number).unwrap_or(&s.top_default))
}

/// Where a `top` channel stands while idle: its saved point, or the top of what the wall clock has on now.
fn point_of(s: &State, number: u32, ch: &ChannelDef, r: &Rules, wall: f64) -> f64 {
    s.points.get(&number).copied().unwrap_or_else(|| {
        crate::sched::now(ch, r, wall as i64).map(|(slot, _)| slot.start as f64).unwrap_or(wall)
    })
}

/// Seconds to subtract from the wall clock to get this channel's time now (0 for a `clock` channel).
pub fn shift(number: u32, ch: &ChannelDef, r: &Rules, wall: f64) -> f64 {
    with(|s| {
        if !*s.modes.get(&number).unwrap_or(&s.top_default) {
            return 0.0;
        }
        match s.playing {
            Some((n, sh)) if n == number => sh,
            _ => (wall - point_of(s, number, ch, r, wall)).max(0.0),
        }
    })
}

/// The channel is tuned: fix its shift for this playback. Returns the shift (0 for a `clock` channel).
pub fn tune(number: u32, ch: &ChannelDef, r: &Rules, wall: f64) -> f64 {
    let sh = shift(number, ch, r, wall);
    with(|s| s.playing = is_top_in(s, number).then_some((number, sh)));
    sh
}

fn is_top_in(s: &State, number: u32) -> bool {
    *s.modes.get(&number).unwrap_or(&s.top_default)
}

/// A `top` channel skips ahead (an item that cannot be opened): its time becomes `v` now, so the next item starts at
/// once instead of after static for the rest of the skipped one. False for a `clock` channel (it waits, as on TV).
pub fn jump_to(number: u32, v: f64, wall: f64) -> bool {
    with(|s| match s.playing {
        Some((n, sh)) if n == number && v > wall - sh => {
            s.playing = Some((n, wall - v));
            true
        }
        _ => false,
    })
}

/// The channel stopped playing: keep where it should resume and write resume.json.
pub fn leave(number: u32, ch: &ChannelDef, r: &Rules, wall: f64) {
    let saved = with(|s| {
        let Some((n, sh)) = s.playing else { return None };
        if n != number {
            return None;
        }
        s.playing = None;
        let v = wall - sh;
        let p = crate::sched::now(ch, r, v as i64).map(|(slot, _)| resume_point(&slot, v)).unwrap_or(v);
        s.points.insert(number, p);
        Some((s.file.clone(), points_json(&s.points)))
    });
    if let Some((Some(f), text)) = saved {
        write_atomic(&f, &text);
    }
}

fn points_json(p: &HashMap<u32, f64>) -> String {
    let mut m = serde_json::Map::new();
    let mut keys: Vec<&u32> = p.keys().collect();
    keys.sort();
    for k in keys {
        m.insert(k.to_string(), json!(p[k].floor()));
    }
    Value::Object(m).to_string()
}

fn write_atomic(f: &PathBuf, text: &str) {
    let tmp = f.with_extension("json.tmp");
    if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, f)) {
        crate::log(&format!("channels: could not write {}: {e}", f.display()));
    }
}

/// Where to pick up next time, having left at channel time `v` inside `slot`.
pub fn resume_point(slot: &Slot, v: f64) -> f64 {
    let (start, item_end) = (slot.start as f64, slot.item_end as f64);
    let into = v - start;
    if into < RESTART_UNDER_S {
        start
    } else if v >= start + DONE_SHARE * (item_end - start) {
        slot.end as f64
    } else {
        (v - BACK_UP_S).max(start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(start: i64, len: i64, gap: i64) -> Slot {
        Slot { start, item_end: start + len, end: start + len + gap, ep: 0, show: 0 }
    }

    #[test]
    fn early_leave_starts_over() {
        assert_eq!(resume_point(&slot(1000, 1320, 480), 1000.0 + 60.0), 1000.0);
    }

    #[test]
    fn middle_leave_backs_up_a_little() {
        assert_eq!(resume_point(&slot(1000, 1320, 480), 1600.0), 1595.0);
    }

    #[test]
    fn nearly_done_or_in_bumpers_goes_to_next_item() {
        let s = slot(1000, 1320, 480);
        assert_eq!(resume_point(&s, 1000.0 + 1300.0), 2800.0);
        assert_eq!(resume_point(&s, 2500.0), 2800.0);
    }

    #[test]
    fn points_round_trip() {
        let mut p = HashMap::new();
        p.insert(14, 1_790_000_123.7);
        p.insert(3, 1_790_000_000.0);
        let back = parse_points(&points_json(&p));
        assert_eq!(back[&14], 1_790_000_123.0);
        assert_eq!(back[&3], 1_790_000_000.0);
        assert!(parse_points("not json").is_empty());
    }

    #[test]
    fn own_clock_stands_still_while_away() {
        use crate::sched::{Ep, Show};
        let epoch = 1_767_225_600 + 6 * 3600;
        let ep = |i: usize| Ep { id: format!("e{i}"), secs: 1320, title: String::new(), episode: String::new(), overview: String::new(), series: String::new() };
        let ch = ChannelDef { number: 7, name: "T".into(), collection_id: "c".into(), shows: vec![Show { id: "s".into(), eps: (0..5).map(ep).collect() }], filler: false };
        let r = Rules { pad: Some(false), break_secs: 0, epoch };
        init("clock", &json!({"7": "top"}), None);
        assert!(is_top(7) && !is_top(8));
        // 10 min into the 2nd episode by the wall clock: tuning starts that episode from the top
        let wall = (epoch + 1320 + 600) as f64;
        assert_eq!(tune(7, &ch, &r, wall), 600.0);
        // watch 15 min, leave: resume 5 s back; an hour later it still waits there
        leave(7, &ch, &r, wall + 900.0);
        let later = wall + 4500.0;
        assert_eq!(later - shift(7, &ch, &r, later), (epoch + 1320 + 900 - 5) as f64);
        assert_eq!(shift(8, &ch, &r, later), 0.0);
    }
}
