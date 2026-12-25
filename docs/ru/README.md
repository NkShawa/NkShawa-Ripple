<p align="center"><img src="../../assets/icon.png" width="84" alt="NkShawa"></p>
<h1 align="center">NkShawa · Ripple 9.0.0</h1>
<p align="center">
  <a href="../../README.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/README.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="README.md" title="Русский"><img alt="Русский" src="../buttons/ru-active.svg" width="103" height="32"></a>
  <a href="../pl/README.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/README.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/README.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/README.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/README.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/README.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/README.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">Музыкальный плеер для Windows x64 на Rust и Slint</p>
<p align="center"><a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest"><strong>Скачать для Windows</strong></a></p>
<p align="center">
  <a href="Guide.md">Руководство</a> ·
  <a href="BUILD.md">Сборка</a> ·
  <a href="CHANGELOG.md">История изменений</a> ·
  <a href="LANGUAGES.md">Языки</a>
</p>

![Главная страница с плеером, очередью и рекомендациями](../home.png)

Ищи музыку в своей библиотеке YouTube Music, составляй очередь с AI DJ и настраивай звук в студии. Радиостанции можно искать по названию. Плеер работает в собственном окне. Для входа в Google открывается отдельное окно браузера.

## С чего начать

1. На [странице последнего выпуска][release] скачай архив **windows-x64.zip** и файл `SHA256SUMS.txt`. У сборки нет цифровой подписи. Сверь SHA-256 архива с опубликованной контрольной суммой.
2. Распакуй архив целиком и запусти **NkShawa-Ripple.exe**. Оставь `bridge.py`, `scrobble.py` и папку `runtime` рядом с программой. Python уже в комплекте.
3. Выбери [язык интерфейса](LANGUAGES.md). По умолчанию выбран английский. Войди через Google для доступа к библиотеке или продолжи как гость. Кольцо в правом верхнем углу позволяет сменить язык и повторить обзор.

<details>
<summary>Посмотреть выбор языка</summary>

![Поиск по названию языка или коду, флаги и названия на английском](../setup.png)

</details>

## Поиск музыки и радио

Нажми **Ctrl + K**, введи название песни, имя исполнителя или название станции и нажми **Enter**. Во вкладке **Все** станции расположены над музыкой. Вкладки **Музыка** и **Радио** показывают одну категорию. **Воспроизвести всё** добавляет в очередь только музыку.

![Радиостанции и музыка в разных разделах поиска](../search.png)

Нажми на карточку станции, чтобы открыть её в каталоге. Логотипы видны в поиске и каталоге, а во время эфира ещё и в нижней панели и мини-плеере. В приложении доступны поддерживаемые новостные и разговорные эфиры. Для музыкальных станций показаны сведения из каталога. Кнопка на странице «Радіо Байрактар» открывает сайт станции.

<details>
<summary>Каталог радиостанций</summary>

![Каталог радиостанций](../radio.png)

</details>

## Возможности плеера

| Действие | Как выполнить |
| --- | --- |
| Поставить лайк в YouTube Music | Нажми 👍 в плеере. Повторное нажатие убирает лайк. Проверь список понравившихся песен в библиотеке. |
| Сохранить на ПК | Сердечко добавляет песню в избранное NkShawa. Лайки Google не меняются. |
| Вести историю | В настройках скробблинга подключи [Last.fm или ListenBrainz](Guide.md#scrobbling). |
| Управлять очередью | В режиме редактирования можно сохранить плейлист, убрать дубли, очистить очередь или отменить последнюю очистку. |
| Создать микс | В **Студия → AI DJ** выбери песню, лайки или историю. Измени порядок треков перед заменой очереди. |
| Настроить звук | В студии выбери пресет, настрой эквалайзер и длительность кроссфейда. |
| Синхронизировать текст | В **Студия → Караоке** разметь строки и слова по времени и сохрани файл LRC. |
| Оформление | Кольцо открывает темы, режим OLED, анимации Fluid, матовое стекло и формы обложек. |
| Другие устройства | Включай управление с телефона в доверенной частной сети. У Discord Rich Presence отдельные настройки приватности. |

![Studio · AI DJ](../studio.png)

*На снимках экрана показан демонстрационный профиль. Песни и станции вымышлены, обложки сгенерированы.*

## Аккаунты и приватность

- NkShawa использует неофициальную библиотеку `ytmusicapi`. Доступность каталога и текстов песен зависит от сервиса. [Если библиотека пропала](Guide.md#account)
- После отправки запрос поступает в YouTube Music и, для поиска станций, в [Radio Browser][rb]. [Подробности](Guide.md#radio)
- По умолчанию поиск локальных файлов выключен. Не публикуй данные профиля из `%LOCALAPPDATA%\NkShawa\Native8`.

## Разработчикам

[Сборка и тесты](BUILD.md) · [Проверка перевода](LANGUAGES.md) · [Установка Hybrid Demucs](BUILD.md#demucs)

| Исходный код | Назначение |
| --- | --- |
| [ui/app.slint](../../ui/app.slint) · [assets](../../assets) | Интерфейс, анимации и ресурсы Windows |
| [src/main.rs](../../src/main.rs) | Навигация, очередь и переходы |
| [src/audio.rs](../../src/audio.rs) · [src/effects.rs](../../src/effects.rs) | Вывод и обработка звука |
| [src/bridge.rs](../../src/bridge.rs) · [bridge.py](../../bridge.py) | Каталог и обмен сообщениями JSON |
| [src/language.rs](../../src/language.rs) · [locales](../../locales) | Выбор языка, словари и поиск |
| [src/broadcast.rs](../../src/broadcast.rs) · [tests/test_stations.py](../../tests/test_stations.py) | Каталог станций, эфир и проверка адресов |
| [src/ratings.rs](../../src/ratings.rs) | Синхронизация лайков и проверка сессии |
| [src/listening.rs](../../src/listening.rs) · [scrobble.py](../../scrobble.py) | Last.fm · ListenBrainz |
| [src/studio.rs](../../src/studio.rs) | Миксы, звук, караоке, темы и статистика |
| [src/discord.rs](../../src/discord.rs) · [src/remote.rs](../../src/remote.rs) | Статус Discord и управление по сети |
| [tests](../../tests) · [scripts](../../scripts) | Тесты и создание архива Windows |

Версии зависимостей · [Cargo.lock](../../Cargo.lock) · [requirements.txt](../../requirements.txt)

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
[rb]: https://api.radio-browser.info/
