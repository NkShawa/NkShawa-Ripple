<p align="center">
  <a href="../BUILD.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/BUILD.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/BUILD.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="BUILD.md" title="Polski"><img alt="Polski" src="../buttons/pl-active.svg" width="86" height="32"></a>
  <a href="../de/BUILD.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/BUILD.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/BUILD.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/BUILD.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/BUILD.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/BUILD.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Strona główna</a> ·
  <a href="Guide.md">Poradnik</a> ·
  <a href="CHANGELOG.md">Historia zmian</a> ·
  <a href="LANGUAGES.md">Języki</a>
</p>

# Kompilacja NkShawa Ripple dla Windows x64

Repozytorium zawiera interfejs Slint, odtwarzacz w Rust, moduł katalogu w Pythonie, zasoby i testy. [Pobierz gotową wersję][release]

## 1. Narzędzia

- Zainstaluj Git, PowerShell i stabilną wersję Rust x64 z Cargo.
- Dla MSVC potrzebujesz Visual Studio Build Tools z C++ i Windows SDK. Dla GNU dodaj MinGW-w64, GCC, `windres` i `ar` do `PATH`.
- Skopiuj folder `runtime` z wydania i pomiń krok 3 lub przygotuj CPython 3.15 x64 z pip i zgodny pakiet osadzony dla Windows. Wydanie używa CPython 3.15.2.

## 2. Kompilacja w PowerShell

```powershell
git clone https://github.com/NkShawa/NkShawa-Ripple.git
Set-Location NkShawa-Ripple
cargo build --release --locked
```

`target\release\NkShawa.exe` · Skrypt kompiluje interfejs Slint oraz osadza słowniki, flagi, ikonę i manifest Windows. Nie zapisuj lokalnych ścieżek narzędzi w Git.

## 3. Środowisko katalogu

Rozpakuj CPython Embedded do pustego folderu `runtime` w katalogu głównym projektu. Sprawdź ścieżkę `runtime\python.exe`. Polecenie `py -3.15` uruchamia pełną wersję Pythona z pip.

```powershell
@('python315.zip', '.', 'packages') | Set-Content -Encoding ascii runtime\python315._pth
py -3.15 -m pip install --no-compile --no-deps --target runtime\packages -r requirements.txt
.\runtime\python.exe -I -B -X utf8 -c "import requests, mutagen, ytmusicapi, yt_dlp"
```

## 4. Testy i pakowanie

```powershell
cargo test --release --locked
.\runtime\python.exe -I -B -X utf8 -m unittest discover -s tests -v
.\runtime\python.exe -I -B -X utf8 scripts\package.py --exe target\release\NkShawa.exe --runtime runtime
Get-FileHash -Algorithm SHA256 dist\*.zip
Get-Content dist\SHA256SUMS.txt
```

Skrypt sprawdza strukturę i zależności, odczytuje wersję z `Cargo.toml`, tworzy i sprawdza ZIP. Jeśli ustawiono `CARGO_TARGET_DIR`, podaj rzeczywistą ścieżkę w `--exe`.

Testy na profilach tymczasowych sprawdzają polubienia, zmianę konta, błędy sieci, scrobbling, wyszukiwanie stacji i pamięć podręczną. Rust sprawdza też [słowniki i flagi](LANGUAGES.md). Domyślnie pomijane są trzy testy.

| Test | Jak uruchomić |
| --- | --- |
| `silent_local_station` | Urządzenie audio Windows i cisza z lokalnego serwera. `cargo test --release --locked silent_local_station -- --ignored` |
| `silent_transport` | Ustaw `NK_TEST_FILE` na własny plik audio dłuższy niż osiem sekund. |
| `desktop_ready` | Najpierw uruchom Discord Desktop. |

Funkcja `lab` służy do testowania interfejsu i blokuje wysyłanie polubień. Wyłącz ją w wydaniu.

## 5. Kontrola archiwum

Porównaj SHA-256 z `SHA256SUMS.txt` i rozpakuj ZIP do nowego folderu. Sprawdź jego zawartość.

`NkShawa-Ripple.exe` · `bridge.py` · `scrobble.py` · `requirements.txt` · `Guide.md` · `docs/uk/Guide.md` · `docs/buttons/` · `licenses/flag-icons.txt` · `runtime`

Sprawdź odtwarzacz, menu utworu, studio i ustawienia. Po ponownym uruchomieniu sprawdź połączenie z kontem. Pomiń prywatną muzykę, dane przeglądarki, projekty studia i `%LOCALAPPDATA%\NkShawa`.

<a id="demucs"></a>

## Hybrid Demucs

Opcjonalny moduł do wydzielania podkładu z własnego nagrania. Wymaga osobnego środowiska Python 3.11 lub nowszego z obsługą `torchaudio.models.hdemucs_high` (`av`, `numpy`, `torch`, `torchaudio`).

Ustaw pełną ścieżkę Pythona w `NKSHAWA_STUDIO_PYTHON` albo użyj `studio-runtime\Scripts\python.exe`. Umieść `hdemucs_high_trained.pt` obok programu. Model i jego zależności nie wchodzą w skład ZIP.

[SHA-256](../../src/separate.py) · `a004b2790d73ffeaa535db458a1a79b539dfdbafBccc31f275d07e632ebd7816`

## Komunikacja z katalogiem

`runtime\python.exe -I -B -X utf8 bridge.py`

Rust uruchamia katalog jako proces potomny. Każdy wiersz zawiera jeden obiekt JSON w UTF-8. `ratings` odczytuje identyfikatory, `rating` zmienia polubienie. Odpowiedzi są sprawdzane według utworu, żądania i sesji. Ponawiane są wyłącznie odczyty.

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
