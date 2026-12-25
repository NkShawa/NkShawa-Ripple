<p align="center">
  <a href="../../CHANGELOG.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/CHANGELOG.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/CHANGELOG.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/CHANGELOG.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="CHANGELOG.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de-active.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/CHANGELOG.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/CHANGELOG.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/CHANGELOG.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/CHANGELOG.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/CHANGELOG.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Startseite</a> ·
  <a href="Guide.md">Handbuch</a> ·
  <a href="BUILD.md">Kompilieren</a> ·
  <a href="LANGUAGES.md">Sprachen</a>
</p>

# Änderungen

## [9.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v9.0.0)

Die Versionen nach 8.1.4 waren Testversionen. 9.0.0 vereint die Änderungen am Player, an synchronisierten Liedtexten und an der Mediathek.

[English](../../CHANGELOG.md) · [Українська](../uk/CHANGELOG.md)

## [8.1.4 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.4)

- In den Einstellungen lassen sich [Last.fm, ListenBrainz oder beide Dienste](Guide.md#scrobbling) verbinden. Private Sitzungen pausieren Scrobbling, Discord-Status, lokalen Verlauf und Statistik.
- Die Warteschlange zeigt die Gesamtdauer. Sie lässt sich als Playlist speichern, von Duplikaten befreien und leeren. Die letzte Bereinigung ist umkehrbar. Der Timer kann die Wiedergabe am Titelende stoppen.

## [8.1.3 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.3)

- Senderlogos erscheinen in Suche, Verzeichnis, Wiedergabeleiste und Miniplayer. Bei fehlendem Bild bleibt das Radiosymbol oder das Länderkürzel sichtbar. [Hintergrundladen und Cache](Guide.md#radio)
- Im Miniplayer kannst du die Lautstärke ändern, die Übertragung stoppen und zum Hauptfenster zurückkehren.

## [8.1.2 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.2)

- Die [gemeinsame Suche](Guide.md#radio) trennt Musik und Sender mit Filtern und Trefferzahlen. Sender lassen sich nach Namen suchen und im Verzeichnis öffnen. Sie bleiben außerhalb der Warteschlange.
- Exakte Treffer stehen oben. Die App speichert aktuelle Suchen kurzzeitig, verwirft veraltete Antworten und zeigt Musik auch bei Ausfall des Senderverzeichnisses.

## [8.1.1 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.1)

- Land, Sprache, Codec und Bitrate ersetzen ungeprüfte Tags von Radio Browser. Die Schaltfläche von Radio Bayraktar öffnet die offizielle Website ohne automatische Wiedergabe.

## [8.1.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.0)

- Beim ersten Start stehen [85 Sprach- und Schriftvarianten](LANGUAGES.md), die optionale Google-Anmeldung und eine Einführung bereit. Englisch ist voreingestellt. Belarusisch zeigt die weiß-rot-weiße Flagge, beide krimtatarischen Schriften die goldene Tamga auf Blau.
- Neu sind die Suche über Radio Browser, Einträge für Musiksender und die Wiedergabe unterstützter Nachrichten- und Wortprogramme. Tests prüfen Übersetzungen, Suche sowie Start und Stopp einer lokalen Übertragung.

## [8.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.0.0)

Erste Version für Windows x64 in diesem Repository.

- Likes in YouTube Music bleiben beim Titelwechsel dem ursprünglichen Titel zugeordnet. Das Limit von 250 Titeln entfällt. Lokale Favoriten bleiben getrennt. Bei vorübergehenden Lesefehlern lädt die App das Profil erneut. Die Einstellungen bieten Verbindungsprüfung, erneute Anmeldung und Trennung von Google.
- Slint-Oberfläche mit Designs, Coverhintergründen, Fluid-Animationen, Warteschlange und Miniplayer. Im Studio gibt es AI DJ, Überblendung, LRC-Editor und Statistik. Dazu kommen Discord Rich Presence, Netzwerkfernbedienung und Windows-Tastenkürzel.
- Das ZIP enthält Python und ein ukrainisches Handbuch. Die Prüfsumme liegt separat vor. Der Quellcode umfasst Slint-Ressourcen, Tests und das Paketskript. Den Python-Pfad für Hybrid Demucs setzt du mit `NKSHAWA_STUDIO_PYTHON`.
