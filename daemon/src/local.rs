//! Local-only HTTP interface (127.0.0.1:8097) for the on-TV app (app/): the app never talks to the
//! internet itself, so the Link's old system TLS is not involved and the Jellyfin token stays in this process.
//!
//!   GET /home                      {resume:[..], nextup:[..], channels:[..], libraries:[..]}  (channels = the box's own
//!                                  channels "ch:N" when it has any (chanplay.rs), server Live TV after them only with
//!                                  show_server_live_tv; else the server's Live TV)
//!   GET /guide?hours=N             TV guide, N 1..6 (default 3): {now, channels:[{id, number, name, programs:[{id, name,
//!                                  episode, start, end (epoch s), overview}]}]}, channels by number, empty programs allowed;
//!                                  box channels (ids ch:N) as for /home
//!   GET /items?parent=ID&start=N   children of a library / series / season (60 per page)
//!   GET /search?q=TEXT
//!   GET /image?id=ID&w=300[&type=Primary|Backdrop|Thumb]     JPEG, cached in /mnt/scratch/sljf/cache (ch:N = the
//!                                  channel's collection image)
//!   GET /detail?id=ID              tracks for the play dialog: {audio:[{index,name,lang}], audio_default,
//!                                  subs:[{index,name,lang,text}], sub_default (-1 = off)}
//!   GET /play?id=ID[&from=start][&audio=N][&sub=N]   play (resumes unless from=start; an episode queues the following
//!                                  ones; audio/sub = stream index, sub=-1 off; the rest of the queue keeps the languages)
//!   GET /play?id=ch:N              tune box channel N
//!   GET /control?cmd=pause|unpause|playpause|stop|next|prev|back10|fwd30
//!   GET /key?k=up|down|left|right|select|back|home          inject a navigation key (tests)
//!   GET /events?since=N            long poll (25 s): {seq, keys:[..], playing, paused, title, search,
//!                                  after ("guide" | "home" | "": how playback last ended), channel (last Live TV id | null)}
//!   GET /cache?f=NAME              stream a cached item (NAME or NAME.part while it is still downloading; no Range)
//!   GET /text?q=TEXT               open Search with TEXT typed (tests; other machines use the LAN port below)
//!
//! LAN API (optional, off unless config `lan_allow` lists addresses): port `lan_port` (default 8098), only from those
//! addresses, one request:
//!   GET|POST /text?q=TEXT          same as /text above: e.g. a Home Assistant text box (phone keyboard) via rest_command
use crate::{Api, Cfg, SubPref, is_text_sub, log, pick_audio, pick_sub, streams};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub const PORT: u16 = 8097;
pub const LAN_PORT: u16 = 8098;
pub const CACHE: &str = "/mnt/scratch/sljf/cache";

pub enum Cmd {
    Play { ids: Vec<String>, start: usize, ticks: i64, audio: Option<i64>, lang: Option<String>, sub: Option<i64>, sub_lang: Option<String> },
    Control(String),
    Search(String),
    /// tune box channel N
    Channel(u32),
}

#[derive(Default)]
pub struct State {
    pub seq: u64,
    pub keys: VecDeque<(u64, String)>,
    pub playing: bool,
    pub paused: bool,
    pub title: String,
    /// text to search for (seq it came with, when): from the LAN API or Jellyfin SendString
    pub search: Option<(u64, Instant, String)>,
    /// how the last playback ended, for the app to come back to the right screen: "guide" (Home while watching
    /// Live TV), "home" (Home during a film / episode), "" (anything else); cleared when playback starts
    pub after: String,
    /// the Live TV channel last played (item id)
    pub channel: Option<String>,
}

#[derive(Default)]
pub struct Shared {
    pub st: Mutex<State>,
    pub cv: Condvar,
    lang: Mutex<String>, // audio language for picking tracks (user setting or config audio_lang)
    /// the day's box channels (chanplay.rs loads it)
    pub lineup: Mutex<Option<Arc<crate::engine::Lineup>>>,
}

impl Shared {
    pub fn set_lang(&self, l: &str) {
        *self.lang.lock().unwrap() = l.to_string();
    }
    pub fn lang(&self) -> String {
        self.lang.lock().unwrap().clone()
    }
    /// A navigation key for the app (from Jellyfin GeneralCommands, e.g. a Jellyfin app or Home Assistant's remote, or /key).
    pub fn key(&self, k: &str) {
        let mut s = self.st.lock().unwrap();
        s.seq += 1;
        let seq = s.seq;
        s.keys.push_back((seq, k.to_string()));
        while s.keys.len() > 64 {
            s.keys.pop_front();
        }
        self.cv.notify_all();
    }
    pub fn search(&self, text: &str) {
        let mut s = self.st.lock().unwrap();
        s.seq += 1;
        s.search = Some((s.seq, Instant::now(), text.to_string()));
        self.cv.notify_all();
    }
    /// Playback is about to stop for this reason ("home" | "guide" | ""); see State::after.
    pub fn ended(&self, after: &str) {
        let mut s = self.st.lock().unwrap();
        s.after = after.to_string();
        s.seq += 1;
        self.cv.notify_all();
    }
    pub fn channel(&self, id: &str) {
        let mut s = self.st.lock().unwrap();
        s.channel = Some(id.to_string());
        s.seq += 1;
        self.cv.notify_all();
    }
    pub fn playing(&self, playing: bool, paused: bool, title: &str) {
        let mut s = self.st.lock().unwrap();
        if s.playing != playing || s.paused != paused || s.title != title {
            s.playing = playing;
            s.paused = paused;
            s.title = title.to_string();
            if playing {
                s.search = None; // the app restarted after playback must not search again
                s.after = String::new();
            }
            s.seq += 1;
            self.cv.notify_all();
        }
    }
}

fn query(q: &str, key: &str) -> Option<String> {
    q.split('&').find_map(|kv| kv.strip_prefix(key).and_then(|v| v.strip_prefix('=')).map(String::from))
}

/// Keep only what an id / number / small word can contain, so nothing from the app is pasted raw into a server URL.
fn safe(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(64).collect()
}

fn slim(v: &Value) -> Value {
    let ud = &v["UserData"];
    let kind = v["Type"].as_str().unwrap_or("");
    json!({
        "id": v["Id"], "name": v["Name"], "type": kind, "year": v["ProductionYear"],
        "series": v["SeriesName"], "season": v["ParentIndexNumber"], "episode": v["IndexNumber"],
        "minutes": v["RunTimeTicks"].as_i64().map(|t| t / 600_000_000),
        "folder": v["IsFolder"].as_bool().unwrap_or(false) || matches!(kind, "CollectionFolder" | "Series" | "Season" | "BoxSet" | "Folder"),
        "played": ud["Played"].as_bool().unwrap_or(false),
        "pct": ud["PlayedPercentage"].as_f64().unwrap_or(0.0).round(),
        "resume": ud["PlaybackPositionTicks"].as_i64().unwrap_or(0) > 0,
        "unplayed": ud["UnplayedItemCount"],
        "number": v["ChannelNumber"].as_str().or(v["Number"].as_str()),
        "program": v["CurrentProgram"]["Name"],
        "overview": v["Overview"].as_str().map(|s| s.chars().take(400).collect::<String>()),
        // episodes carry a 16:9 still; in rows of mixed things the series poster reads better
        "poster": if kind == "Episode" { v["SeriesId"].clone() } else { v["Id"].clone() },
    })
}

fn list(api: &Api, path: &str) -> Value {
    match api.get(path) {
        Ok(v) => {
            let items = if v.is_array() { v } else { v["Items"].clone() };
            Value::Array(items.as_array().map(|a| a.iter().map(slim).collect()).unwrap_or_default())
        }
        Err(e) => {
            log(&format!("local: {e}"));
            json!([])
        }
    }
}

const FIELDS: &str = "Fields=Overview&EnableImageTypes=Primary&ImageTypeLimit=1";

/// The server's Live TV guide for the next `hours`; Err when the server does not answer.
fn server_guide(api: &Api, uid: &str, now: i64, hours: i64) -> Result<Value, ()> {
    let channels = api.get(&format!("/LiveTv/Channels?UserId={uid}&EnableImageTypes=Primary&ImageTypeLimit=1")).map_err(|_| ())?;
    // a failed programme query still gives the channel list (the app shows "No information")
    let programs = api.get(&format!(
        "/LiveTv/Programs?UserId={uid}&MinEndDate={}&MaxStartDate={}&SortBy=StartDate&Fields=Overview&EnableImageTypes=None&Limit=2000",
        crate::guide::iso_utc(now), crate::guide::iso_utc(now + hours * 3600)
    )).unwrap_or_else(|e| { log(&format!("local: {e}")); json!({"Items": []}) });
    let returned = programs["Items"].as_array().map(|a| a.len()).unwrap_or(0);
    if let Some(total) = programs["TotalRecordCount"].as_u64().filter(|t| *t > returned as u64) {
        log(&format!("guide: programmes truncated ({returned} of {total})"));
    }
    Ok(crate::guide::guide_json(&channels, &programs, now))
}

fn route(cfg: &Cfg, api: &Api, tx: &Sender<Cmd>, sh: &Shared, path: &str, q: &str) -> (u16, &'static str, Vec<u8>) {
    let uid = &cfg.user_id;
    let ok = |v: Value| (200, "application/json", v.to_string().into_bytes());
    let now = crate::chanplay::now_f() as i64; // wall clock (+ the test-only channel clock offset)
    // the box's own channels replace the server's Live TV when there are any
    let lineup = sh.lineup.lock().unwrap().clone().filter(|l| !l.snap.channels.is_empty());
    let live_tv = || list(api, &format!("/LiveTv/Channels?UserId={uid}&AddCurrentProgram=true&EnableImageTypes=Primary&ImageTypeLimit=1"));
    let box_channel = || query(q, "id").as_deref().and_then(crate::engine::parse_channel_id)
        .and_then(|n| lineup.as_ref()?.snap.channels.iter().find(|c| c.number == n).map(|c| (n, c.collection_id.clone())));
    match path {
        // no libraries = no server: say so (the app shows it and tries again) rather than an empty home screen
        "/home" if api.get(&format!("/Users/{uid}/Views")).is_err() => (502, "text/plain", b"jellyfin not answering".to_vec()),
        "/home" => ok(json!({
            "resume": list(api, &format!("/Users/{uid}/Items/Resume?Limit=12&MediaTypes=Video&{FIELDS}")),
            "nextup": list(api, &format!("/Shows/NextUp?UserId={uid}&Limit=12&{FIELDS}")),
            "channels": match &lineup {
                Some(l) => {
                    let mut v = crate::engine::home_channels(&l.snap, &l.rules, now, &|ch| crate::topmode::shift(ch.number, ch, &l.rules, now as f64) as i64);
                    if cfg.show_server_live_tv {
                        if let (Some(a), Some(b)) = (v.as_array_mut(), live_tv().as_array()) {
                            a.extend(b.iter().cloned());
                        }
                    }
                    v
                }
                None => live_tv(),
            },
            "libraries": list(api, &format!("/Users/{uid}/Views")),
        })),
        "/guide" => {
            let hours = query(q, "hours").and_then(|s| s.parse::<i64>().ok()).unwrap_or(3).clamp(1, 6);
            let Some(l) = &lineup else {
                return match server_guide(api, uid, now, hours) {
                    Ok(g) => ok(g),
                    Err(()) => (502, "text/plain", b"jellyfin not answering".to_vec()),
                };
            };
            let mut g = crate::engine::guide_json(&l.snap, &l.rules, now, now + hours * 3600, now, &|ch| crate::topmode::shift(ch.number, ch, &l.rules, now as f64) as i64);
            if cfg.show_server_live_tv {
                if let (Ok(sg), Some(a)) = (server_guide(api, uid, now, hours), g["channels"].as_array_mut()) {
                    a.extend(sg["channels"].as_array().cloned().unwrap_or_default());
                }
            }
            ok(g)
        }
        "/items" => {
            let parent = safe(&query(q, "parent").unwrap_or_default());
            let start = safe(&query(q, "start").unwrap_or_default());
            ok(list(api, &format!(
                "/Users/{uid}/Items?ParentId={parent}&SortBy=ParentIndexNumber,IndexNumber,SortName&StartIndex={}&Limit=60&{FIELDS}",
                if start.is_empty() { "0" } else { &start }
            )))
        }
        "/search" => {
            // the app sends it percent-encoded; pass only characters that are safe inside a query value
            let term: String = query(q, "q").unwrap_or_default().chars()
                .filter(|c| c.is_ascii_alphanumeric() || "%+-._~".contains(*c)).take(120).collect();
            // shows and movies first: a title search otherwise fills up with episodes that share a word
            let find = |types: &str, n: u32| list(api, &format!(
                "/Users/{uid}/Items?SearchTerm={term}&Recursive=true&IncludeItemTypes={types}&Limit={n}&{FIELDS}"
            ));
            let mut all = find("Series,Movie", 20).as_array().cloned().unwrap_or_default();
            // an episode match shows as its series (OK opens seasons -> episodes), not as a loose episode
            let mut more: Vec<String> = Vec::new();
            for e in find("Episode", 30).as_array().cloned().unwrap_or_default() {
                let sid = e["poster"].as_str().map(safe).unwrap_or_default();
                if !sid.is_empty() && !more.contains(&sid) && !all.iter().any(|a| a["id"].as_str() == Some(sid.as_str())) {
                    more.push(sid);
                }
            }
            if !more.is_empty() {
                all.extend(list(api, &format!("/Users/{uid}/Items?Ids={}&{FIELDS}", more.join(",")))
                    .as_array().cloned().unwrap_or_default());
            }
            ok(Value::Array(all))
        }
        "/image" => {
            let id = match box_channel() {
                Some((_, collection)) => safe(&collection),
                None => safe(&query(q, "id").unwrap_or_default()),
            };
            let w = safe(&query(q, "w").unwrap_or_default()).parse::<u32>().unwrap_or(300).clamp(80, 1280);
            let kind = match query(q, "type").as_deref() { Some("Backdrop") => "Backdrop", Some("Thumb") => "Thumb", _ => "Primary" };
            let file = format!("{CACHE}/{id}-{kind}-{w}.jpg");
            if let Ok(b) = std::fs::read(&file) {
                return (200, "image/jpeg", b);
            }
            match api.get_bytes(&format!("/Items/{id}/Images/{kind}?maxWidth={w}&quality=80&format=Jpg")) {
                Ok(b) => {
                    let _ = std::fs::create_dir_all(CACHE);
                    let _ = std::fs::write(&file, &b);
                    (200, "image/jpeg", b)
                }
                Err(_) => (404, "text/plain", b"no image".to_vec()),
            }
        }
        "/detail" => {
            let id = safe(&query(q, "id").unwrap_or_default());
            let item = match api.get(&format!("/Users/{uid}/Items/{id}")) {
                Ok(v) => v,
                Err(e) => return (502, "text/plain", e.into_bytes()),
            };
            let track = |s: &Value| {
                // "English - Dolby Digital+ - 5.1 - Default - Original": the flags say nothing on this screen
                let name = s["DisplayTitle"].as_str().unwrap_or("?").split(" - ")
                    .filter(|p| !matches!(*p, "Default" | "Original" | "External")).collect::<Vec<_>>().join(" - ");
                json!({"index": s["Index"], "name": name, "lang": s["Language"]})
            };
            let audio: Vec<Value> = streams(&item, "Audio").iter().map(track).collect();
            let subs: Vec<Value> = streams(&item, "Subtitle").iter().map(|s| {
                let mut t = track(s);
                t["text"] = json!(is_text_sub(s));
                t
            }).collect();
            ok(json!({"audio": audio, "audio_default": pick_audio(&item, None, &sh.lang()),
                      "subs": subs, "sub_default": pick_sub(&item, None, &SubPref::Default).unwrap_or(-1)}))
        }
        "/play" if query(q, "id").as_deref().and_then(crate::engine::parse_channel_id).is_some() => match box_channel() {
            Some((n, _)) => {
                let _ = tx.send(Cmd::Channel(n));
                ok(json!({"ok": true}))
            }
            None => (404, "text/plain", b"no such channel".to_vec()),
        },
        "/play" => {
            let id = safe(&query(q, "id").unwrap_or_default());
            let item = match api.get(&format!("/Users/{uid}/Items/{id}")) {
                Ok(v) => v,
                Err(e) => return (502, "text/plain", e.into_bytes()),
            };
            let ticks = if query(q, "from").as_deref() == Some("start") { 0 } else { item["UserData"]["PlaybackPositionTicks"].as_i64().unwrap_or(0) };
            let mut ids = vec![id.clone()];
            let mut start = 0;
            if item["Type"] == "TvChannel" {
                // the queue is the channel list, so next / previous on the remote change channel
                if let Ok(v) = api.get(&format!("/LiveTv/Channels?UserId={uid}")) {
                    let all: Vec<String> = v["Items"].as_array().map(|a| a.iter().filter_map(|x| x["Id"].as_str().map(String::from)).collect()).unwrap_or_default();
                    if let Some(i) = all.iter().position(|x| *x == id) {
                        ids = all;
                        start = i;
                    }
                }
            }
            if item["Type"] == "Episode" {
                if let Some(series) = item["SeriesId"].as_str() {
                    if let Ok(v) = api.get(&format!("/Shows/{series}/Episodes?UserId={uid}&StartItemId={id}&Limit=30")) {
                        let rest: Vec<String> = v["Items"].as_array().map(|a| a.iter().filter_map(|x| x["Id"].as_str().map(String::from)).collect()).unwrap_or_default();
                        if rest.first() == Some(&id) {
                            ids = rest;
                        }
                    }
                }
            }
            let audio = query(q, "audio").and_then(|s| s.parse::<i64>().ok());
            let lang = audio.and_then(|a| streams(&item, "Audio").into_iter().find(|s| s["Index"].as_i64() == Some(a)))
                .and_then(|s| s["Language"].as_str().map(String::from)).filter(|l| l != "und");
            let sub = query(q, "sub").and_then(|s| s.parse::<i64>().ok());
            let sub_lang = sub.and_then(|i| streams(&item, "Subtitle").into_iter().find(|s| s["Index"].as_i64() == Some(i)))
                .and_then(|s| s["Language"].as_str().map(String::from));
            let _ = tx.send(Cmd::Play { ids, start, ticks, audio, lang, sub, sub_lang });
            ok(json!({"ok": true}))
        }
        "/control" => {
            let _ = tx.send(Cmd::Control(safe(&query(q, "cmd").unwrap_or_default())));
            ok(json!({"ok": true}))
        }
        "/text" => {
            let _ = tx.send(Cmd::Search(search_text(&query(q, "q").unwrap_or_default())));
            ok(json!({"ok": true}))
        }
        "/key" => {
            sh.key(&safe(&query(q, "k").unwrap_or_default()));
            ok(json!({"ok": true}))
        }
        "/events" => {
            let since = query(q, "since").and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
            let until = Instant::now() + Duration::from_secs(25);
            let mut s = sh.st.lock().unwrap();
            while s.seq <= since && Instant::now() < until {
                s = sh.cv.wait_timeout(s, Duration::from_secs(1)).unwrap().0;
            }
            ok(events_json(&s, since))
        }
        _ => (404, "text/plain", b"not found".to_vec()),
    }
}

/// The /events body for a client that has seen up to `since`.
fn events_json(s: &State, since: u64) -> Value {
    // a client that is ahead of us (the daemon restarted) starts over
    let since = if since > s.seq { 0 } else { since };
    let keys: Vec<&str> = s.keys.iter().filter(|(n, _)| *n > since).map(|(_, k)| k.as_str()).collect();
    // a fresh app (since 0) takes a search only from the last 30 s: it was started for it
    let search = s.search.as_ref().filter(|(n, t, _)| *n > since && (since > 0 || t.elapsed() < Duration::from_secs(30)))
        .map(|(_, _, txt)| txt.clone());
    json!({"seq": s.seq, "keys": keys, "playing": s.playing, "paused": s.paused, "title": s.title, "search": search,
           "after": s.after, "channel": s.channel})
}

/// Percent-decoded query value as search text: printable characters only, at most 60.
pub fn search_text(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                    Ok(c) => { out.push(c); i += 2; }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string()
}

/// The LAN port: only /text, only from `lan_allow`.
fn lan_handle(cfg: &Cfg, tx: &Sender<Cmd>, mut conn: TcpStream) {
    let peer = conn.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
    let mut line = String::new();
    {
        let mut r = BufReader::new(&conn);
        if r.read_line(&mut line).is_err() {
            return;
        }
        let mut h = String::new();
        while r.read_line(&mut h).map(|n| n > 2).unwrap_or(false) {
            h.clear();
        }
    }
    let target = line.split_whitespace().nth(1).unwrap_or("/");
    let (path, q) = target.split_once('?').unwrap_or((target, ""));
    let (code, body) = if !cfg.lan_allow.iter().any(|a| *a == peer) {
        log(&format!("lan: refused {peer}"));
        (403, "not allowed")
    } else if path == "/text" {
        let _ = tx.send(Cmd::Search(search_text(&query(q, "q").unwrap_or_default())));
        (200, "{\"ok\":true}")
    } else {
        (404, "not found")
    };
    let _ = conn.write_all(format!("HTTP/1.1 {code} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        if code == 200 { "OK" } else { "Error" }, body.len()).as_bytes());
}

pub fn lan_start(cfg: &'static Cfg, tx: Sender<Cmd>) {
    std::thread::spawn(move || {
        let listener = loop {
            match TcpListener::bind(("0.0.0.0", cfg.lan_port)) {
                Ok(l) => break l,
                Err(e) => {
                    log(&format!("lan: cannot listen on {}: {e}", cfg.lan_port));
                    std::thread::sleep(Duration::from_secs(10));
                }
            }
        };
        log(&format!("lan: /text on :{} for {}", cfg.lan_port, cfg.lan_allow.join(" ")));
        for conn in listener.incoming().flatten() {
            let tx = tx.clone();
            std::thread::spawn(move || lan_handle(cfg, &tx, conn));
        }
    });
}

fn handle(cfg: &Cfg, api: &Api, tx: &Sender<Cmd>, sh: &Shared, mut conn: TcpStream) {
    let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
    let mut line = String::new();
    {
        let mut r = BufReader::new(&conn);
        if r.read_line(&mut line).is_err() {
            return;
        }
        let mut h = String::new(); // drain the headers
        while r.read_line(&mut h).map(|n| n > 2).unwrap_or(false) {
            h.clear();
        }
    }
    let target = line.split_whitespace().nth(1).unwrap_or("/");
    let (path, q) = target.split_once('?').unwrap_or((target, ""));
    if path == "/cache" {
        // streamed (no Content-Length): the body grows while the fetcher downloads; local port only
        let name = query(q, "f").unwrap_or_default();
        // the player stops reading for minutes while the next item waits for its cut (its FIFO is
        // full); a short write timeout would close the socket and end the cached item early. A killed
        // player closes the socket, so write_all fails anyway.
        let _ = conn.set_write_timeout(Some(Duration::from_secs(15 * 60)));
        let r = match crate::fetch::cache_dir() {
            Some(dir) => crate::fetch::serve(&dir, &name, &|n| crate::fetch::state_of(n), &mut conn),
            None => Err(404),
        };
        if let Err(code) = r {
            let _ = conn.write_all(format!("HTTP/1.1 {code} Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes());
        }
        return;
    }
    let (code, ctype, body) = route(cfg, api, tx, sh, path, q);
    let head = format!(
        "HTTP/1.1 {code} {}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: {}\r\nConnection: close\r\n\r\n",
        if code == 200 { "OK" } else { "Error" },
        body.len(),
        if ctype == "image/jpeg" { "max-age=86400" } else { "no-store" }
    );
    let _ = conn.write_all(head.as_bytes());
    let _ = conn.write_all(&body);
}

pub fn start(cfg: &'static Cfg, tx: Sender<Cmd>, sh: Arc<Shared>) {
    let api = Api::new(cfg);
    std::thread::spawn(move || {
        let listener = loop {
            match TcpListener::bind(("127.0.0.1", PORT)) {
                Ok(l) => break l,
                Err(e) => {
                    log(&format!("local: cannot listen on {PORT}: {e}"));
                    std::thread::sleep(Duration::from_secs(10));
                }
            }
        };
        log(&format!("local interface on 127.0.0.1:{PORT}"));
        for conn in listener.incoming().flatten() {
            let (api, tx, sh) = (api.clone(), tx.clone(), sh.clone());
            std::thread::spawn(move || handle(cfg, &api, &tx, &sh, conn));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_after_and_channel() {
        let s = State { after: "guide".into(), channel: Some("abc".into()), ..Default::default() };
        let j = events_json(&s, 0);
        assert_eq!(j["after"], "guide");
        assert_eq!(j["channel"], "abc");
        let sh = Shared::default();
        sh.ended("home");
        assert_eq!(sh.st.lock().unwrap().after, "home");
        sh.playing(true, false, "x");
        assert_eq!(sh.st.lock().unwrap().after, "");
    }
}
