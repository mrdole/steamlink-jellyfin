# Settings on the TV and a setup web page on the Link: design

Status: approved by the owner, 2026-11-22 (questions page with mock-ups; answers below under "Owner's answers"). Scope: the public repo. Builds on
the channel engine (2026-11-21 link-side channels design, release 1a). Nothing here changes playback.

## Why

Today every setting and every channel takes SSH: settings are keys in `/mnt/scratch/sljf/config.json` that sljfd
reads once at start (only `tools/sljf-login` writes the file), and a channel is a `Channel <N> <name>` collection or
playlist made by hand on the Jellyfin server plus a folder of clips on the USB stick. The owner's words: "yeah lets add
settings page, how is the users supposed to setup their own channels? over ssh? config file? can we have a web
interface that can be reached from a comptuer?" The channels design promised "a little TV station" for people with a
Steam Link in a drawer; they will not edit JSON over SSH.

## Goals

1. **Settings on the TV**, driven by the remote: no typing, each change saved at once, no restart. Two places
   (owner): the box's own settings from the home screen, and the Live TV settings inside Live TV, because the channel
   engine is meant to run on other computers too (mpv backend, channels design stage 5).
2. **A setup web page served by the Link** (sljfd, no new service) that a browser on the home network opens: **every
   setting that decides how shows play** (owner: "all the settins for actually playing the show"), including the
   network ones (IP allow list, ports), plus **making channels**: shows from Jellyfin, bumpers from the USB stick, number and name, a preview of
   the lineup.
3. **Safe on a public project**: off until turned on from the TV, a pairing code, nothing secret ever sent to the
   browser.
4. **Fits the Link**: one 1 GHz core, ~100 MB free RAM; no framework, no extra process, no build step on the box.

## Non-goals

- Signing in to Jellyfin from the web page in the first cut (sljf-login stays the way to pair the Link with a server;
  stage 5).
- Reaching the page from outside the home network, HTTPS, user accounts.
- Editing channels on the TV (no text entry; the TV lists them read only).
- Changing objects on the Jellyfin server the Link did not make.

## How it works today (what this touches)

- `daemon/src/main.rs` `Cfg::load` (:172) reads `config.json` once; `volume` and `static_volume` reach the player at
  start (`SLJF_VOLUME` env, :664). A Jellyfin remote / Home Assistant volume change goes through `set_volume`
  (:1324) to the running player's stdin (`volume N`) and is forgotten at restart.
- `daemon/src/local.rs`: a hand-rolled HTTP/1.1 server (std `TcpListener`, a thread per connection, `Connection:
  close`) on `127.0.0.1:8097` for the on-TV app (`/home`, `/guide`, `/items`, `/search`, `/image`, `/detail`,
  `/play`, `/control`, `/key`, `/events`, `/cache`, `/text`), and the LAN listener on `lan_port` (8098) that serves
  only `/text` to addresses in `lan_allow`.
- Channels: `daemon/src/chan.rs` `load_snapshot` reads BoxSets and Playlists named `<channel_prefix> N Name`; the
  day's lineup is cached in `cache/channels.json` and rebuilt only at the next schedule day (no on-demand rebuild).
  Clips: `daemon/src/usb.rs` scans `sljf/{bumpers,commercials}/{all,<N>}/` on the stick, `clips.json` remembers probes.
- The app (`app/main.qml`) has three home tiles (JELLYFIN, LIVE TV, STEAM), the Jellyfin browser and the guide
  (`Guide.qml`); no settings screen.

## Design

### Settings: one schema, stored in config.json

- A settings table in sljfd (`daemon/src/settings.rs`) lists each user setting once: key, type, range/choices,
  default, label, help line, section, and **how it applies** (`now`, `next play`, `lineup`). The TV page and the web
  page are both drawn from `GET /settings` (schema + values), so a new setting shows up in both with no app change.
- Settings in it, each tagged with its **scope**: `box` (this device: sound, picture, boot, network) or `livetv`
  (the channel engine: portable, the same on a Link or a PC). The TV shows `box` settings on the home Settings page and
  `livetv` settings in the Live TV settings page; the web page shows both.
  - Sound (box): `volume` (start volume), `static_volume` (hiss, 0-30 %, 0 = silent), `av_offset_ms` (lip sync, -200..+500
    step 10), `audio_lang`, `remember_volume` (new, default true: a remote / HA change is saved as the new `volume`).
  - Live TV (livetv): `live_tv_static`, `breaks` (between / off), `break_minutes`, `pad` (auto / on / off),
    `schedule_day_start`, `show_server_live_tv`, plus the action "Rebuild today's lineup now".
  - General (box): `open_app_at_boot`, `device_name`.
  - Phone & computer (box): `web_setup` (new, default off) and the pairing list (below).
  - Advanced (web page only, behind an "Advanced" fold): `lan_allow` (IP addresses allowed to use the LAN API, edited
    as a list), `lan_port`, `cache_gb`, `fetch_rate` (livetv), `channel_prefix` (livetv), `show_server_live_tv`
    (livetv). A change to `lan_port` or `lan_allow` applies when the page is closed and confirms the new address first.
  - About (read only): version, IP, server name and user, stick free space and cache use.
  Not in it (file or sljf-login only): `server`, `user_id`, `token`, `device_id`, `player`, `ca`, `test_clock_offset_s`.
- **Writing**: sljfd becomes the only writer while it runs. `POST /settings` with `{key: value}` validates against
  the schema, merges into the parsed file (unknown keys and the token kept as they are), writes `config.json.tmp`
  (mode 600) and renames it over `config.json`, then applies the change. A write is refused while another is in
  flight (one mutex). `sljf-login` keeps working (it runs with sljfd stopped or followed by a restart).
- **Applying without a restart**: `volume` and `static_volume` go to the running player as stdin lines (`volume N`
  exists; `static N` is new in `sljf-play`); `av_offset_ms`, `audio_lang`, `live_tv_static` apply at the next play
  or tune; `breaks`, `break_minutes`, `pad`, `schedule_day_start` and channel changes apply at the next schedule day,
  or at once with **Rebuild today's lineup now** (new `chanplay` call: drop the cached lineup, take a new snapshot,
  re-tune the channel being watched at its new scheduled item). The rebuild is logged; two boxes that rebuild at
  different times may disagree until the next day (as the channels design accepts).
- `remember_volume`: `set_volume` saves `volume` after the remote stops changing it (2 s quiet), not on every step:
  the internal flash is yaffs2, writes are kept rare.

### On-TV settings (app): two pages

- **Steam Link settings**, from a flat **SETTINGS** bar under the three home tiles (Down from any tile; the owner
  left the placement to the designer). Sections down the left: SOUND, GENERAL, PHONE & COMPUTER, ABOUT.
- **Live TV settings**, inside Live TV: a SETTINGS entry at the top of the guide's channel column (Up from the first
  channel; also the guide's Menu/Options key where the remote has one). Sections: LIVE TV (static, breaks, break
  length, fill to :30, day start, rebuild today's lineup now) and CHANNELS (read only). Kept in its own QML file
  (`LiveTvSettings.qml`) next to `Guide.qml`, so the guide and its settings move together to another backend.
- Remote: Up/Down pick a row, Left/Right change a value, OK toggles or runs an action, Back leaves. Each change is
  posted at once (`/settings` on 8097) and the row shows "saved" or the error. Changing Static hiss plays one second
  of static at the new level (new `/control?cmd=hiss` or a player stdin line); OK on Lip sync plays the sync clip.
- CHANNELS (Live TV settings) lists the box's channels (number, name, where it comes from, clip count) read only, with "Set them up from
  a computer: Settings > Phone & computer".
- PHONE & COMPUTER: the `web_setup` switch; when on, the address (`http://<ip>:8098`) and the pairing code in large
  type, and the paired browsers (OK on one removes it).
- All in `main.qml` / a new `Settings.qml`, same theme, same 1280x720 layout rules; `app/shot.py` gets a
  `call:openSettings` example for screenshots.

### Setup web page (sljfd on the LAN port)

- **Served by sljfd** on `lan_port` (8098), the same listener as `/text`. The page is one HTML file with inline CSS and
  JS (no framework, target under 60 KB gzipped), kept in the repo as `daemon/web/` and embedded in the binary
  (`include_bytes!`, gzipped at build time); `Cache-Control: no-cache` + an ETag of the build. It talks JSON to
  `/api/...` on the same port. Thumbnails come through sljfd's existing image cache (`/api/image?id=&w=`), so the
  browser never talks to Jellyfin.
- **Tabs**: Channels, Settings (drawn from the schema: Steam Link, Live TV, Advanced), Bumpers (stick folders, clip counts, bad clips with the reason),
  About.
- **Channels tab** (mock-up on the questions page): list of channels on the left (made here, plus server ones read
  only); editor on the right: number (1-999, unique), name, logo (text logo, or an image picked from the series), the
  shows/seasons/films/playlists found by searching Jellyfin (`/api/search` -> the existing Jellyfin search, items only,
  through the Link's account), bumper and commercial folders on the stick (default `sljf/bumpers/<N>`, falling back to
  `all`), break style and fill for this channel, and a **preview** of today's lineup from `/api/channels/preview`,
  which runs the channel engine's pure schedule function on the draft (no fetching, no playback). **Save** applies from
  the next schedule day; **Save and put on air now** also rebuilds today's lineup.
- **Clip upload** (owner left the timing open; its own later stage): files dropped on the Bumpers tab or a channel are
  sent one at a time (`PUT /api/clips/<folder>/<name>`, streamed to the stick in 64 KB pieces, no buffering in RAM,
  refused when the stick lacks room or is not mounted), then probed with the player's demuxer; a clip the Link cannot
  play is deleted again and the page shows why plus the ffmpeg command from the README. FAT32: 4 GB cap per file.

### Where channels live

- **A (owner, 2026-11-22: "lives on link is my idea too")**: `/mnt/scratch/sljf/channels.json` (sljfd's config folder; the "channels.json"
  the channels design planned for stage 4). Each channel: number, name, logo, `items` (Jellyfin ids of series, seasons,
  films, playlists; a series means all its episodes, so new episodes join at the next schedule day), bumper/commercial
  folders, `breaks`, `break_minutes`, `pad`. Written the same way as config.json (tmp + rename). Read by `chan.rs`
  alongside the server's `Channel N` collections/playlists; a number in both: the file wins and the server one is
  logged and skipped. The lineup cache is renamed `cache/lineup.json` to avoid two files called channels.json.
  Export / Import buttons on the page move it between Links (download / upload of the JSON).
- **B** (not picked): the page creates and fills a private `Channel N name` playlist on the Link's Jellyfin account.
  Shared by every Link on that account, but episodes are frozen at the time they are added and it writes on the server.

### Start from the top (per channel, added 2026-11-22)

Owner, 2026-11-22: "wondering if we could make just play shows and not follow the strict time". A channel's
`start` is `clock` (the channels design: what is on is decided by the wall clock) or `top`:

- **Its own clock.** A `top` channel plays the same rotation, bumpers and breaks as a `clock` channel, read at the
  channel's own time `v = wall - shift`. While the channel plays, `shift` is fixed, so cuts, fetch-ahead, rejoins and
  the guide work unchanged; while nobody watches it, its time stands still.
- **Tune in**: plays from the channel's resume point (first tune: the top of the episode on air by the wall clock).
- **Leave** (Back, Home, a flip, the sleep timer, another film): the resume point becomes, from where you were:
  less than 2 min into the episode = the top of it again; past 90 % of it or in the bumpers after it = the top of
  the next item; otherwise where you left it, 5 s back.
- **Stored** in `resume.json` beside config.json (number -> point), written on leave only (a few hundred bytes).
  Lost or unreadable = every `top` channel starts at the top of what is on now.
- **Guide and home**: a `top` channel's programmes start at its resume point and are shown from now on (while it
  plays: as it plays). Other boxes do not share the point (accepted: per box, like a DVR).
- **Settings**: `channel_start` (`clock`, box-wide default, Live TV scope) and per channel `start` (web editor:
  "Follow the clock" / "Start from the top"; for server `Channel N` collections the page writes
  `channel_starts: {"14": "top"}` in config.json until the channel lives in channels.json).

### Safety for a page on the LAN

- **Off by default** (`web_setup: false`, owner agreed), and once on it stays on until turned off: the port opens for the page only after the owner turns it on with the
  remote. `/text` for Home Assistant keeps its own `lan_allow` rule and needs no pairing.
- **Pairing**: while Settings > Phone & computer is open with the page on, the TV shows a 6-digit code (new every 5
  minutes; 5 wrong tries make a new one and are logged). `POST /api/pair {code, name}` returns a random 128-bit token
  as a cookie (`HttpOnly; SameSite=Strict; Path=/`); sljfd keeps only its SHA-256 with the browser name and dates in
  `/mnt/scratch/sljf/paired.json` (mode 600). Every `/api` call needs a paired cookie. Removing a browser on the TV
  deletes its entry. No password, nothing to forget.
- **Only the home network**: requests from addresses outside 10/8, 172.16/12, 192.168/16, 169.254/16 and IPv6 ULA /
  link-local get 403 (as `lan_allow` refusals do today).
- **Browser attacks**: a `Host` header that is not an IP address or the box's own name is refused (DNS rebinding);
  writes must be `POST`/`PUT`/`DELETE` with `Content-Type: application/json` (or the clip upload type) and an
  `X-SLJF: 1` header, which another site's page cannot send without CORS (no CORS headers are ever sent); strict CSP on
  the page (`default-src 'self'`).
- **No secrets in the page or the API**: the token, server URL with credentials, user id and the pairing hashes are
  never returned. Jellyfin images and search results go through sljfd.
- Plain HTTP on the LAN (no certificates on the box); documented in the README together with "turn it off when you
  are done if you share your network".

### What the Link can carry

- One extra listener thread already exists (8098); the page adds request handlers to it, at most 4 connections at
  once (more get 503), request bodies capped at 64 KB except clip uploads, which stream. No new process or service.
- RAM: the embedded page (~60 KB) and JSON built per request; a lineup preview is the same calculation the guide does
  for one channel (small). Search and thumbnails reuse today's code and image cache.
- CPU: page and JSON serving is negligible next to playback; a clip probe reads the header of one file. Uploads write
  to the stick, never to internal flash.
- Settings writes to internal flash: only on a change, coalesced (volume after 2 s quiet).

## Stages (each its own plan)

0. **Start from the top** (above): engine + config keys, before stage 1 (owner can use it from the config at once).
1. **Settings core + TV pages**: `settings.rs` schema with scopes, `GET/POST /settings` on 8097, atomic config
   writes, live apply (`static N` player line), `remember_volume`, "Rebuild today's lineup now", the Steam Link
   settings page (home) and the Live TV settings page (guide). Docs: CONFIG.md says which keys the TV page owns.
2. **Web page with settings**: `web_setup` switch and PHONE & COMPUTER section, pairing + `paired.json`, network and
   header checks, the embedded page with Settings (incl. Advanced: IP allow list, ports, cache) and About tabs.
3. **Channels from the web page**: `channels.json` read by the engine, `/api/search`, `/api/channels` CRUD, preview,
   save / put on air now, Bumpers tab (folders, counts, bad clips), Export / Import.
4. **Clip upload** to the stick with probe and refusal messages (if the owner wants it).
5. Later: sign in to Jellyfin from the web page (server address, user; replaces sljf-login for most people); Home
   Assistant control of settings (e.g. hiss) through the LAN API with `lan_allow`; move channel 18 from its playlist
   into `channels.json`; share a channel through a Jellyfin playlist.

## Owner's answers (2026-11-22, questions page)

- Q1 TV settings: "settings to be for the steam link and settings inside live TV since this could be run on any
  computer in theory" -> two TV pages, scoped schema. No marks on the mock-ups; placement and rows as drawn.
- Q2 web page: off until turned on from the TV with a code, agreed; the page should hold "all the settings for
  actually playing the show", IPs and playlists included -> Advanced section, channels tab.
- Q3 channel editor: "yes this is what I am thinking".
- Q4 storage: on the Link (A).
- Not answered, designer's picks kept: SETTINGS bar under the tiles; `remember_volume` on; web page stays on once
  turned on; clip upload as its own later stage.

## Testing

- Host: `scripts/check.sh`; unit tests for the schema (ranges, unknown keys kept, token kept, file mode), the pairing
  (code expiry, tries, cookie hash), the network/Host/header checks, `channels.json` parsing and the file-beats-server
  rule, and the preview equal to the guide for the same snapshot.
- Link (webcam on the TV, logs), with Rick and Morty and the Adult Swim bumpers or Bob's Burgers: change volume and
  hiss on the TV while a channel plays (heard at once, kept after an sljfd restart); remote volume remembered; turn the
  web page on, pair a browser, wrong code 5 times; make a channel of Rick and Morty with `sljf/bumpers/18` on the web
  page, preview matches the guide after "put on air now"; a request from another site's page is refused; RSS of sljfd
  before and after an hour with the page open (`tools/sljf-memwatch`).
