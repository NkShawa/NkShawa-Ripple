<p align="center">
  <a href="../BUILD.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/BUILD.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/BUILD.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/BUILD.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/BUILD.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/BUILD.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/BUILD.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="BUILD.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be-active.svg" width="132" height="32"></a>
  <a href="../crh/BUILD.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/BUILD.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Галоўная</a> ·
  <a href="Guide.md">Дапаможнік</a> ·
  <a href="CHANGELOG.md">Змены</a> ·
  <a href="LANGUAGES.md">Мовы</a>
</p>

# NkShawa Ripple · Windows x64

[Спампаваць гатовую зборку][release]

## 1. Інструменты

Усталюй Git, PowerShell і стабільную версію Rust x64 з Cargo. Для MSVC патрэбныя Visual Studio Build Tools з C++ і Windows SDK. Для GNU дадай у `PATH` MinGW-w64, GCC, `windres` і `ar`.

## 2. PowerShell

```powershell
git clone https://github.com/NkShawa/NkShawa-Ripple.git
Set-Location NkShawa-Ripple
cargo build --release --locked
```

Вынік зборкі — `target\release\NkShawa.exe`. Інтэрфейс Slint, слоўнікі і сцягі ўбудоўваюцца падчас зборкі.

## 3. Python

Калі ты скапіраваў папку `runtime` з выпуску, пераходзь да кроку 4. Інакш распакуй CPython Embedded 3.15 x64 у пустую папку `runtime` у корані праекта. Для `py -3.15` патрэбны поўны Python з pip. У выпуску выкарыстоўваецца 3.15.2.

```powershell
@('python315.zip', '.', 'packages') | Set-Content -Encoding ascii runtime\python315._pth
py -3.15 -m pip install --no-compile --no-deps --target runtime\packages -r requirements.txt
.\runtime\python.exe -I -B -X utf8 -c "import requests, mutagen, ytmusicapi, yt_dlp"
```

## 4. Тэсты і ўпакоўка

```powershell
cargo test --release --locked
.\runtime\python.exe -I -B -X utf8 -m unittest discover -s tests -v
.\runtime\python.exe -I -B -X utf8 scripts\package.py --exe target\release\NkShawa.exe --runtime runtime
Get-FileHash -Algorithm SHA256 dist\*.zip
Get-Content dist\SHA256SUMS.txt
```

Скрыпт правярае залежнасці, чытае версію з `Cargo.toml` і стварае ZIP. Калі зададзены `CARGO_TARGET_DIR`, перадай шлях да праграмы праз `--exe`. Для выпуску выключы `lab`.

| Тэст | Умовы запуску |
| --- | --- |
| `silent_local_station` | Прылада гуку Windows і цішыня з лакальнага сервера |
| `silent_transport` | `NK_TEST_FILE` — уласны аўдыяфайл даўжэйшы за 8 секунд |
| `desktop_ready` | Запусці Discord Desktop |

## 5. ZIP

Звер SHA-256 з `SHA256SUMS.txt`. Распакуй архіў у новую папку і правер склад. Профіль Windows, асабістыя запісы і праекты студыі пакінь па-за архівам.

`NkShawa-Ripple.exe` · `bridge.py` · `scrobble.py` · `requirements.txt` · `Guide.md` · `docs/uk/Guide.md` · `docs/buttons/` · `licenses/flag-icons.txt` · `runtime`

<a id="demucs"></a>

## Hybrid Demucs

Дадатковы модуль для вылучэння інструментальнай часткі ўласнага запісу. Патрэбна асобнае асяроддзе Python 3.11 або навейшае з пакетамі `av`, `numpy`, `torch` і `torchaudio`. Выкарыстай `studio-runtime\Scripts\python.exe` або задай шлях у `NKSHAWA_STUDIO_PYTHON`. Змясці `hdemucs_high_trained.pt` побач з праграмай. Мадэль не ўваходзіць у ZIP.

[SHA-256](../../src/separate.py) · `a004b2790d73ffeaa535db458a1a79b539dfdbafBccc31f275d07e632ebd7816`

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
