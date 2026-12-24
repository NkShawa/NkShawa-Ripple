<p align="center">
  <a href="../BUILD.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="BUILD.md" title="Українська"><img alt="Українська" src="../buttons/uk-active.svg" width="126" height="32"></a>
  <a href="../ru/BUILD.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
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
  <a href="README.md">На головну</a> ·
  <a href="Guide.md">Посібник</a> ·
  <a href="CHANGELOG.md">Зміни</a> ·
  <a href="LANGUAGES.md">Мови</a>
</p>

# Збірка NkShawa Ripple для Windows x64

Вихідний код містить інтерфейс Slint, Rust-плеєр, локальний модуль каталогу, ресурси й тести. Зібраний застосунок і середовище Python є в [архіві релізу](https://github.com/NkShawa/NkShawa-Ripple/releases/latest).

## 1. Підготуй інструменти

- Git, PowerShell і стабільний Rust x64 із Cargo.
- Для MSVC потрібні Visual Studio Build Tools з компонентами C++ та Windows SDK. Для GNU потрібні MinGW-w64, GCC, `windres` і `ar` у PATH. Версію 8.1.2 зібрано з Rust 1.100.0 для `x86_64-pc-windows-gnu`.
- Для створення власного каталогу `runtime` потрібні CPython 3.15 x64, pip і чистий Windows embeddable package для тієї ж версії. Реліз використовує CPython 3.15.2. Якщо є готовий архів релізу, можна взяти з нього всю теку `runtime` й пропустити крок 3.

## 2. Збери виконуваний файл

Команди нижче виконуються у PowerShell.

```powershell
git clone https://github.com/NkShawa/NkShawa-Ripple.git
Set-Location NkShawa-Ripple
cargo build --release --locked
```

Без перевизначення цільової теки Cargo результат з’явиться у `target\release\NkShawa.exe`. Файл `build.rs` компілює Slint і вбудовує іконку та маніфест Windows. Усі шляхи до локальних тулчейнів мають залишатися поза Git.

## 3. Підготуй Python для каталогу

Розпакуй чистий архів CPython Embedded у `runtime` в корені проєкту. Переконайся, що `runtime\python.exe` лежить без додаткового рівня вкладеності. У наведених командах `py -3.15` запускає повне середовище з pip.

```powershell
@('python315.zip', '.', 'packages') | Set-Content -Encoding ascii runtime\python315._pth
py -3.15 -m pip install --no-compile --no-deps --target runtime\packages -r requirements.txt
.\runtime\python.exe -I -B -X utf8 -c "import requests, mutagen, ytmusicapi, yt_dlp"
```

Для повторної збірки використовуй чисту теку, щоб не змішувати файли різних версій. Список залежностей відповідає версіям у переносному архіві.

## 4. Тести й пакування

```powershell
cargo test --release --locked
.\runtime\python.exe -I -B -X utf8 -m unittest discover -s tests -v
.\runtime\python.exe -I -B -X utf8 scripts\package.py --exe target\release\NkShawa.exe --runtime runtime
Get-FileHash -Algorithm SHA256 dist\*.zip
Get-Content dist\SHA256SUMS.txt
```

Сценарій `scripts/package.py` перевіряє структуру Python та версії пакетів, збирає ZIP і перевіряє його цілісність. Назва збірки береться з `Cargo.toml`. Якщо змінна `CARGO_TARGET_DIR` установлена, передай фактичний шлях до EXE через `--exe`.

Тести Python створюють тимчасовий профіль і підміняють клієнт сервісу. Вони перевіряють додавання і зняття лайка, затримку підтвердження, перемикання акаунтів, недоступність файлу сесії та помилки мережі без записів у справжній акаунт.

Тести радіокаталогу використовують штучні відповіді. Для звичайного пошуку окремо перевіряють точні збіги, запити з префіксом «радіо», кеш, застарілі відповіді та розділення даних музики й станцій. Також є перевірки відбору станцій і фільтрації адрес. Тест Rust перевіряє ключі, змінні підстановки та наявність прапорів для всіх [мовних варіантів](LANGUAGES.md).

Три тести Rust пропущено за замовчуванням. Для перевірки радіоплеєра Windows виконай `cargo test --release --locked silent_local_station -- --ignored`. Тест використовує локальний сервер з потоком тиші. Для `silent_transport` знадобиться змінна `NK_TEST_FILE` зі шляхом до власного аудіофайлу довше восьми секунд. Для `desktop_ready` потрібен запущений Discord Desktop. Прапорець Cargo `lab` вмикає сценарії перевірки інтерфейсу і блокує справжні запити на зміну лайків. Не використовуй його у збірці для повсякденного запуску.

## 5. Перевір готовий архів

1. Звір SHA-256 із `SHA256SUMS.txt`. Розпакуй ZIP у порожню теку.
2. Переконайся, що в корені є `NkShawa-Ripple.exe`, `bridge.py`, `scrobble.py`, `requirements.txt`, `Guide.md`, `docs/uk/Guide.md`, `docs/buttons/`, `licenses/flag-icons.txt` і `runtime`.
3. Запусти програму, відкрий меню треку, студію й налаштування. Для перевірки входу після перезапуску вибери **Перевірити з’єднання** в меню акаунта.
4. Не додавай до архіву дані з `%LOCALAPPDATA%\NkShawa`, власні каталоги музики, профіль браузера або робочі файли студії.

<a id="demucs"></a>
## Додатковий модуль Hybrid Demucs

Потрібен лише для створення інструменталу з власного запису. Використовуй сумісне середовище Python 3.11 або новіше з `av`, `numpy`, `torch` і `torchaudio`, у якому доступна функція `torchaudio.models.hdemucs_high`.

- Встанови середовище в `studio-runtime\Scripts\python.exe` відносно EXE або задай змінну `NKSHAWA_STUDIO_PYTHON` з повним шляхом до його `python.exe` перед запуском.
- Розташуй сумісний файл `hdemucs_high_trained.pt` поруч із програмою. Очікувана SHA-256 у [src/separate.py](../../src/separate.py) дорівнює `a004b2790d73ffeaa535db458a1a79b539dfdbafBccc31f275d07e632ebd7816`.
- Звичайний каталог і плеєр працюють без цього модуля. Модель і пакети для неї не включено в ZIP.

## Структура даних

Rust створює дочірній процес `runtime\python.exe -I -B -X utf8 bridge.py`. У кожному рядку стандартних потоків передається один об’єкт JSON у UTF-8. Модуль каталогу працює окремо від потоку інтерфейсу.

Для лайків `ratings` повертає список ідентифікаторів, а `rating` змінює оцінку одного відео. Запити впорядковано в одній черзі. Відповідь звіряється з ідентифікатором треку, номером запиту й ревізією сесії. Після зміни оцінки клієнт перечитує список. За потреби повторюється лише читання. Профіль зберігається у Windows окремо від файлів програми.
