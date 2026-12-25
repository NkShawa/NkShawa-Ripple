<p align="center">
  <a href="../../CHANGELOG.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/CHANGELOG.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="CHANGELOG.md" title="Русский"><img alt="Русский" src="../buttons/ru-active.svg" width="103" height="32"></a>
  <a href="../pl/CHANGELOG.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/CHANGELOG.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/CHANGELOG.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/CHANGELOG.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/CHANGELOG.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/CHANGELOG.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/CHANGELOG.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Главная</a> ·
  <a href="Guide.md">Руководство</a> ·
  <a href="BUILD.md">Сборка</a> ·
  <a href="LANGUAGES.md">Языки</a>
</p>

# История изменений

## [9.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v9.0.0)

Промежуточные сборки после 8.1.4 проходили тестирование. В 9.0.0 собраны изменения плеера, синхронных текстов и библиотеки.

[English](../../CHANGELOG.md) · [Українська](../uk/CHANGELOG.md)

## [8.1.4 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.4)

- В настройках можно подключить [Last.fm, ListenBrainz или оба сервиса](Guide.md#scrobbling). Приватный сеанс приостанавливает скробблинг, статус Discord, локальную историю и статистику.
- В очереди видна общая длительность. Можно сохранить её как плейлист, удалить дубли, очистить список и отменить последнюю очистку. Таймер умеет остановить плеер в конце песни.

## [8.1.3 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.3)

- Логотипы станций появились в поиске, каталоге, панели эфира и мини-плеере. Если изображения нет, остаётся значок радио или код страны. [Фоновая загрузка и кеш](Guide.md#radio)
- В мини-плеере можно менять громкость, остановить эфир и вернуться в основное окно.

## [8.1.2 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.2)

- [Общий поиск](Guide.md#radio) разделяет музыку и станции, показывает количество результатов и фильтры. Станции ищутся по названию и открываются в каталоге, в очередь они не попадают.
- Точные совпадения идут первыми. Недавние запросы кешируются, устаревшие ответы отбрасываются. Сбой радиокаталога не мешает поиску музыки.

## [8.1.1 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.1)

- Вместо непроверенных тегов Radio Browser показаны страна, язык, кодек и битрейт. Кнопка в карточке «Радіо Байрактар» открывает официальный сайт без автозапуска эфира.

## [8.1.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.0)

- При первом запуске доступны [85 вариантов языка и письменности](LANGUAGES.md), вход через Google по желанию и краткий обзор. По умолчанию выбран английский. Для белорусского используется бело-красно-белый флаг, для обоих вариантов крымскотатарского — золотая тамга на голубом фоне.
- Добавлены поиск Radio Browser, карточки музыкальных станций и эфиры поддерживаемых новостных и разговорных станций. Новые тесты проверяют переводы, поиск, запуск и остановку эфира на локальном сервере.

## [8.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.0.0)

Первый выпуск для Windows x64 в этом репозитории.

- Лайки YouTube Music привязаны к исходному треку даже при переключении. Снят лимит в 250 песен. Избранное на ПК хранится отдельно. После временной ошибки плеер повторяет чтение профиля. В настройках можно проверить соединение, войти заново и отключить Google.
- Интерфейс Slint, темы и фоны по обложке, анимации Fluid, очередь и мини-плеер. В студии доступны AI DJ, кроссфейд, редактор LRC и статистика. Добавлены Discord Rich Presence, управление по сети и сочетания клавиш Windows.
- В ZIP входят Python и руководство на украинском. Контрольная сумма опубликована отдельно. В исходном коде есть ресурсы Slint, тесты и скрипт упаковки. Путь к Python для Hybrid Demucs задаётся через `NKSHAWA_STUDIO_PYTHON`.
