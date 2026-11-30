# Changelog

All notable changes. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions:
[SemVer](https://semver.org/), `0.x` with `-alpha.N` / `-beta.N` / `-rc.N` while the project is young (config and
layout may change in any `0.x` release). Each PR adds its line under **[Unreleased]**; `scripts/bump-version`
moves those lines into the new version's section.

## [Unreleased]

## [0.1.0-alpha.7] - 2026-11-29

### Added
- Channels can start from the top (`channel_start: "top"`, or per channel `channel_starts`): tuning in starts the episode, the channel keeps its place while you are away, and an episode the server cannot play is skipped at once.
- TV channels built on the box (release 1a): Jellyfin collections, or the user's own playlists, named
  `Channel <N> <name>` become channels in the TV guide and on the home screen. Shows rotate marathon-style, episodes
  in order, specials left out; the schedule comes from the clock, so a channel joins mid-episode and boxes agree.
  Keys in [CONFIG.md](docs/CONFIG.md#tv-channels).
- Bumpers and commercials pad slots to :00 / :30, from `Bumpers` / `Commercials` collections or playlists, or from
  a USB stick with a top-level `sljf/` folder (FAT32 or ext2/3/4). The stick also caches upcoming programmes.
  A silent "Up next" card fills any gap nothing fits.
- `sljf-play --channel` (items queued over stdin, cuts without a gap when the picture size matches) and
  `sljf-play --probe FILE`; sljfd serves cached items to the player on `/cache`.
- Not in this release: breaks inside episodes, loudness matching, subtitles on channels, a server-Date clock
  fallback, skipping the re-encode.

### Fixed
- Channels: fetch-ahead keeps one server play session per item and ends it when the item leaves the list, so the server no longer keeps a full transcoded copy of every fetched episode.

## [0.1.0-alpha.6] - 2026-11-21

### Fixed
- Live TV static flashing on and off more and more the longer a channel played: once the stream ran behind, the
  player fed each packet as it came and the static went up whenever the decoder's queue read empty, although the
  picture was still moving. The static now needs the picture to have stopped (no new frame for 700 ms), the player
  reads up to 12 s ahead instead of 4 so good stretches rebuild a cushion, and the frame-rate measurement no longer
  jumps (slow motion) when the stream skips ahead.

## [0.1.0-alpha.5] - 2026-11-21

### Added
- Home screen: the on-TV app now starts on three big tiles, JELLYFIN (the Jellyfin home as before), LIVE TV (the
  TV guide; left out when the server has no Live TV) and STEAM (back to the Link's own menu).
- TV guide: channels down the side, the next two hours across, programme blocks with the focused programme's title,
  time and description at the top. Up/Down move between channels, Left/Right through time, OK tunes the channel.
  It opens on the channel last watched. New sljfd endpoint `GET /guide?hours=N`.
- Live TV static: TV snow with a faint hiss for the whole wait while a channel tunes (including channel flips) and
  whenever Live TV drops or rebuffers; it goes away with the first picture. Config `live_tv_static` (default `true`)
  and `static_volume` (hiss loudness in percent, default `8`, `0` = silent). The hiss follows `volume` and Mute
  like the programme sound.

### Changed
- Home (remote, keyboard, controller Start, Home Assistant `GoHome`) now goes to the home screen; during Live TV it
  stops the channel and opens the TV guide on that channel. Back on the Jellyfin home goes to the home screen; Back
  on the home screen does nothing (STEAM is the way out). Back during playback still returns to where you were.
- Live TV no longer shows STARTING: the app gives up the screen at once and the channel tunes behind the static.
  A flip during the wait cancels the tune and tunes the new channel.

## [0.1.0-alpha.4] - 2026-11-21

### Added
- Volume: the player turns the sound down in software (the Link always sends full-scale audio over HDMI). Start
  level from `volume` in config (0-100, default 100 = as before); Jellyfin remotes and Home Assistant's volume slider
  and mute change it while playing (`SetVolume`, `VolumeUp`/`VolumeDown` in steps of 5, `Mute`/`Unmute`/`ToggleMute`),
  kept until sljfd restarts, and the level is reported back.

## [0.1.0-alpha.3] - 2026-11-20

### Added
- `open_app_at_boot` (config, off by default): the on-TV app opens by itself after the Link starts, in place of the
  Link's "connect a controller" menu, so a Link without a controller can be used from the Jellyfin or Home Assistant
  remote right away.

## [0.1.0-alpha.2] - 2026-11-20

### Fixed
- Live TV stutter: network reads now run in their own thread. A read that waited for data (the server sending in
  bursts) stopped the player feeding the decoders, which ran dry with seconds of stream already read ahead (picture
  freezes, constant sync corrections). Status lines show `read max` and the per-stream read-ahead.

## [0.1.0-alpha.1] - 2026-11-20

First public release. Early alpha: tested on one Steam Link against one Jellyfin server.

### Added
- `sljf-play`: hardware-decoded playback (SLVideo/SLAudio) from Jellyfin streams with a static minimal FFmpeg and
  mbedTLS; A/V sync with a per-TV offset; frame rate measured from the stream; text subtitles and an on-screen bar
  drawn on an overlay; `--card` (paused bar) and `--version`.
- `sljfd`: Jellyfin session with remote control (play, pause, seek, stop, next/previous, tracks, d-pad, SendString),
  queue with next-episode countdown and "still watching", sleep timer, audio/subtitle track choice, Live TV,
  automatic recovery after network drops and reboots; local API for the on-TV app.
- On-TV app (`sljf-ui`, Qt Quick): Continue Watching, Next Up, Live TV, Libraries, Search (series from episode
  matches), play dialog with audio/subtitle rows, back to where you were after playback; themes in `themes/` or
  any theme file (`THEME=/path.yaml`).
- Optional LAN API (`lan_allow`, `lan_port`): `/text` opens Search with text, e.g. from Home Assistant.
- Build, deploy and test scripts for Valve's steamlink-sdk; docs for install, config, architecture and integrations
  (Jellyfin apps, Home Assistant, LAN API, keyboard/controller).
- One release version (`VERSION`) used by the daemon, player, tools and Jellyfin device info; `scripts/check.sh`,
  `scripts/bump-version`, `scripts/release.sh`, CI.

[Unreleased]: https://github.com/mrdole/steamlink-jellyfin/compare/v0.1.0-alpha.7...HEAD
[0.1.0-alpha.7]: https://github.com/mrdole/steamlink-jellyfin/releases/tag/v0.1.0-alpha.7
[0.1.0-alpha.6]: https://github.com/mrdole/steamlink-jellyfin/releases/tag/v0.1.0-alpha.6
[0.1.0-alpha.5]: https://github.com/mrdole/steamlink-jellyfin/releases/tag/v0.1.0-alpha.5
[0.1.0-alpha.4]: https://github.com/mrdole/steamlink-jellyfin/releases/tag/v0.1.0-alpha.4
[0.1.0-alpha.3]: https://github.com/mrdole/steamlink-jellyfin/releases/tag/v0.1.0-alpha.3
[0.1.0-alpha.2]: https://github.com/mrdole/steamlink-jellyfin/releases/tag/v0.1.0-alpha.2
[0.1.0-alpha.1]: https://github.com/mrdole/steamlink-jellyfin/releases/tag/v0.1.0-alpha.1
