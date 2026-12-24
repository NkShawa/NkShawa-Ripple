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
