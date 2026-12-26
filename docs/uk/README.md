<p align="center"><img src="../../assets/icon.png" width="84" alt="NkShawa"></p>
<h1 align="center">NkShawa · Ripple 9.2.0</h1>
<p align="center">
  <a href="../../README.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="README.md" title="Українська"><img alt="Українська" src="../buttons/uk-active.svg" width="126" height="32"></a>
  <a href="../ru/README.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/README.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/README.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/README.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/README.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/README.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/README.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/README.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">Музичний плеєр для Windows x64 і Linux x86_64 на Rust і Slint</p>
<p align="center"><a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest"><strong>Завантажити для Windows</strong></a> · <a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest/download/NkShawa.AppImage"><strong>Linux x86_64 (Ubuntu 24.04)</strong></a></p>
<p align="center">
  <a href="Guide.md">Посібник</a> ·
  <a href="BUILD.md">Збірка</a> ·
  <a href="CHANGELOG.md">Зміни</a> ·
  <a href="LANGUAGES.md">Мови</a>
</p>

![Головна сторінка з поточним треком, чергою та рекомендаціями](home.png)

Шукай пісні в YouTube Music, збирай чергу за допомогою AI DJ і налаштовуй звучання у студії. У NkShawa можна також знайти радіостанцію за назвою. Плеєр працює у власному вікні. Для входу в Google відкривається окреме вікно браузера.

[Що змінилося у 9.2.0](CHANGELOG.md) · [Налаштування Spotify та Apple Music](../service-signin.md)

[Запуск Linux-версії та її обмеження](../LINUX.md)

## Перший запуск у Windows

1. [Windows x64 · NkShawa-Setup.exe](https://github.com/NkShawa/NkShawa-Ripple/releases/latest/download/NkShawa-Setup.exe) · [Linux x86_64 · NkShawa.AppImage](https://github.com/NkShawa/NkShawa-Ripple/releases/latest/download/NkShawa.AppImage)
2. Запусти інсталятор без цифрового підпису. З версії 9.1 плеєр сам пропонує оновлення під час запуску.
3. Вибери [мову інтерфейсу](LANGUAGES.md). Спочатку вибрано англійську. Увійди через Google для доступу до своєї бібліотеки або продовж як гість. Кільце вгорі праворуч відкриває налаштування мови й повторний огляд.

<details>
<summary>Показати вибір мови</summary>

![Пошук мови за назвою або кодом і картки з прапорами](setup.png)

</details>

## Пошук музики й радіо

Натисни **Ctrl + K**, введи назву пісні, виконавця або станції й натисни **Enter**. Спробуй знайти **Байрактар** або **Хіт FM**. На вкладці **Усе** станції відображаються над музикою. Вкладки **Музика** і **Радіо** показують результати однієї категорії. Кнопка **Слухати все** стосується лише музики.

![Окремі групи радіостанцій і музики в загальному пошуку](search.png)

Логотип станції відображається в пошуку й каталозі, а під час ефіру також на нижній панелі й у мініплеєрі.

Натисни картку станції, щоб відкрити її в каталозі. Кнопка **Слухати наживо** доступна для підтримуваних розмовних і новинних ефірів. Для музичних станцій доступна інформація з каталогу. Кнопка **radiobayraktar.ua ↗** відкриває офіційний сайт Радіо Байрактар.

<details>
<summary>Показати радіокаталог</summary>

![Назви станцій, країни, мови та формати в радіокаталозі](radio.png)

</details>

## Налаштуй плеєр під себе

| Що хочеш зробити | Де шукати |
| --- | --- |
| Уподобати пісню в YouTube Music | Натисни 👍 у плеєрі. Повторне натискання знімає лайк. Результат видно в розділі **Бібліотека → Музика, яка сподобалася**. |
| Зберегти пісню на цьому ПК | Натисни сердечко або **⋯ → В обране NkShawa**. Це не впливає на лайки Google. |
| Записувати прослуховування | Відкрий **Налаштування → Скроблінг** і підключи [ListenBrainz](Guide.md#scrobbling). |
| Впорядкувати чергу | У плеєрі натисни **Редагувати**, щоб зберегти чергу, прибрати дублікати, очистити чергу або скасувати останнє очищення. |
| Скласти добірку | У **Студія → AI DJ** вибери пісню, лайки чи історію. Зміни порядок треків і заміни чергу добіркою. |
| Змінити звучання | У **Студія → Звук** вибери пресет, налаштуй еквалайзер і тривалість кросфейду. |
| Синхронізувати текст | У **Студія → Караоке** розстав часові мітки для рядків і слів, потім збережи LRC. |
| Змінити вигляд | Натисни кільце. Тут є світла й темна теми, режим OLED, рух Fluid, матове скло і форми обкладинок. |
| Керувати на відстані | Увімкни **Телефон як пульт** у довіреній приватній мережі. Discord Rich Presence має окремі налаштування приватності. |

![Студія з добіркою AI DJ та кнопками керування чергою](studio.png)

*На знімках показано тестовий профіль із вигаданими треками й станціями. Обкладинки створив плеєр.*

## Акаунт і приватність

- NkShawa — незалежний клієнт із неофіційною бібліотекою `ytmusicapi`. Доступність сервісу, каталогу й текстів може змінюватися. [Як відновити вхід](Guide.md#account)
- Після підтвердження запит надходить до YouTube Music і до [Radio Browser](https://api.radio-browser.info/) для пошуку станцій. Фільтри змінюють відображення отриманих результатів. [Деталі пошуку](Guide.md#radio)
- Сканування локальних файлів спочатку вимкнене. Профіль Windows зберігається в `%LOCALAPPDATA%\NkShawa\Native8`. Не публікуй його.

## Для розробників

[Збірка й тести у Windows](BUILD.md) · [Як поліпшити переклад](LANGUAGES.md) · [Підключення Hybrid Demucs](BUILD.md#demucs)

| Файли | Призначення |
| --- | --- |
| [ui/app.slint](../../ui/app.slint) та [assets](../../assets) | Інтерфейс, рух карток, іконки й ресурси Windows |
| [src/main.rs](../../src/main.rs) | Навігація, стан плеєра, черга і переходи |
| [src/audio.rs](../../src/audio.rs) та [src/effects.rs](../../src/effects.rs) | Аудіовихід і обробка звуку |
| [src/bridge.rs](../../src/bridge.rs) та [bridge.py](../../bridge.py) | Дочірній процес каталогу й обмін повідомленнями JSON через стандартні потоки |
| [src/language.rs](../../src/language.rs) та [locales](../../locales) | Вибір мови, переклади, підказки й пошук за назвою |
| [src/broadcast.rs](../../src/broadcast.rs) та [tests/test_stations.py](../../tests/test_stations.py) | Радіокаталог, стан ефіру та перевірка адрес станцій |
| [src/ratings.rs](../../src/ratings.rs) | Зіставлення відповідей з треком і сесією, стан кнопки лайка |
| [src/studio.rs](../../src/studio.rs) | Добірки, ефекти, караоке, теми та статистика |
| [src/discord.rs](../../src/discord.rs) та [src/remote.rs](../../src/remote.rs) | Статус Discord та локальний пульт |
| [tests](../../tests) та [scripts](../../scripts) | Тести профілю й лайків, пакування Windows-збірки |

Версії залежностей зафіксовані в [Cargo.lock](../../Cargo.lock) і [requirements.txt](../../requirements.txt). [Інструкція зі збірки та тестування](BUILD.md) також пояснює, як підготувати переносний ZIP.

## Ліцензія

Власний код NkShawa поширюється за [GNU GPL лише версії 3](../../LICENSE) (GPL-3.0-only). Сторонні бібліотеки та ресурси зберігають свої ліцензії, зокрема [flag-icons](../../assets/flags/LICENSE.txt).
