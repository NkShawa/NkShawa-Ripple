<p align="center"><img src="assets/icon.png" width="88" alt="Логотип NkShawa"></p>
<h1 align="center">NkShawa · Ripple</h1>
<p align="center">Native Windows x64 player · 85 language options · YouTube Music &amp; talk radio</p>
<p align="center">
  <a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest"><b>Download for Windows</b></a> ·
  <a href="docs/LANGUAGES.md">Languages &amp; flags</a> ·
  <a href="Guide.md">Посібник</a> ·
  <a href="docs/BUILD.md">Збірка з вихідного коду</a> ·
  <a href="CHANGELOG.md">Зміни</a>
</p>

![Головна сторінка з поточним треком, чергою та рекомендаціями](docs/home.png)

## Quick start

Download the **windows-x64.zip** file from [Releases](https://github.com/NkShawa/NkShawa-Ripple/releases/latest), extract the entire folder and run **NkShawa-Ripple.exe**. Keep the included Python runtime and `bridge.py` beside it. The Windows build is unsigned. Compare the archive's SHA-256 with `SHA256SUMS.txt` in the same release.

- **Choose your language.** English is selected initially. Search by language name or code. The [85 options](docs/LANGUAGES.md) include Belarusian and both scripts of Crimean Tatar. Some translations are machine-assisted.
- **Connect your library** in the Google sign-in window or select **Continue as guest**. The quick tour explains search, likes, the queue and Studio. Use the ring in the top right to change language or replay the tour.
- **Find a station.** Press **Ctrl + K**, enter a name such as **BBC Radio 4**, then press Enter. For names without a radio keyword, click **Radio** next to the search box. The [Radio Browser](https://api.radio-browser.info/) directory lists stations across genres. Select **Listen live** for supported news and talk stations. Other entries show station information. For Radio Bayraktar, select **radiobayraktar.ua ↗** to open the official homepage.

NkShawa is an independent client using the unofficial `ytmusicapi` library. Google sign-in opens a browser. Station searches go to Radio Browser separately from the music catalog. Starting a broadcast connects to the station's server, which may use HTTP. Station listings and live availability depend on third parties.

## Українською

У NkShawa можна знайти пісню в YouTube Music, скласти чергу за власними вподобаннями й налаштувати звучання. Інтерфейс написано на Rust і Slint. Вікно плеєра не містить WebView. Для першого входу в Google відкривається окреме вікно браузера.

## Перший запуск

1. Завантаж ZIP із позначкою **windows-x64** у [Releases](https://github.com/NkShawa/NkShawa-Ripple/releases/latest). Архів **Source code** містить файли для розробників.
2. Розпакуй всю теку **NkShawa-Ripple**. Залиш поруч із програмою файл `bridge.py` та теку `runtime`.
3. Запусти **NkShawa-Ripple.exe**. Python для каталогу вже є в архіві.
4. Вибери мову. Спершу вибрано англійську. Введи `uk`, `be` або `crh`, щоб швидко знайти українську, білоруську чи кримськотатарську.
5. Увійди через Google для доступу до своєї бібліотеки або продовж як гість. Огляд можна пропустити й повторити в налаштуваннях.

![Вибір мови з пошуком, прапорами й перемикачем письма для кримськотатарської](docs/setup.png)

### Радіо

Введи **Громадське радіо** в загальний пошук і натисни Enter. Для довільної назви натисни **Радіо** поруч із пошуком. Без запиту відкриється добірка новинних станцій. Кнопка прослуховування доступна для підтримуваних розмовних та новинних ефірів. Для музичних станцій доступна інформація з каталогу. Кнопка **radiobayraktar.ua ↗** відкриває офіційний сайт Радіо Байрактар у браузері.

![Пошук станцій з країною, мовою, форматом і кнопками прослуховування](docs/radio.png)

## Як користуватися

| Що хочеш зробити | Де шукати |
| --- | --- |
| Поставити лайк у YouTube Music | Натисни 👍 у плеєрі або в меню треку. Повторне натискання знімає лайк. Результат видно у **Бібліотека → Сподобалося**. |
| Зберегти пісню лише в програмі | Відкрий **⋯ → В обране NkShawa**. Сердечко працює окремо від лайків Google. |
| Скласти добірку | **Студія → AI DJ** пропонує треки за поточною піснею, лайками чи історією. Зміни порядок і додай добірку в чергу. |
| Змінити звучання | **Студія → Звук** містить пресети, еквалайзер і тривалість кросфейду. |
| Синхронізувати текст | У **Студія → Караоке** розстав часові мітки й збережи LRC. |
| Змінити вигляд | Натисни кільце. Тут є світла й темна теми, OLED, рух Fluid, матове скло і форма обкладинок. |
| Керувати на відстані | Увімкни **Телефон як пульт** у приватній Wi-Fi мережі. Discord Rich Presence має окремі налаштування приватності. |

![Студія з добіркою AI DJ та кнопками сортування](docs/studio.png)

*Знімки зроблено в тестовій збірці з вигаданими назвами й обкладинками, які намалював сам плеєр.*

## Що варто знати

- Це незалежний клієнт. Він використовує неофіційну бібліотеку `ytmusicapi`. Доступність каталогу, відтворення, текстів і входу залежить від сервісу та акаунта.
- Локальне сканування вимкнене за замовчуванням. Профіль живе в `%LOCALAPPDATA%\NkShawa\Native8`, окремо від папки програми.
- Додаткова функція створення інструменталу потребує власного середовища Python і моделі Hybrid Demucs. Вони не входять до базової збірки. [Як їх підключити](docs/BUILD.md#demucs).
- Якщо вхід втрачено, відкрий **Налаштування → Акаунт YouTube Music → Перевірити з’єднання**. [Проблеми зі входом і дані профілю](Guide.md#account).

## Для розробників

| Файли | Призначення |
| --- | --- |
| [ui/app.slint](ui/app.slint) та [assets](assets) | Інтерфейс, рух карток, іконки й ресурси Windows |
| [src/main.rs](src/main.rs) | Навігація, стан плеєра, черга і переходи |
| [src/audio.rs](src/audio.rs) та [src/effects.rs](src/effects.rs) | Аудіовихід і обробка звуку |
| [src/bridge.rs](src/bridge.rs) та [bridge.py](bridge.py) | Дочірній процес каталогу й обмін повідомленнями JSON через стандартні потоки |
| [src/language.rs](src/language.rs) та [locales](locales) | Вибір мови, переклади, підказки й пошук за назвою |
| [src/broadcast.rs](src/broadcast.rs) та [tests/test_stations.py](tests/test_stations.py) | Радіокаталог, стан ефіру та перевірка адрес станцій |
| [src/ratings.rs](src/ratings.rs) | Зіставлення відповідей з треком і сесією, стан кнопки лайка |
| [src/studio.rs](src/studio.rs) | Добірки, ефекти, караоке, теми та статистика |
| [src/discord.rs](src/discord.rs) та [src/remote.rs](src/remote.rs) | Статус Discord та локальний пульт |
| [tests](tests) та [scripts](scripts) | Тести профілю й лайків, пакування Windows-збірки |

Версії залежностей зафіксовані в [Cargo.lock](Cargo.lock) і [requirements.txt](requirements.txt). [Інструкція зі збірки та тестування](docs/BUILD.md) також пояснює, як підготувати переносний ZIP.
