<p align="center">
  <a href="../BUILD.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/BUILD.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="BUILD.md" title="Русский"><img alt="Русский" src="../buttons/ru-active.svg" width="103" height="32"></a>
  <a href="../pl/BUILD.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/BUILD.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/BUILD.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/BUILD.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/BUILD.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/BUILD.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/BUILD.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Главная</a> ·
  <a href="Guide.md">Руководство</a> ·
  <a href="CHANGELOG.md">История изменений</a> ·
  <a href="LANGUAGES.md">Языки</a>
</p>

# Сборка NkShawa Ripple для Windows x64

В репозитории есть интерфейс Slint, плеер на Rust, модуль каталога на Python, ресурсы и тесты. [Скачать готовую версию][release]

## 1. Инструменты

- Установи Git, PowerShell и стабильную версию Rust x64 с Cargo.
- Для MSVC нужны Visual Studio Build Tools с C++ и Windows SDK. Для GNU добавь в `PATH` MinGW-w64, GCC, `windres` и `ar`.
- Скопируй папку `runtime` из выпуска и пропусти шаг 3 или подготовь CPython 3.15 x64 с pip и соответствующий встраиваемый пакет Windows. В выпуске используется CPython 3.15.2.

## 2. Сборка в PowerShell

```powershell
git clone https://github.com/NkShawa/NkShawa-Ripple.git
Set-Location NkShawa-Ripple
cargo build --release --locked
```

`target\release\NkShawa.exe` · Скрипт сборки компилирует интерфейс Slint и встраивает словари, флаги, значок и манифест Windows. Локальные пути к инструментам не должны попадать в Git.

## 3. Среда каталога

Распакуй CPython Embedded в пустую папку `runtime` в корне проекта. Проверь путь `runtime\python.exe`. Команда `py -3.15` запускает полную версию Python с pip.

```powershell
@('python315.zip', '.', 'packages') | Set-Content -Encoding ascii runtime\python315._pth
py -3.15 -m pip install --no-compile --no-deps --target runtime\packages -r requirements.txt
.\runtime\python.exe -I -B -X utf8 -c "import requests, mutagen, ytmusicapi, yt_dlp"
```

## 4. Тесты и упаковка

```powershell
cargo test --release --locked
.\runtime\python.exe -I -B -X utf8 -m unittest discover -s tests -v
.\runtime\python.exe -I -B -X utf8 scripts\package.py --exe target\release\NkShawa.exe --runtime runtime
Get-FileHash -Algorithm SHA256 dist\*.zip
Get-Content dist\SHA256SUMS.txt
```

Скрипт проверяет структуру и зависимости, берёт версию из `Cargo.toml`, создаёт и проверяет ZIP. При заданном `CARGO_TARGET_DIR` укажи фактический путь через `--exe`.

Тесты на временных профилях проверяют лайки, смену аккаунта, ошибки сети, скробблинг, поиск станций и кеш. Rust проверяет также [словари и флаги](LANGUAGES.md). Три теста по умолчанию пропускаются.

| Тест | Порядок запуска |
| --- | --- |
| `silent_local_station` | Звуковое устройство Windows и локальный сервер с тишиной. `cargo test --release --locked silent_local_station -- --ignored` |
| `silent_transport` | Укажи в `NK_TEST_FILE` свой аудиофайл длиннее восьми секунд. |
| `desktop_ready` | Сначала запусти Discord Desktop. |

Функция `lab` предназначена для проверки интерфейса и блокирует отправку лайков. Исключи её из релизной сборки.

## 5. Проверка архива

Сверь SHA-256 с `SHA256SUMS.txt` и распакуй ZIP в новую папку. Проверь комплект файлов.

`NkShawa-Ripple.exe` · `bridge.py` · `scrobble.py` · `requirements.txt` · `Guide.md` · `docs/uk/Guide.md` · `docs/buttons/` · `licenses/flag-icons.txt` · `runtime`

Проверь плеер, меню песни, студию и настройки. После перезапуска проверь подключение аккаунта. Исключи из архива личную музыку, данные браузера, проекты студии и `%LOCALAPPDATA%\NkShawa`.

<a id="demucs"></a>

## Hybrid Demucs

Дополнительный модуль для выделения инструментальной части собственной записи. Нужна отдельная среда Python 3.11 или новее с поддержкой `torchaudio.models.hdemucs_high` (`av`, `numpy`, `torch`, `torchaudio`).

Укажи полный путь к Python в `NKSHAWA_STUDIO_PYTHON` или используй `studio-runtime\Scripts\python.exe`. Помести `hdemucs_high_trained.pt` рядом с программой. Модель и её зависимости в ZIP не входят.

[SHA-256](../../src/separate.py) · `a004b2790d73ffeaa535db458a1a79b539dfdbafBccc31f275d07e632ebd7816`

## Связь с каталогом

`runtime\python.exe -I -B -X utf8 bridge.py`

Rust запускает каталог в дочернем процессе. Каждая строка содержит один объект JSON в UTF-8. `ratings` читает идентификаторы, `rating` меняет лайк. Ответы сверяются с треком, запросом и сессией. Повторяются только операции чтения.

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
