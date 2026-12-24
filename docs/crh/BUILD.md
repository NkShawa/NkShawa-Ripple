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
  <a href="BUILD.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh-active.svg" width="137" height="32"></a>
  <a href="../tt/BUILD.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Baş saife</a> ·
  <a href="Guide.md">Qullanma</a> ·
  <a href="CHANGELOG.md">Deñişiklikler</a> ·
  <a href="LANGUAGES.md">Tiller</a>
</p>

# NkShawa Ripple · Windows x64

[Azır sürümni yüklep al][release]

## 1. Aletler

Git, PowerShell ve Cargo ile Rust x64 sabit sürümüni qurıñız. MSVC içün Visual Studio Build Tools, C++ ve Windows SDK kerek. GNU içün `PATH` içine MinGW-w64, GCC, `windres` ve `ar` qoşıñız.

## 2. PowerShell

```powershell
git clone https://github.com/NkShawa/NkShawa-Ripple.git
Set-Location NkShawa-Ripple
cargo build --release --locked
```

Derleme neticesi `target\release\NkShawa.exe` faylıdır. Slint interfeysi, luğatlar ve bayraqlar derleme vaqtında programmağa kirsetile.

## 3. Python

Sürümden `runtime` qlasörüni kopiyalağan olsañız, 4-inci adımğa keçiñiz. Aksi taqdirde CPython Embedded 3.15 x64 arhivini leyhanıñ başında boş `runtime` qlasörüne açıñız. `py -3.15` içün pip ile tam Python kerek. Sürümde 3.15.2 qullanıla.

```powershell
@('python315.zip', '.', 'packages') | Set-Content -Encoding ascii runtime\python315._pth
py -3.15 -m pip install --no-compile --no-deps --target runtime\packages -r requirements.txt
.\runtime\python.exe -I -B -X utf8 -c "import requests, mutagen, ytmusicapi, yt_dlp"
```

## 4. Testler ve paketlev

```powershell
cargo test --release --locked
.\runtime\python.exe -I -B -X utf8 -m unittest discover -s tests -v
.\runtime\python.exe -I -B -X utf8 scripts\package.py --exe target\release\NkShawa.exe --runtime runtime
Get-FileHash -Algorithm SHA256 dist\*.zip
Get-Content dist\SHA256SUMS.txt
```

Skript bağlılıqlarnı teşkere, sürümni `Cargo.toml` faylından oquy ve ZIP yarata. `CARGO_TARGET_DIR` belgilengen olsa, programma yolunı `--exe` ile kösteriñiz. Sürüm içün `lab` hususiyetini qapatıñız.

| Test | İşletüv şartları |
| --- | --- |
| `silent_local_station` | Windows ses cihazı ve yerli serverden sessizlik |
| `silent_transport` | `NK_TEST_FILE` — 8 saniyeden uzun öz ses faylıñız |
| `desktop_ready` | Discord Desktop programmasını açıñız |

## 5. ZIP

SHA-256 qıymetini `SHA256SUMS.txt` ile teñleştiriñiz. Arhivni yañı qlasörge açıp içindekilerni teşkeriñiz. Windows profilini, şahsiy yazılarnı ve studiya leyhalarını arhivge qoşmañız.

`NkShawa-Ripple.exe` · `bridge.py` · `scrobble.py` · `requirements.txt` · `Guide.md` · `docs/uk/Guide.md` · `docs/buttons/` · `licenses/flag-icons.txt` · `runtime`

<a id="demucs"></a>

## Hybrid Demucs

Bu qoşma modul öz yazıñızdan saz qısmını ayıra. `av`, `numpy`, `torch` ve `torchaudio` paketleri ile ayrı Python 3.11 ya da yañıraq muit kerek. `studio-runtime\Scripts\python.exe` faylını qullanıñız ya da yolnı `NKSHAWA_STUDIO_PYTHON` içinde belgileñiz. `hdemucs_high_trained.pt` faylını programma yanına qoyuñız. Model ZIP içine kirmey.

[SHA-256](../../src/separate.py) · `a004b2790d73ffeaa535db458a1a79b539dfdbafBccc31f275d07e632ebd7816`

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
