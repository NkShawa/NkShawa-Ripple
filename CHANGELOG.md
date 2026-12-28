<p align="center">
  <a href="CHANGELOG.md" title="English"><img alt="English" src="docs/buttons/en-active.svg" width="101" height="32"></a>
  <a href="docs/uk/CHANGELOG.md" title="Українська"><img alt="Українська" src="docs/buttons/uk.svg" width="126" height="32"></a>
  <a href="docs/ru/CHANGELOG.md" title="Русский"><img alt="Русский" src="docs/buttons/ru.svg" width="103" height="32"></a>
  <a href="docs/pl/CHANGELOG.md" title="Polski"><img alt="Polski" src="docs/buttons/pl.svg" width="86" height="32"></a>
  <a href="docs/de/CHANGELOG.md" title="Deutsch"><img alt="Deutsch" src="docs/buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="docs/fr/CHANGELOG.md" title="Français"><img alt="Français" src="docs/buttons/fr.svg" width="106" height="32"></a>
  <a href="docs/es/CHANGELOG.md" title="Español"><img alt="Español" src="docs/buttons/es.svg" width="101" height="32"></a>
  <a href="docs/be/CHANGELOG.md" title="Беларуская"><img alt="Беларуская" src="docs/buttons/be.svg" width="132" height="32"></a>
  <a href="docs/crh/CHANGELOG.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="docs/buttons/crh.svg" width="137" height="32"></a>
  <a href="docs/tt/CHANGELOG.md" title="Татарча"><img alt="Татарча" src="docs/buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Home</a> ·
  <a href="Guide.md">User guide</a> ·
  <a href="docs/BUILD.md">Build</a> ·
  <a href="docs/LANGUAGES.md">Languages</a>
</p>

# Changelog

## [10.0.0 · Orbit](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v10.0.0)

### Listen Together (LAN)

- Open **Together** from the sidebar, profile panel or `Ctrl+J`. Create a room, share the invite code or QR code, and sync playback across devices on a trusted local network.
- Collaborative shared queue (up to 12 tracks) with per-track voting, skip voting with majority threshold, and host controls (guest queue toggle, voting toggle, auto-skip, promote, play now, remove, clear votes).
- Host can grant or revoke DJ roles and playback control transfer on the **Participants** tab. Clock sync filters jitter, rejects stale frames and follows seeks while paused.

### Profiles, Friends and Wrapped

- Local multi-profile switcher with separate windows, isolated guest sessions, custom avatar/banner/button cropping (PNG, JPEG, WebP, GIF) and animated frames/effects.
- Offline friend cards (strict allowlisted JSON, no secrets or local paths) with up to 4 **Pinned Albums** per profile, honest local **Taste Comparison** (only from real local history and saved tracks, disabled in private sessions), and **Shared Mix** generation from available library matches.
- **Achievements** panel driven by real local history and library milestones.
- **Wrapped** interactive stories, 52-week listening rhythm heatmap, records, PNG export and friend code comparison with shared top artists.

### Orbit Menu, Library and Audio Studio Pro

- Right-click context menu (**Orbit Menu**) and `⋯` menu on tracks, albums, playlists and queue items.
- Export local library tracks, albums and playlists to MP3 (via FFmpeg) or copy original files for offline access.
- Drag-to-reorder tracks in the queue with edge auto-scroll, `Escape` cancel, `Ctrl+Z` undo and persistent Shuffle order across restarts.
- **Audio Studio Pro**: 10-band and 31-band ISO equalizer, 3 parametric bands, A/B slot comparison, bypass, brickwall limiter with gain-reduction metering, pitch/speed controls and per-device/per-track preset bindings.
- **Universal Library Import** (CSV, JSON, M3U, XSPF and playlist links) with preview, confidence scoring, manual fixes and one-way re-sync.
- **Wave** mood/genre/BPM local mix generator with custom tags and feedback.

### Fluid AI, Liquid Glass and Reliability

- **Liquid Glass** OpenGL shader and **Orbit Flow** optimizations: prioritized visible cover loading, idle throttling, shared tab/dock GL state, Dynamic Island mini-HUD and `Ctrl+K` quick command palette.
- **Stats for Nerds** diagnostics showing real audio/runtime metrics, QueueFluid seamless/prefetch telemetry, display refresh & glass state, Studio FX state and session/Together counters (`—` for unavailable hardware metrics, privacy-safe clipboard report).
- **Stability Engine**: atomic `state.json` writes with LKG fallback, corruption quarantine, `CrashGuard` unclean-exit detection, pre-update snapshots, reversible rollback, worker auto-recovery and Windows installer rollback guard.

## [9.2.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v9.2.0)

- Select the pencil to move, resize, add or hide widgets. Save a separate layout for each of seven page types. Albums and playlists share a layout.
- Home keeps its large artwork, horizontal shelves and queue. The mood selector fits one row and scrolls horizontally on narrow screens.
- Settings now has eight sections. Discord Rich Presence supports custom text templates, a live preview and separate switches for links and time.
- Existing layouts automatically reclaim unused space under the mood selector where adjacent widgets allow it.

## [9.1.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v9.1.0)

- Confirm downloads and installation in the player. NkShawa checks the GitHub release digest before launch.
- Windows radio now shows station metadata and recent tracks when available.
- Seek and volume labels follow the slider. Cover colors tint the dock and navigation responds to changes of direction.
- SoundCloud tracks use separate library and Discord links.

## [9.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v9.0.0)

**9.0.0 is the first public release since 8.1.4.** Testers used the intervening 8.x builds to try new features and report issues. We kept those builds out of GitHub Releases. This update brings their changes together.

### Player and interface

- The sidebar, library filters, music services and Studio share sliding selection indicators. Panels open from their controls, and the cloud library renders only visible rows plus a small buffer.
- Follow timed lyrics alongside the queue and artwork. Click a line to seek, scroll to browse, then resume following. Added automatic timing lookup, a local cache, word highlighting for enhanced LRC, and timing adjustments in Studio.
- Choose 0.75×, 1×, 1.25× or 1.5× playback. Long tracks remember their position. Windows media controls support headset buttons and the lock screen. SponsorBlock is optional.
- Added a tray menu, close-to-tray, a single-instance guard, custom accent colors, click-through lyrics and optional Discord theme colors.

### Library and discovery

- Search for artists, channels and songs, filter by source, and explore artist and album pages, charts and new releases. Search also accepts playlist links.
- Customize Home, build rule-based playlists, drag tracks into playlists and revisit listening statistics, Wrapped and Taste Match.
- Switch YouTube Music profiles, manage listening history and check the connection when account access expires. ListenBrainz remains available for scrobbling. Last.fm was removed.
- Import playlists from CSV or JSON and manage import and artwork jobs. Source badges identify imported tracks. The downloads panel also supports copying files from an enabled local library.

### Connected services

Spotify and Apple Music library connections are experimental. They require separate app configuration. The public ZIP contains no publisher credentials. With a configured connection, the player can browse playlists, albums and artists, plus Spotify liked tracks or Apple Music library songs. Imports match metadata against YouTube Music. Direct Spotify and Apple Music playback is unavailable.

New playlist imports check for changes when you open the service’s Playlists tab and every five minutes while it stays open. The check is one-way. Local edits, missing matches and empty remote lists preserve the local copy. Older imports need to be imported again to establish a link.

### Windows installation

Extract the entire unsigned Windows x64 ZIP to a new folder, verify it against `SHA256SUMS.txt` and launch `NkShawa-Ripple.exe`. Keep your previous folder until you have checked your setup. FFmpeg and Deno are separate optional tools. FFmpeg is needed for local Opus decoding and video backgrounds. Some online sources may require Deno.

## [8.1.4 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.4)

- Connect Last.fm, ListenBrainz or both in Settings. [Setup and privacy](Guide.md#scrobbling)
- Start a private session to pause scrobbling, Discord presence, local history and listening statistics.
- Save the queue as a playlist, remove duplicates or clear upcoming songs. Undo the last clear or duplicate removal.
- The sleep timer can stop playback after the current song. The queue shows the total duration of upcoming songs.

## [8.1.3 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.3)

- Search and the radio directory now show station logos. A radio symbol or country code stays visible when a logo is unavailable.
- The live bar and mini player show the current station’s logo. The mini player includes volume, stop and a way back to the full window.
- Logos load in the background and use the artwork cache. [How NkShawa fetches logos](Guide.md#radio)

## [8.1.2 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.2)

- Search shows separate music and station groups with filters and result counts. You can search for a station by name without adding “radio”.
- A station card opens the radio directory. Station matches stay out of the music queue.
- Exact matches come first. The player ignores late responses and briefly caches recent searches. Music results remain available if the radio directory is offline.
- Submitted queries are used for both catalogs. [How search works](Guide.md#radio)

## [8.1.1 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.1)

- Station listings now show country, language, codec and bitrate. They no longer display unverified community tags from Radio Browser.
- The Radio Bayraktar entry has a button that opens its official homepage without starting playback.

## [8.1.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.0)

- English on first launch and [85 language and script options](docs/LANGUAGES.md). Belarusian uses the white-red-white flag. Crimean Tatar is available in Latin and Cyrillic with a golden tamga on blue.
- Language selection, optional Google sign-in and a quick tour. You can change the language or replay the tour in settings.
- Radio Browser station search, broadcast information and playback for supported news and talk stations on Windows. Music stations have directory listings.
- Added tests for dictionaries, placeholders and station search, plus a local test for starting and stopping a broadcast.

## [8.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.0.0)

First Windows x64 release in this repository.

### Library and sign-in

- The thumbs-up in the player, bottom bar and track menu changes the YouTube Music rating. Confirmation stays tied to the original song even if you switch tracks.
- Removed the old 250-item limit on liked songs. Favorites on this PC remain separate.
- The player retries temporary profile read failures. Account settings provide separate actions to check the connection, sign in again and disconnect Google.

### Player and Studio

- Slint interface with themes, cover-based backgrounds, Fluid motion, a queue and a mini player.
- AI DJ mixes based on a song, likes or listening history. Studio includes sound controls, crossfade, an LRC editor and statistics.
- Discord Rich Presence, a private network remote and Windows shortcuts.

### Packaging

- The portable ZIP includes Python for the catalog and a Ukrainian user guide. The release has a separate checksum file.
- The optional Hybrid Demucs integration accepts a Python path in `NKSHAWA_STUDIO_PYTHON`, removing the dependency on a developer-specific drive.
- Source includes Rust and Python tests, Slint resources and the Windows packaging script.
