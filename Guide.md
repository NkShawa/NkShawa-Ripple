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

## Customize your workspace

Open the ring and choose **Pages**. Select Home, Explore, Library, Search, Album / Playlist, Artist or Player. Compact and Spacious override the global list density for that page. Auto follows the default. On Home, move a section up or hide it without removing anything from your library. Reset restores the selected page, including the original section order on Home.

Under **Discord RPC**, try `{artist} · {title}` on the first line and `{album}` on the second. Preview updates as you type. Save applies both lines. Reset fills in the original templates for review. An empty line falls back to the track name or artist. Cover, time, link buttons and pause visibility have separate switches. Private session takes precedence.

### Edit widgets on a page

Select the pencil beside the settings ring. Drag a card to move it or pull its bottom-right corner to resize it. Use × to remove the card from the layout. Your music stays in the library. Choose **+ Widgets** to add it back. **Undo** restores the previous change. **Cancel** discards the edit session. **Done** saves the layout for that page type on this computer.

Home, Explore, Library, Search, albums and playlists, artist profiles and the player each have a separate layout. Albums and playlists share one layout. Choose **Full page** to access all original controls, then use the panel icon to return. **+ Widgets → Default view** removes the saved layout for this page type.

## Sidebar shortcuts

Choose Spotify or Apple Music under Player in the sidebar. Hover over a compact icon for its name. A green dot indicates a saved connection. Opening the service refreshes playlist access.

Choose **Sign in** and approve access on the service page. A disabled button means the publisher has not enabled this service. CSV and JSON import works without signing in.

## Player

Click the lyric preview under the cover or use the lyrics button. In wide windows lyrics sit between the queue and artwork. In smaller windows they temporarily replace the queue. Scroll to browse, click a line to seek and use Follow lyrics to return. Approximate timing distributes plain text lines evenly when no timestamps are available.

Details on the artwork and the information button in the player open the same panel with album, source, lyric information, play count in retained history and the next track.



## Music services and downloads

Open **Settings → Connections → Music services**. Sign-in opens in the system browser. Keep passwords and private keys out of the app.

- **Spotify** opens the Spotify consent page using PKCE.
- **Apple Music** opens MusicKit. First authorization may require another click in the browser.
- **Import** matches titles and artists using YouTube Music. New linked playlists refresh when the Playlists tab opens and every five minutes while open. Local edits pause replacement. [Connection guide](docs/service-signin.md)
- **Downloads** shows jobs for the current app session. Cancel or retry a job, save available queue artwork, or open `%LOCALAPPDATA%\NkShawa\Native8\Studio\Downloads` to view JSON metadata and images. No audio is downloaded. Clearing completed entries keeps saved files.
- Tokens are protected with Windows DPAPI and shared across YouTube Music profiles under the same Windows user. Disconnect removes the local credentials. Imported lists and files remain. Revoke access in the provider's account settings if needed.
- Whisper was removed. The regular LRC editor remains available.

## New

- Drag volume and effects to hear changes immediately. The timeline seeks at 105 ms intervals while dragging and commits the final position on release.
- Scroll timed LRC lyrics and click a line to seek. Use **Follow lyrics** to resume automatic scrolling. **Lat** transliterates Cyrillic for display. Toggle click-through for the floating lyrics window in the main settings.
- Choose an accent swatch or enter a hex color such as `#79DBBD`. Auto restores the default palette.
- Enable **Close to tray** to keep playing in the background. Left-click the tray icon to restore the window. Right-click for playback controls and Quit.
- Use **Open studio folder** and put your own MP4 or WebM videos in `Backgrounds`. The player prefers a file named after the track, otherwise it cycles through videos. Video requires FFmpeg, motion and active playback. Video audio stays off.
- **Discord cover colors** writes `NkShawa-Ripple.theme.css` to `Themes` and any existing Vencord, Vesktop and BetterDiscord theme directories. Enable the theme in your client. Disabling the option removes the generated file. Live updates depend on the client's CSS reloading support.
- Import a Spotify CSV with `Track Name` and `Artist Name(s)` columns or a single playlist JSON. Titles and artists are sent to YouTube Music search. Matches go into a new NkShawa list. Each import makes a separate copy, up to 500 entries and 16 MB. There is no account sync.

## Finding things

- **Home** has quick access to personal mixes, Rediscover, subscription releases and Wrapped. The sliders beside Wrapped let you move a shelf to the top.
- **Explore** has charts by country, moods and genres, and new releases. Open an artist to see their concert calendar.
- **Library** puts sorting, genre filters, smart playlists and Taste Match above the list. History has its own day controls. You can also start a smart playlist beside New playlist in the sidebar.
- Click the round profile initial in the top bar for profile switching, account settings and statistics. The panel icon beside the current track opens song information.
- Right-click a song for actions, a collection cover for a preview, or the current track in the player for details. Hover over buttons to see their labels. Use the mouse side buttons or Alt + Left and Alt + Right to revisit pages.

## Library tools

- **Concert calendar** on the artist page sends the artist name to MusicBrainz when clicked. It shows upcoming dates with an exact performer name match. No upcoming listings and a failed lookup have separate messages. The concert list depends on MusicBrainz coverage. **Live performances** still opens videos.
- **Translate** in Lyrics uses the timed LRC from Studio. It targets the interface language, keeps your original file intact and shows the result for the current track. **Aa** hides or shows the translation. If your LRC already includes a translation after ` // `, the app uses it directly. Local translation needs Ollama at `127.0.0.1:11434` and the `translategemma:4b` model. Ollama runs on your computer. Switching songs discards late results. Machine translation can make mistakes.
- Smart playlists remember up to 24 recent rules. Click a rule to rerun it or use the cross to forget it. With a connected account, the pool also includes up to 500 liked tracks and 500 library tracks. Rediscover considers likes and avoids the last 60 online history entries and 20 recent tracks on this PC. Taste Match adds the number of shared artist IDs after the music note.
- A sign-in prompt on a private collection means the saved session needs confirmation. Use Google sign-in inside NkShawa. The app keeps your local lists.

## Discovery and playlists

- Enter a two-letter country code for charts. Leave it blank for global charts. Subscription picks come from releases and albums in the current Home and Explore results. Rediscover looks for NkShawa favorites outside your last 20 tracks.
- On artist pages use the row below the biography. Appearances use secondary artist credits from search. Live performances are video search results. The album header uses the year, label or copyright when supplied and adds known track lengths.
- Copy a YouTube Music playlist link using the arrow in the header of a PL playlist. Paste a link in search to open it. Sharing preserves existing access permissions. For **Taste Match**, paste a link in Library → Taste Match. The score is the share of distinct compared playlist IDs found among your liked tracks, up to 250 playlist entries and 500 likes. This comparison runs on this PC.
- Combine an artist, album or title fragment with `>120` for longer than two minutes and `#3` for three or more recorded plays. Rules are saved outside private sessions. Reopen it to refresh the selection. Drag a song by its grip onto a visible sidebar playlist to add a copy. Dropping on a Google playlist requests an online change.
- Sort the library by title, artist, duration or play count on this PC. Date added opens your newest library songs. Enter a genre to match the songs or artists returned for that category against up to 250 library songs. This can miss artists without a category entry.
- In History, cycle through day groups. Press the cross on a row and confirm with the check mark to request removal from YouTube Music. A changed or ambiguous record requires a refresh.
- The search field uses local suggestions and retains up to 32 queries outside private sessions. Focus an empty field to clear the history. Wrapped uses this profile's listening log over rolling periods. Click the summary card to switch highlights.
- If lyrics are late, press **+** to show them 100 ms earlier. If they appear too soon, press **−**. Click the value to reset it. The correction is saved for that track. Scrolling pauses automatic following for about 4.5 seconds.
- When the track changes, NkShawa checks Studio, the `.lrc` beside the audio file and `LyricsCache`. It then looks for timed lines on YouTube Music, SimpMusic and [LRCLIB](https://lrclib.net/docs). Private sessions skip online lyrics requests. SimpMusic receives the video ID. LRCLIB receives the cleaned title, artist and, when available, album and duration. Matches may differ by up to five seconds. Use **Refresh timing** to retry. Local timing takes priority.
- Click a timed line to seek. Enhanced LRC highlights words with individual timestamps. Plain lyrics scroll manually. The **Video** tab searches for clips and lets you copy a link.
- In the player, select **0.75×**, **1×**, **1.25×** or **1.5×**. This also changes pitch. Outside private sessions, tracks longer than 15 minutes have individual bookmarks. Finish the track to clear its bookmark.
- In the Studio LRC editor, put your own translation after ` // ` on the same timed line. Toggle it with **Aa** in Lyrics. Click a timed line to seek. Escape exits full screen. Closing normally saves the position for the next manual start, except in private sessions and the last two seconds.
- Each of the three profile slots uses its own state and Google sign-in. Switching restarts the app. Profiles 2 and 3 use separate data directories beneath `%LOCALAPPDATA%\NkShawa\Profiles`. These are not security boundaries between users of the same Windows account.

## First run

Extract the entire archive and launch `NkShawa-Ripple.exe`. Keep `bridge.py`, `scrobble.py`, `studio_tools.py`, `services.py` and `runtime\python.exe` in the same folder structure. When upgrading, close the previous version and extract the update into a separate folder. Both versions use the same Windows profile.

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

### Library and playlists

Open **⋯ → YouTube Music · Library** next to a song to save it, remove it from your library, give it a thumbs-down or clear its rating. These actions affect the signed-in YouTube Music account. Some tracks lack library controls.

Choose **⋯ → Add to playlist** and select **YouTube Music** or **NkShawa**. New YouTube Music playlists are private. When signed in, check the destination before selecting **Create**. NkShawa playlists stay on this PC.

For a YouTube Music playlist you own, use **⋯** in the header to rename it. Open the library menu on a track to move it to the top or remove it. If a track appears more than once, NkShawa skips those edits to avoid changing the wrong copy. If the service does not confirm an edit, refresh before trying again.

### If your library disappears

- Wait for sign-in to finish restoring. Check your network, then use **Settings → YouTube Music account → Check connection** to reload your session and likes.
- If Google no longer accepts the session, choose **Sign in again**. You can keep the previous session until the new one connects.
- **Disconnect Google** removes the saved login from this Windows profile. Your YouTube Music likes remain in your account.
- If the app cannot confirm a like, refresh **Liked music** before trying again. The service may have received the change before the connection dropped.

<a id="scrobbling"></a>

## Scrobbling and private sessions

Scrobbling records the songs you play in your music profile. It is off by default. Open the settings ring, choose **Scrobbling** and connect ListenBrainz.

- **ListenBrainz**. Copy your personal token from [ListenBrainz settings](https://listenbrainz.org/settings/), paste it in the token field and choose **Connect**.

Starting with the next song, connected services receive Now Playing updates. For listening history, NkShawa needs a title, artist and known duration over 30 seconds. Listen for half the track or four minutes, whichever comes first. Pauses and seeking add no time. Radio broadcasts are excluded.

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
