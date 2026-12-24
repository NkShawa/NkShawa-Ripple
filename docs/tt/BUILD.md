<p align="center">
  <a href="../BUILD.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/BUILD.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/BUILD.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/BUILD.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/BUILD.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/BUILD.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/BUILD.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/BUILD.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/BUILD.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="BUILD.md" title="Татарча"><img alt="Татарча" src="../buttons/tt-active.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Баш бит</a> ·
  <a href="Guide.md">Кулланма</a> ·
  <a href="CHANGELOG.md">Үзгәрешләр</a> ·
  <a href="LANGUAGES.md">Телләр</a>
</p>

# NkShawa Ripple · Windows x64

[Әзер җыелманы йөкләп алу][release]

## 1. Кораллар

Git, PowerShell һәм Cargo белән бергә Rust x64 тотрыклы версиясен урнаштырыгыз. MSVC өчен Visual Studio Build Tools, C++ һәм Windows SDK кирәк. GNU өчен `PATH` эченә MinGW-w64, GCC, `windres` һәм `ar` өстәгез.

## 2. PowerShell

```powershell
git clone https://github.com/NkShawa/NkShawa-Ripple.git
Set-Location NkShawa-Ripple
cargo build --release --locked
```

Җыю нәтиҗәсе — `target\release\NkShawa.exe` файлы. Slint интерфейсы, сүзлекләр һәм байраклар җыю вакытында кушымтага кертелә.

## 3. Python

Чыгарылыштан `runtime` папкасын күчергән булсагыз, 4 нче адымга күчегез. Югыйсә CPython Embedded 3.15 x64 архивын проектның төп папкасындагы буш `runtime` папкасына ачыгыз. `py -3.15` өчен pip белән тулы Python кирәк. Чыгарылышта 3.15.2 кулланыла.

```powershell
@('python315.zip', '.', 'packages') | Set-Content -Encoding ascii runtime\python315._pth
py -3.15 -m pip install --no-compile --no-deps --target runtime\packages -r requirements.txt
.\runtime\python.exe -I -B -X utf8 -c "import requests, mutagen, ytmusicapi, yt_dlp"
```

## 4. Сынаулар һәм төрү

```powershell
cargo test --release --locked
.\runtime\python.exe -I -B -X utf8 -m unittest discover -s tests -v
.\runtime\python.exe -I -B -X utf8 scripts\package.py --exe target\release\NkShawa.exe --runtime runtime
Get-FileHash -Algorithm SHA256 dist\*.zip
Get-Content dist\SHA256SUMS.txt
```

Скрипт бәйлелекләрне тикшерә, версияне `Cargo.toml` файлыннан укый һәм ZIP ясый. `CARGO_TARGET_DIR` билгеләнгән булса, программа юлын `--exe` аша күрсәтегез. Чыгарылыш өчен `lab` мөмкинлеген сүндерегез.

| Сынау | Эшләтү шартлары |
| --- | --- |
| `silent_local_station` | Windows тавыш җайланмасы һәм җирле сервердан тынлык |
| `silent_transport` | `NK_TEST_FILE` — 8 секундтан озынрак үз аудиофайлыгыз |
| `desktop_ready` | Discord Desktop кушымтасын эшләтегез |

## 5. ZIP

SHA-256 кыйммәтен `SHA256SUMS.txt` белән чагыштырыгыз. Архивны яңа папкага ачып, эчтәлеген тикшерегез. Windows профилен, шәхси язмаларны һәм студия проектларын архивка кертмәгез.

`NkShawa-Ripple.exe` · `bridge.py` · `scrobble.py` · `requirements.txt` · `Guide.md` · `docs/uk/Guide.md` · `docs/buttons/` · `licenses/flag-icons.txt` · `runtime`

<a id="demucs"></a>

## Hybrid Demucs

Бу өстәмә модуль үз язмагыздан музыка өлешен аера. `av`, `numpy`, `torch` һәм `torchaudio` пакетлары белән аерым Python 3.11 яки яңарак мохит кирәк. `studio-runtime\Scripts\python.exe` файлын кулланыгыз яки юлны `NKSHAWA_STUDIO_PYTHON` аша билгеләгез. `hdemucs_high_trained.pt` файлын программа янына куегыз. Модель ZIP архивына керми.

[SHA-256](../../src/separate.py) · `a004b2790d73ffeaa535db458a1a79b539dfdbafBccc31f275d07e632ebd7816`

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
