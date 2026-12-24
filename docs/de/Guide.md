<p align="center">
  <a href="../../Guide.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/Guide.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/Guide.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/Guide.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="Guide.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de-active.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/Guide.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/Guide.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/Guide.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/Guide.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/Guide.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Startseite</a> ·
  <a href="BUILD.md">Kompilieren</a> ·
  <a href="CHANGELOG.md">Änderungen</a> ·
  <a href="LANGUAGES.md">Sprachen</a>
</p>

# Handbuch für NkShawa Ripple

## Erste Schritte

Entpacke das gesamte Archiv und starte **NkShawa-Ripple.exe**. Lass `bridge.py`, `scrobble.py` und den Ordner `runtime` neben der Programmdatei. Python ist enthalten.

Beende vor dem Aktualisieren den Player. Entpacke die neue Version in einen eigenen Ordner. Beide Versionen verwenden dasselbe Windows-Profil.

Wähle die [Sprache der Oberfläche](LANGUAGES.md). Englisch ist voreingestellt. Melde dich für deine Mediathek mit Google an oder fahre als Gast fort. Über den Ring oben rechts kannst du die Sprache ändern und die Einführung wiederholen.

Probiere die Sprachcodes `uk`, `be` und `crh` aus. Letzterer zeigt beide krimtatarischen Schriften an. Wenn die Mediathek bereits verbunden ist, brauchst du dich nicht erneut anzumelden.

Öffne die Suche mit **/**. Über **⋯** stellst du einen Titel an den Anfang oder ans Ende der Warteschlange. Erstelle auf dem PC eine Playlist und füge dort über dasselbe Menü Titel hinzu.

<a id="radio"></a>

## Musik und Radio finden

Drücke **Strg + K**, gib einen Titel, Interpreten oder Sendernamen ein und drücke die **Eingabetaste**. Unter **Alle** stehen die Sender über der Musik. Mit **Musik** und **Radio** filterst du die Liste. **Alle abspielen** fügt nur Musik zur Warteschlange hinzu.

Suche nach dem Sendernamen. Bei gleichzeitigen Musiktreffern siehst du oben bis zu zwei Senderkarten. **Radio** neben der Suche öffnet das Verzeichnis. Die Leiste regelt die Lautstärke, die quadratische Taste stoppt die Übertragung.

Klicke auf eine Senderkarte, um den Eintrag zu öffnen. Senderlogos erscheinen in der Suche und im Verzeichnis, während der Wiedergabe auch unten und im Miniplayer. Unterstützte Nachrichten- und Wortprogramme kannst du live hören. Für Musiksender gibt es Verzeichniseinträge. Bei Radio Bayraktar führt eine Schaltfläche zur Website des Senders.

Erst nach Bestätigung geht die Suche an YouTube Music und [Radio Browser][rb]. Die Filter ändern die Ansicht. Die Sendersuche nutzt die ersten 96 Zeichen. Sie überspringt Eingaben unter zwei Zeichen, mit `www.` am Anfang oder mit `/`, `\` oder `@`. Bis zu 20 Anfragen bleiben zwei Minuten gespeichert. Aktualisieren umgeht den Cache.

Beim Scrollen lädt die App Logos per HTTPS. Der Bildserver sieht die IP-Adresse, erhält aber weder Suchbegriffe noch Google-Zugangsdaten. Nach sieben Tagen kann der Covercache die Logos beim nächsten Abruf erneuern. Fehlt ein Bild, erscheint das Radiosymbol, ein Ländercode oder FM. Das Verzeichnis erfordert kein Google-Konto. Beim Hören verbindet sich Windows mit dem Sender, teils per unverschlüsseltem HTTP.

<a id="account"></a>

## Anmeldung und Likes

Verbinde YouTube Music in den Einstellungen und melde dich mit Google an. Öffne die mit „Gefällt mir“ markierten Titel der Mediathek. Der Ring um 👍 zeigt den Ladevorgang. Klicke im Player oder Titelmenü auf 👍. Ein zweiter Klick entfernt die Bewertung. Das Herz speichert Favoriten nur auf diesem PC.

Fehlt die Mediathek, warte auf die Sitzungswiederherstellung. Prüfe Netzwerk und Verbindung in den Kontoeinstellungen. Melde dich bei Bedarf erneut an. Das Trennen von Google löscht nur die lokale Sitzung. Aktualisiere die Liste vor einem erneuten Versuch bei fehlender Bestätigung.

<a id="scrobbling"></a>

## Scrobbling und private Sitzungen

Scrobbling ist standardmäßig deaktiviert. Verbinde in den Einstellungen einen oder beide Dienste.

- **ListenBrainz**. Kopiere das Token aus den [ListenBrainz-Einstellungen][lb], füge es ins Tokenfeld ein und klicke auf Verbinden.
- **Last.fm**. [Registriere eine Anwendung][fm]. Gib **API key** und **Shared secret** ein, verbinde das Konto, erlaube den Zugriff im Browser und bestätige im Player. Gib dort kein Passwort ein.

Ab dem nächsten Titel erhält der Dienst Titel, Interpret, Album falls bekannt, Länge und Startzeit. Für den Verlauf muss ein Stück länger als 30 Sekunden sein. Die Hälfte oder vier Minuten genügen, je nachdem, was zuerst erreicht ist. Pausen, Sprünge und Radio zählen nicht. Die [Regel von Last.fm][rule] gilt auch für [ListenBrainz][listen].

Dies gilt auch für aktivierte lokale Titel. Dein Profil kann öffentlich sein. Bei Fehlern warten bis zu 500 Einträge auf erneuten Versand. Trennen entfernt Schlüssel und ausstehende Einträge des Dienstes vom PC. Private Sitzungen verbergen den Discord-Status und pausieren Scrobbling, Verlauf und Statistik in NkShawa bis zum Ausschalten oder Neustart. Titel und Warteschlange bleiben gespeichert. Die Einstellungen für den Verlauf in YouTube Music bleiben unverändert.

## Player und Studio

Speichere die Warteschlange als Playlist, entferne Duplikate oder leere sie. Rückgängig machen ist bis zur nächsten Änderung möglich. ≥ kennzeichnet fehlende Laufzeiten. Der Stopp am Titelende hat Vorrang vor Wiederholung und Überblendung. Ein manueller Titelwechsel beendet den Timer.

Die Wellenform öffnet das Studio. AI DJ erstellt Mixe aus einem Titel, Likes oder dem Verlauf. Die letzten beiden Optionen setzen eine Anmeldung voraus. Sortiere mit den Pfeilen. Die ersetzte Warteschlange lässt sich in derselben Sitzung wiederherstellen. Das Titelradio spielt nach dem Listenende weiter.

Stelle den Equalizer ein und speichere `preset.json`. Die Überblendung dauert 1–12 Sekunden, wenn der nächste Titel bereit ist. Bei kurzen Titeln oder Wiederholung kann sie entfallen. Das Karaoke-Profil dämpft die Stereomitte und teils auch Instrumente. Für eine separate Instrumentalspur brauchst du ein [Zusatzmodell](BUILD.md#demucs).

Wähle im Karaoke-Bereich den aktuellen Titel, gib den Text zeilenweise ein und markiere beim Hören Zeilen- oder Wortanfänge. Wechsle mit − und + zwischen Zeilen. Speichere die LRC-Datei und öffne den Ordner. In den Einstellungen kannst du Fluid und Glas deaktivieren. Exportiere die Farben als `theme.json`.

## Tastenkürzel

| Tasten | Aktion |
| --- | --- |
| `/` · `Ctrl + K` | Suche |
| `Space` | Wiedergabe und Pause |
| `Esc` | Bereich schließen oder zurück |
| `Alt + M` | Miniplayer |
| `Alt + Enter` | Galerie der Karte unter dem Mauszeiger öffnen |
| `←` · `→` | Cover durchblättern |
| `Ctrl + Alt + Space` | Wiedergabe und Pause |
| `Ctrl + Alt + ← / →` | Vorheriger oder nächster Titel |
| `Ctrl + Alt + ↑ / ↓` | Lautstärke |
| `Ctrl + Alt + M` | Miniplayer |

Globale Tastenkürzel funktionieren, wenn Windows sie registrieren kann und sie frei sind.

## Konten und Datenschutz

Discord Rich Presence zeigt den aktuellen Titel. Lokale Titel, Cover und Pausenstatus kannst du ausblenden. Verbinde dein Handy mit demselben privaten IPv4-Netz, dem du vertraust. Öffne die angezeigte Adresse und gib den Code ein. Die HTTP-Sitzung dauert bis zu 30 Minuten. Halte Adresse und Code geheim.

Die standardmäßig deaktivierte Dateisuche durchsucht die Musik- und Importordner. Für Coverabfragen gehen Titel und Interpreten an YouTube Music. Den Profilordner findest du unter `%LOCALAPPDATA%\NkShawa\Native8`.

| Datei oder Ordner | Inhalt |
| --- | --- |
| `listening.bin` · `google.bin` | Scrobbling-Schlüssel, ausstehende Einträge und Google-Anmeldung, geschützt durch Windows DPAPI |
| `AuthBrowser` | Eigenes Browserprofil zur Anmeldung |
| `state.json` · `studio-library.json` | Einstellungen, Warteschlange, Playlists und Verlauf |
| `catalog.sqlite3` · `Covers` · `AudioCache` | Cache für Katalog, Cover und Audio |
| `Studio` · `Import` | Liedtexte, Klangeinstellungen, Statistiken, Designs, Exporte und Importdateien |

Nenne im Fehlerbericht die Versionen von NkShawa und Windows, die Schritte und die bereinigte Fehlermeldung. Veröffentliche keine Profildaten, Cookies, Anfrageheader oder Zugangscodes.

[rb]: https://api.radio-browser.info/
[lb]: https://listenbrainz.org/settings/
[fm]: https://www.last.fm/api/account/create
[rule]: https://www.last.fm/api/scrobbling
[listen]: https://listenbrainz.readthedocs.io/en/latest/users/api/core.html
