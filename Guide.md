<p align="center">
  <a href="Guide.md" title="English"><img alt="English" src="docs/buttons/en-active.svg" width="101" height="32"></a>
  <a href="docs/uk/Guide.md" title="Українська"><img alt="Українська" src="docs/buttons/uk.svg" width="126" height="32"></a>
  <a href="https://github.com/NkShawa/NkShawa-Ripple/blob/main/docs/ru/Guide.md" title="Русский"><img alt="Русский" src="https://raw.githubusercontent.com/NkShawa/NkShawa-Ripple/main/docs/buttons/ru.svg" width="103" height="32"></a>
  <a href="https://github.com/NkShawa/NkShawa-Ripple/blob/main/docs/pl/Guide.md" title="Polski"><img alt="Polski" src="https://raw.githubusercontent.com/NkShawa/NkShawa-Ripple/main/docs/buttons/pl.svg" width="86" height="32"></a>
  <a href="https://github.com/NkShawa/NkShawa-Ripple/blob/main/docs/de/Guide.md" title="Deutsch"><img alt="Deutsch" src="https://raw.githubusercontent.com/NkShawa/NkShawa-Ripple/main/docs/buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="https://github.com/NkShawa/NkShawa-Ripple/blob/main/docs/fr/Guide.md" title="Français"><img alt="Français" src="https://raw.githubusercontent.com/NkShawa/NkShawa-Ripple/main/docs/buttons/fr.svg" width="106" height="32"></a>
  <a href="https://github.com/NkShawa/NkShawa-Ripple/blob/main/docs/es/Guide.md" title="Español"><img alt="Español" src="https://raw.githubusercontent.com/NkShawa/NkShawa-Ripple/main/docs/buttons/es.svg" width="101" height="32"></a>
  <a href="https://github.com/NkShawa/NkShawa-Ripple/blob/main/docs/be/Guide.md" title="Беларуская"><img alt="Беларуская" src="https://raw.githubusercontent.com/NkShawa/NkShawa-Ripple/main/docs/buttons/be.svg" width="132" height="32"></a>
  <a href="https://github.com/NkShawa/NkShawa-Ripple/blob/main/docs/crh/Guide.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="https://raw.githubusercontent.com/NkShawa/NkShawa-Ripple/main/docs/buttons/crh.svg" width="137" height="32"></a>
  <a href="https://github.com/NkShawa/NkShawa-Ripple/blob/main/docs/tt/Guide.md" title="Татарча"><img alt="Татарча" src="https://raw.githubusercontent.com/NkShawa/NkShawa-Ripple/main/docs/buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center"><a href="https://github.com/NkShawa/NkShawa-Ripple">NkShawa Ripple · GitHub</a></p>

# NkShawa Ripple user guide

## First run

Extract the entire archive and launch `NkShawa-Ripple.exe`. Keep `bridge.py`, `scrobble.py` and `runtime\python.exe` in the same folder structure. When upgrading, close the previous version and extract the update into a separate folder. Both versions use the same Windows profile.

Choose a language and select **Continue**. Search by native name, English name or code. Try `uk` for Ukrainian, `be` for Belarusian or `crh` for both scripts of Crimean Tatar. Translations and flags are bundled with the app. Some translations are machine-assisted. Catalog titles come from their providers.

Sign in with Google or choose **Continue as guest**. If your library is already connected, you can continue without signing in again. Use the ring in the top-right corner to change your language or replay the tour.

Press **/**, enter a song or artist, and press **Enter**. Use **⋯ → Play next** or **Add to queue** to choose where the song goes. To make a playlist on this PC, select **New playlist**, then **⋯ → Add to playlist**.

<a id="radio"></a>
## Search and radio

1. Press **Ctrl + K**, enter a name such as **BBC Radio 4** and press Enter. You can omit the word “radio” when searching for a station by name. **All** shows up to two station cards above the music results. When only stations match, you see the full list.
2. Use **Music** or **Radio** to focus on one group. Select a station card to open its entry, or choose **Radio** next to the search box to go straight to the directory. **Play all** only queues music.
3. Select **Listen live** for a supported news or talk station. Other entries show directory information. The **radiobayraktar.ua ↗** button opens the station’s website. Playback there is a separate action. Directory tags are contributed by users and may be inaccurate.
4. Adjust the volume on the broadcast bar. The square button stops the broadcast. If a station is unavailable, try another one.

### Where your query goes

**Station logos.** As stations come into or near view, NkShawa requests their logos over HTTPS from image hosts listed by Radio Browser. These hosts can see your IP address. NkShawa sends them neither your search terms nor your Google credentials. Logos share the artwork cache and can refresh on the next request after seven days. When an image is unavailable, search keeps the radio symbol and the directory shows the country code or FM.

Submitting a search sends the query to YouTube Music and checks [Radio Browser](https://api.radio-browser.info/) for station matches. Typing alone does not request station matches. The filters change the results shown on screen.

Station lookups in general search use up to 96 characters. The app skips queries under two characters and strings containing `/`, `\` or `@` or starting with `www.`. It reuses station results from up to 20 recent searches for two minutes. Select **Refresh** to bypass the cache.

Radio Browser does not need your Google account. Listening connects Windows to the station’s server. Some stations use unencrypted HTTP.

<a id="account"></a>
## Sign-in and likes

1. Open the ring in the top-right corner.
2. Select **Connect YouTube Music → Sign in with Google**. Follow the prompts in the Google window. NkShawa stores the session in your Windows profile.
3. Open **Library → Liked music**. A ring on the thumbs-up button indicates the list is loading.
4. Select the thumbs-up in the player or **⋯ → Like on YouTube Music** in a list. The button updates after NkShawa checks your library. Select it again to remove the like.

The heart saves a track to **NkShawa favorites** on this PC. Existing favorites are never automatically liked on YouTube Music.

### If your library disappears

- Wait for sign-in to finish restoring. Check your network, then use **Settings → YouTube Music account → Check connection** to reload your session and likes.
- If Google no longer accepts the session, choose **Sign in again**. You can keep the previous session until the new one connects.
- **Disconnect Google** removes the saved login from this Windows profile. Your YouTube Music likes remain in your account.
- If the app cannot confirm a like, refresh **Liked music** before trying again. The service may have received the change before the connection dropped.

<a id="scrobbling"></a>

## Scrobbling and private sessions

Scrobbling records the songs you play in your music profile. It is off by default. Open the settings ring, choose **Scrobbling** and connect either service or both.

- **ListenBrainz**. Copy your personal token from [ListenBrainz settings](https://listenbrainz.org/settings/), paste it in the token field and choose **Connect**.
- **Last.fm**. [Create a personal API application](https://www.last.fm/api/account/create) and paste its **API key** and **Shared secret** into NkShawa. Choose **Connect**, grant access in your browser, then return to NkShawa and choose **Confirm access**. Never paste your Last.fm password into the player.

Starting with the next song, connected services receive Now Playing updates. For listening history, NkShawa needs a title, artist and known duration over 30 seconds. Listen for half the track or four minutes, whichever comes first. Pauses and seeking add no time. NkShawa uses [Last.fm’s threshold](https://www.last.fm/api/scrobbling) for [ListenBrainz](https://listenbrainz.readthedocs.io/en/latest/users/api/core.html) too. Radio broadcasts are excluded.

Connected services receive the title, artist, album when available, duration and start time. This includes local songs if enabled. Your listening profile may be public. NkShawa keeps up to 500 unsent entries across both services and retries temporary failures. Disconnecting deletes that service’s keys and pending entries from this PC. Past submissions remain on the service.

**Private session** hides Discord presence and pauses scrobbling, new NkShawa history entries and local listening statistics until you turn it off or restart the app. Look for the lock inside the settings ring. The queue and current song still persist for restoring the player. YouTube Music history settings stay unchanged.

## Player and Studio

**Up next → Edit**. Choose **Save** to make a playlist on this PC from the remaining queue. **Deduplicate** keeps the first occurrence of each track. **Clear** removes upcoming songs. **Undo** reverses the last clear or duplicate removal until the queue changes again. A ≥ before the duration means some song lengths are unknown.

**Stop after this song**. Select this sleep timer option during playback. It takes precedence over repeat and crossfade. Switching tracks manually cancels it.

**Queue.** Enable **Continue song radio** for more tracks after the queue ends. For smoother transitions, enable **Crossfade** and choose 1–12 seconds in **Studio → Sound**. Crossfade requires the next track to be ready. It may be skipped for very short recordings or when repeating one song.

**AI DJ.** Open Studio using the waveform button next to search. Select **By song**, **From likes** or **From history**. The last two require sign-in. Use the arrows to reorder results. **Queue** replaces the current queue, and **Restore** brings it back during this session. Local recordings also support tempo and energy analysis.

**Sound.** Choose a preset and adjust individual frequencies. Save your settings to `preset.json`. The karaoke preset reduces the center of the stereo mix and may also suppress instruments. Creating an instrumental from your own recording requires an additional model and Python environment.

**Karaoke.** Select **Current track** and enter the lyrics line by line. As you listen, press **Time line** or **Word** at the start of each line or word. Use **−** and **+** to move between lines. Select **Save LRC**, then **Open folder**. The text and timestamps stay on your computer.

**Appearance.** The ring opens settings for **Fluid motion**, **Frosted glass**, light and dark themes and OLED mode. Turn off motion or glass to reduce effects. Export `theme.json` from the Studio folder to reuse colors in another profile.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| `/` or `Ctrl + K` | Focus search |
| `Space` | Play or pause |
| `Esc` | Close the top panel or go back |
| `Alt + M` | Toggle the mini player |
| `Alt + Enter` | Open the gallery for the card under the pointer |
| `←` or `→` | Browse covers in the gallery |
| `Ctrl + Alt + Space` | Play or pause from another app |
| `Ctrl + Alt + ← / →` | Previous or next track |
| `Ctrl + Alt + ↑ / ↓` | Adjust volume |
| `Ctrl + Alt + M` | Toggle the mini player from another app |

Global shortcuts work when Windows can register the combination and another application has not claimed it.

## Connections and privacy

- **Discord Rich Presence** can display the current track in Discord. You can hide local tracks, artwork or paused playback.
- **Phone remote** works on a private IPv4 network. Connect both devices to the same trusted network, open the displayed address on your phone and enter the code. The session lasts up to 30 minutes and uses HTTP. Keep the code and address private.
- **Local files** are off by default. Enabling them scans your Music and import folders. Matching covers sends track titles and artists to YouTube Music search.

## Profile files

Enter `%LOCALAPPDATA%\NkShawa\Native8` in the File Explorer address bar.

| File or folder | Contents |
| --- | --- |
| `listening.bin` | Scrobbling credentials and pending submissions protected by Windows DPAPI |
| `google.bin` | Sign-in data protected by Windows DPAPI |
| `AuthBrowser` | Dedicated browser profile for sign-in |
| `state.json`, `studio-library.json` | Settings, queue, personal playlists and history |
| `catalog.sqlite3`, `Covers`, `AudioCache` | Catalog, artwork and audio caches |
| `Studio` | Lyrics, sound settings, statistics, themes and exports |
| `Import` | Personal files for import |

When reporting a problem, include your NkShawa version, Windows version, steps to reproduce it and the error text with personal details removed. Keep your profile, cookies, request headers and remote codes private.
