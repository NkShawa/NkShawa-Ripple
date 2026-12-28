<p align="center"><img src="assets/icon.png" width="84" alt="NkShawa"></p>
<h1 align="center">NkShawa · Ripple 10.0.0</h1>

**[What changed in 10.0.0 · Orbit](CHANGELOG.md)** · **[Orbit notes](PREVIEW-10.md)**

<p align="center">
  <a href="README.md" title="English"><img alt="English" src="docs/buttons/en-active.svg" width="101" height="32"></a>
  <a href="docs/uk/README.md" title="Українська"><img alt="Українська" src="docs/buttons/uk.svg" width="126" height="32"></a>
  <a href="docs/ru/README.md" title="Русский"><img alt="Русский" src="docs/buttons/ru.svg" width="103" height="32"></a>
  <a href="docs/pl/README.md" title="Polski"><img alt="Polski" src="docs/buttons/pl.svg" width="86" height="32"></a>
  <a href="docs/de/README.md" title="Deutsch"><img alt="Deutsch" src="docs/buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="docs/fr/README.md" title="Français"><img alt="Français" src="docs/buttons/fr.svg" width="106" height="32"></a>
  <a href="docs/es/README.md" title="Español"><img alt="Español" src="docs/buttons/es.svg" width="101" height="32"></a>
  <a href="docs/be/README.md" title="Беларуская"><img alt="Беларуская" src="docs/buttons/be.svg" width="132" height="32"></a>
  <a href="docs/crh/README.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="docs/buttons/crh.svg" width="137" height="32"></a>
  <a href="docs/tt/README.md" title="Татарча"><img alt="Татарча" src="docs/buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">A native music player for Windows x64 and Linux x86_64, built with Rust and Slint</p>
<p align="center"><a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest"><strong>Download for Windows</strong></a> · <a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest/download/NkShawa.AppImage"><strong>Linux x86_64 (Ubuntu 24.04)</strong></a></p>
<p align="center">
  <a href="Guide.md">User guide</a> ·
  <a href="docs/BUILD.md">Build</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="docs/LANGUAGES.md">Languages</a>
</p>

![NkShawa home with the current track, queue and recommendations](docs/home.png)

Search your YouTube Music library, build a queue with AI DJ and adjust the sound in Studio. NkShawa also finds radio stations by name. The player runs in a native window. Google sign-in opens a separate browser window.

[What changed in 10.0.0](CHANGELOG.md) · [Spotify and Apple Music setup](docs/service-signin.md)

[Linux installation and limitations](docs/LINUX.md)

## Get started on Windows

1. [Windows x64 · NkShawa-Setup.exe](https://github.com/NkShawa/NkShawa-Ripple/releases/latest/download/NkShawa-Setup.exe) · [Linux x86_64 · NkShawa.AppImage](https://github.com/NkShawa/NkShawa-Ripple/releases/latest/download/NkShawa.AppImage)
2. Run the unsigned installer. Starting with 9.1, NkShawa offers updates when you open the app.
3. Choose your [interface language](docs/LANGUAGES.md). English is selected by default. Sign in with Google to connect your library or select **Continue as guest**. You can replay the tour and change language from the ring in the top-right corner.

<details>
<summary>Preview the language picker</summary>

![Language search with native names, flags and English labels](docs/setup.png)

</details>

## Find music and radio

Press **Ctrl + K**, enter a song, artist or station name and press **Enter**. The **All** view groups station matches above music results. **Music** and **Radio** filter the list. **Play all** only queues music.

![Separate station cards and music results in search](docs/search.png)

Look for station logos in search and the radio directory. During a broadcast, the live bar and mini player show the station’s logo too.

Select a station card to open its directory entry. **Listen live** is available for supported news and talk broadcasts. Music stations show directory information. For Radio Bayraktar, the website button opens the station’s homepage.

<details>
<summary>Preview the radio directory</summary>

![Station names, countries, languages and formats in the radio directory](docs/radio.png)

</details>

## Make it yours

| What you want to do | Where to go |
| --- | --- |
| Like a song on YouTube Music | Select the thumbs-up in the player. Select it again to remove the like. Check **Library → Liked music**. |
| Save a favorite on this PC | Use the heart or **⋯ → Save to NkShawa favorites**. It has no effect on your Google likes. |
| Track listens | Open **Settings → Scrobbling** to connect [ListenBrainz](Guide.md#scrobbling). |
| Organize upcoming songs | Under **Up next**, choose **Edit** to save a playlist, remove duplicates, clear the queue or undo the last cleanup. |
| Build a mix | In **Studio → AI DJ**, start from a song, your likes or your history. Reorder the results before replacing the queue. |
| Adjust the sound | In **Studio → Sound**, choose a preset, edit the equalizer and set the crossfade duration. |
| Time lyrics | In **Studio → Karaoke**, mark lines and words, then save the result as an LRC file. |
| Change the look | Open the ring for light, dark and OLED themes, Fluid motion, frosted glass and cover shapes. |
| Use another device | Enable **Phone remote** on a trusted private network. Discord Rich Presence has its own privacy controls. |

![Studio with an AI DJ selection and queue controls](docs/studio.png)

*Screenshots use a demo profile with fictional tracks, stations and generated covers.*

## Accounts and privacy

- NkShawa is an independent client using the unofficial `ytmusicapi` library. Service availability, catalog access and lyrics can vary. See [account recovery](Guide.md#account) if your library disappears.
- Submitting a search sends the query to YouTube Music and, for station matches, [Radio Browser](https://api.radio-browser.info/). The filters change what you see after submission. [Search and radio privacy](Guide.md#radio)
- Local file scanning is off by default. The Windows profile lives in `%LOCALAPPDATA%\NkShawa\Native8`. Keep it private.

## For developers

[Build and test on Windows](docs/BUILD.md) · [Review a translation](docs/LANGUAGES.md) · [Optional Hybrid Demucs setup](docs/BUILD.md#demucs)

| Source | Responsibility |
| --- | --- |
| [ui/app.slint](ui/app.slint) and [assets](assets) | Layout, motion, icons and Windows resources |
| [src/main.rs](src/main.rs) | Navigation, player state, queue and transitions |
| [src/audio.rs](src/audio.rs) and [src/effects.rs](src/effects.rs) | Audio output and sound processing |
| [src/bridge.rs](src/bridge.rs) and [bridge.py](bridge.py) | Catalog worker and JSON messages |
| [src/language.rs](src/language.rs) and [locales](locales) | Language picker, dictionaries and search |
| [src/broadcast.rs](src/broadcast.rs) and [tests/test_stations.py](tests/test_stations.py) | Station directory, broadcast state and address checks |
| [src/ratings.rs](src/ratings.rs) | Like state and matching responses to tracks and sessions |
| [src/studio.rs](src/studio.rs) | Mixes, sound, karaoke, themes and statistics |
| [src/discord.rs](src/discord.rs) and [src/remote.rs](src/remote.rs) | Discord presence and local network remote |
| [tests](tests) and [scripts](scripts) | Automated checks and Windows packaging |

Dependencies are pinned in [Cargo.lock](Cargo.lock) and [requirements.txt](requirements.txt).

## License

NkShawa’s original code is licensed under [GNU GPL version 3 only](LICENSE) (GPL-3.0-only). Third-party libraries and assets retain their own licenses, including [flag-icons](assets/flags/LICENSE.txt).
