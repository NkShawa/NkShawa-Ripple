<p align="center"><img src="../../assets/icon.png" width="84" alt="NkShawa"></p>
<h1 align="center">NkShawa · Ripple 9.0.0</h1>
<p align="center">
  <a href="../../README.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/README.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/README.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/README.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="README.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de-active.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/README.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/README.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/README.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/README.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/README.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">Musikplayer für Windows x64, entwickelt mit Rust und Slint</p>
<p align="center"><a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest"><strong>Für Windows herunterladen</strong></a></p>
<p align="center">
  <a href="Guide.md">Handbuch</a> ·
  <a href="BUILD.md">Kompilieren</a> ·
  <a href="CHANGELOG.md">Änderungen</a> ·
  <a href="LANGUAGES.md">Sprachen</a>
</p>

![Startseite mit Player, Warteschlange und Empfehlungen](../home.png)

Durchsuche deine YouTube Music-Mediathek, stelle mit AI DJ eine Warteschlange zusammen und passe im Studio den Klang an. Radiosender findest du über ihren Namen. Der Player läuft in einem eigenen Fenster. Zur Anmeldung bei Google öffnet sich ein separates Browserfenster.

## Erste Schritte

1. Lade die Datei **windows-x64.zip** und `SHA256SUMS.txt` aus der [neuesten Version][release] herunter. Das Paket ist nicht digital signiert. Vergleiche die SHA-256-Prüfsumme des Archivs mit dem veröffentlichten Wert.
2. Entpacke das gesamte Archiv und starte **NkShawa-Ripple.exe**. Lass `bridge.py`, `scrobble.py` und den Ordner `runtime` neben der Programmdatei. Python ist enthalten.
3. Wähle die [Sprache der Oberfläche](LANGUAGES.md). Englisch ist voreingestellt. Melde dich für deine Mediathek mit Google an oder fahre als Gast fort. Über den Ring oben rechts kannst du die Sprache ändern und die Einführung wiederholen.

<details>
<summary>Sprachauswahl ansehen</summary>

![Sprachsuche mit Eigenbezeichnungen, Flaggen und englischen Namen](../setup.png)

</details>

## Musik und Radio finden

Drücke **Strg + K**, gib einen Titel, Interpreten oder Sendernamen ein und drücke die **Eingabetaste**. Unter **Alle** stehen die Sender über der Musik. Mit **Musik** und **Radio** filterst du die Liste. **Alle abspielen** fügt nur Musik zur Warteschlange hinzu.

![Getrennte Suchergebnisse für Radio und Musik](../search.png)

Klicke auf eine Senderkarte, um den Eintrag zu öffnen. Senderlogos erscheinen in der Suche und im Verzeichnis, während der Wiedergabe auch unten und im Miniplayer. Unterstützte Nachrichten- und Wortprogramme kannst du live hören. Für Musiksender gibt es Verzeichniseinträge. Bei Radio Bayraktar führt eine Schaltfläche zur Website des Senders.

<details>
<summary>Senderverzeichnis</summary>

![Senderverzeichnis](../radio.png)

</details>

## Den Player einrichten

| Aufgabe | So geht’s |
| --- | --- |
| In YouTube Music mit „Gefällt mir“ markieren | Klicke im Player auf 👍. Erneutes Klicken entfernt die Bewertung. Die Liste findest du in der Mediathek. |
| Auf diesem PC speichern | Das Herz speichert Favoriten in NkShawa. Deine Google-Bewertungen bleiben unverändert. |
| Gehörte Titel erfassen | Verbinde unter **Einstellungen → Scrobbling** [Last.fm oder ListenBrainz](Guide.md#scrobbling). |
| Warteschlange bearbeiten | Speichere eine Playlist, entferne Duplikate, leere die Liste oder mache die letzte Bereinigung rückgängig. |
| Mix zusammenstellen | Wähle in **Studio → AI DJ** einen Titel, deine Likes oder den Verlauf und sortiere das Ergebnis vor dem Ersetzen der Warteschlange. |
| Klang anpassen | Wähle im Studio ein Klangprofil und stelle Equalizer und Überblenddauer ein. |
| Liedtext synchronisieren | Setze in **Studio → Karaoke** Zeitmarken für Zeilen und Wörter und speichere die LRC-Datei. |
| Aussehen | Über den Ring erreichst du Designs, OLED-Modus, Fluid-Animationen, Milchglas und Coverformen. |
| Andere Geräte | Aktiviere die Handy-Fernbedienung in einem vertrauenswürdigen privaten Netz. Discord Rich Presence hat eigene Datenschutzeinstellungen. |

![Studio · AI DJ](../studio.png)

*Die Bilder zeigen ein Demoprofil mit fiktiven Titeln und Sendern sowie generierten Covern.*

## Konten und Datenschutz

- NkShawa nutzt die inoffizielle Bibliothek `ytmusicapi`. Die Verfügbarkeit von Katalog und Liedtexten kann variieren. [Hilfe bei fehlender Mediathek](Guide.md#account)
- Die abgeschickte Suche geht an YouTube Music und für Sender an [Radio Browser][rb]. [Details](Guide.md#radio)
- Die lokale Dateisuche ist standardmäßig aus. Halte den Profilordner privat. Speicherort unter Windows ist `%LOCALAPPDATA%\NkShawa\Native8`.

## Für Entwickler

[Kompilieren und testen](BUILD.md) · [Übersetzungen prüfen](LANGUAGES.md) · [Hybrid Demucs einrichten](BUILD.md#demucs)

| Quellcode | Aufgabe |
| --- | --- |
| [ui/app.slint](../../ui/app.slint) · [assets](../../assets) | Oberfläche, Animationen und Windows-Ressourcen |
| [src/main.rs](../../src/main.rs) | Navigation, Warteschlange und Übergänge |
| [src/audio.rs](../../src/audio.rs) · [src/effects.rs](../../src/effects.rs) | Audioausgabe und Klangverarbeitung |
| [src/bridge.rs](../../src/bridge.rs) · [bridge.py](../../bridge.py) | Katalog und JSON-Nachrichten |
| [src/language.rs](../../src/language.rs) · [locales](../../locales) | Sprachauswahl, Wörterbücher und Suche |
| [src/broadcast.rs](../../src/broadcast.rs) · [tests/test_stations.py](../../tests/test_stations.py) | Senderliste, Livestatus und Adressprüfung |
| [src/ratings.rs](../../src/ratings.rs) | Bewertungen und Sitzungsprüfung |
| [src/listening.rs](../../src/listening.rs) · [scrobble.py](../../scrobble.py) | Last.fm · ListenBrainz |
| [src/studio.rs](../../src/studio.rs) | Mixe, Klang, Karaoke, Designs und Statistik |
| [src/discord.rs](../../src/discord.rs) · [src/remote.rs](../../src/remote.rs) | Discord-Status und Fernbedienung im Netzwerk |
| [tests](../../tests) · [scripts](../../scripts) | Tests und Windows-Paketierung |

Abhängigkeitsversionen · [Cargo.lock](../../Cargo.lock) · [requirements.txt](../../requirements.txt)

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
[rb]: https://api.radio-browser.info/
