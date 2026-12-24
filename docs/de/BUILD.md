<p align="center">
  <a href="../BUILD.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/BUILD.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/BUILD.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/BUILD.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="BUILD.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de-active.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/BUILD.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/BUILD.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/BUILD.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/BUILD.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/BUILD.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Startseite</a> ·
  <a href="Guide.md">Handbuch</a> ·
  <a href="CHANGELOG.md">Änderungen</a> ·
  <a href="LANGUAGES.md">Sprachen</a>
</p>

# NkShawa Ripple für Windows x64 kompilieren

Das Repository enthält die Slint-Oberfläche, den Rust-Player, den Python-Katalogdienst, Ressourcen und Tests. [Fertige Version herunterladen][release]

## 1. Werkzeuge

- Installiere Git, PowerShell und eine stabile Rust-Version für x64 mit Cargo.
- Für MSVC brauchst du Visual Studio Build Tools mit C++ und Windows SDK. Für GNU füge MinGW-w64, GCC, `windres` und `ar` zu `PATH` hinzu.
- Kopiere den Ordner `runtime` aus der Veröffentlichung und überspringe Schritt 3 oder richte CPython 3.15 x64 mit pip und passendem Windows Embedded Package ein. Das Paket verwendet CPython 3.15.2.

## 2. Kompilieren in PowerShell

```powershell
git clone https://github.com/NkShawa/NkShawa-Ripple.git
Set-Location NkShawa-Ripple
cargo build --release --locked
```

`target\release\NkShawa.exe` · Das Buildskript kompiliert die Slint-Oberfläche und bettet Wörterbücher, Flaggen, Symbol und Windows-Manifest ein. Halte lokale Werkzeugpfade aus Git heraus.

## 3. Laufzeitumgebung für den Katalog

Entpacke CPython Embedded in einen leeren Ordner `runtime` im Projektstamm. Prüfe den Pfad `runtime\python.exe`. Der Befehl `py -3.15` startet die vollständige Python-Installation mit pip.

```powershell
@('python315.zip', '.', 'packages') | Set-Content -Encoding ascii runtime\python315._pth
py -3.15 -m pip install --no-compile --no-deps --target runtime\packages -r requirements.txt
.\runtime\python.exe -I -B -X utf8 -c "import requests, mutagen, ytmusicapi, yt_dlp"
```

## 4. Tests und Paketierung

```powershell
cargo test --release --locked
.\runtime\python.exe -I -B -X utf8 -m unittest discover -s tests -v
.\runtime\python.exe -I -B -X utf8 scripts\package.py --exe target\release\NkShawa.exe --runtime runtime
Get-FileHash -Algorithm SHA256 dist\*.zip
Get-Content dist\SHA256SUMS.txt
```

Das Skript prüft Struktur und Abhängigkeiten, liest die Version aus `Cargo.toml`, erstellt das ZIP und prüft es. Bei gesetztem `CARGO_TARGET_DIR` gib den tatsächlichen Pfad mit `--exe` an.

Die Tests nutzen temporäre Profile für Likes, Kontowechsel, Netzwerkfehler, Scrobbling, Sendersuche und Cache. Rust prüft auch [Wörterbücher und Flaggen](LANGUAGES.md). Drei Tests werden standardmäßig übersprungen.

| Test | Ausführung |
| --- | --- |
| `silent_local_station` | Windows-Audiogerät und Stille von einem lokalen Server. `cargo test --release --locked silent_local_station -- --ignored` |
| `silent_transport` | Setze `NK_TEST_FILE` auf eine eigene Audiodatei von mehr als acht Sekunden. |
| `desktop_ready` | Starte zuerst Discord Desktop. |

Die Funktion `lab` dient UI-Tests und blockiert echte Bewertungen. Lass sie für öffentliche Builds ausgeschaltet.

## 5. Archiv prüfen

Vergleiche SHA-256 mit `SHA256SUMS.txt` und entpacke das ZIP in einen neuen Ordner. Prüfe den Inhalt.

`NkShawa-Ripple.exe` · `bridge.py` · `scrobble.py` · `requirements.txt` · `Guide.md` · `docs/uk/Guide.md` · `docs/buttons/` · `licenses/flag-icons.txt` · `runtime`

Teste Player, Titelmenü, Studio und Einstellungen. Prüfe die Kontoverbindung nach dem Neustart. Entferne persönliche Musik, Browserprofile und Studioprojekte aus dem Paket. Das gilt auch für `%LOCALAPPDATA%\NkShawa`.

<a id="demucs"></a>

## Hybrid Demucs

Das optionale Modul trennt die Instrumentalspur eigener Aufnahmen. Verwende eine separate Umgebung mit Python ab 3.11 und Unterstützung für `torchaudio.models.hdemucs_high` (`av`, `numpy`, `torch`, `torchaudio`).

Setze `NKSHAWA_STUDIO_PYTHON` auf den vollständigen Python-Pfad oder nutze `studio-runtime\Scripts\python.exe`. Lege `hdemucs_high_trained.pt` neben die Anwendung. Das ZIP enthält weder das Modell noch seine zusätzlichen Abhängigkeiten.

[SHA-256](../../src/separate.py) · `a004b2790d73ffeaa535db458a1a79b539dfdbafBccc31f275d07e632ebd7816`

## Kommunikation mit dem Katalog

`runtime\python.exe -I -B -X utf8 bridge.py`

Rust startet den Katalog als Unterprozess. Jede Zeile enthält ein JSON-Objekt in UTF-8. `ratings` liest IDs, `rating` ändert eine Bewertung. Antworten werden mit Titel, Anfrage und Sitzung abgeglichen. Nur Lesezugriffe werden wiederholt.

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
