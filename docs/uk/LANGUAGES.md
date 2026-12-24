<p align="center">
  <a href="../LANGUAGES.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="LANGUAGES.md" title="Українська"><img alt="Українська" src="../buttons/uk-active.svg" width="126" height="32"></a>
  <a href="../ru/LANGUAGES.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/LANGUAGES.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/LANGUAGES.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/LANGUAGES.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/LANGUAGES.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/LANGUAGES.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/LANGUAGES.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/LANGUAGES.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">На головну</a> ·
  <a href="Guide.md">Посібник</a> ·
  <a href="BUILD.md">Збірка</a> ·
  <a href="CHANGELOG.md">Зміни</a>
</p>

# Мови інтерфейсу

У NkShawa Ripple 8.1 доступні **85 варіантів мов і письма**. Перший запуск і невідомий код мови відкривають англійський інтерфейс. Щоб змінити мову, натисни кільце вгорі праворуч. Шукай за рідною назвою, англійською назвою або кодом. Вибір зберігається на цьому ПК. Плеєр використовує вбудовані словники й під час роботи не звертається до сервісів перекладу.

Перелік охоплює державні мови й частину регіональних мов та мов меншин Європи, але він неповний. Для деяких мов є кілька систем письма. У більшості словників є чернетки перекладів, зроблені за допомогою Google Translate і [Apertium](https://www.apertium.org/). Особливо корисна вичитка регіональних мов у самому інтерфейсі. Деякі технічні повідомлення можуть залишатися англійською або українською. Назви станцій, пісень і виконавців надходять від постачальників. Розташування панелей для мов із письмом справа наліво таке саме, як для інших мов.

## Прапори й авторство

Прапор допомагає знайти мову. Орієнтуйся також на її рідну назву та код, бо деякі мови мають однакові прапори. Для білоруської використано біло-червоно-білий прапор. Обидва варіанти кримськотатарської мають блакитний прапор із золотою тамгою.

Більшість прапорів походить із [flag-icons](https://github.com/lipis/flag-icons) Панайотіса Ліпірідіса за [ліцензією MIT](../../assets/flags/LICENSE.txt). [Кримськотатарський](https://commons.wikimedia.org/wiki/File:Flag_of_the_Crimean_Tatar_people.svg) і [саамський](https://commons.wikimedia.org/wiki/File:Sami_flag.svg) прапори створено на основі SVG із суспільного надбання на Wikimedia Commons.

## Як поліпшити переклад

1. Відкрий словник із таблиці. Змінюй перекладені значення й залишай англійські ключі без змін. Збережи змінні підстановки, назви файлів, клавіатурні скорочення та потрібні пробіли з обох боків тексту.
2. Для нової мови скопіюй [en.json](../../locales/en.json), переклади значення й додай рядок до [languages.tsv](../../locales/languages.tsv). Розділи табуляцією код мови, назву файлу прапора без розширення, рідну й англійську назви. За потреби додай SVG і дані про авторство.
3. Збери застосунок ще раз, щоб оновити вбудовані словники та прапори. Запусти `cargo test --release --locked dictionaries_and_flags`. Перевір перший запуск, пошук, акаунт, радіо й студію на найменшому розмірі вікна.

## Доступні варіанти

[Реєстр мов](../../locales/languages.tsv)

| Прапор | Рідна назва | Англійська назва | Словник |
| --- | --- | --- | --- |
| <img src="../../assets/flags/gb.svg" alt="" width="28"> | English | English | [`en`](../../locales/en.json) |
| <img src="../../assets/flags/ua.svg" alt="" width="28"> | Українська | Ukrainian | [`uk`](../../locales/uk.json) |
| <img src="../../assets/flags/by-historic.svg" alt="" width="28"> | Беларуская | Belarusian | [`be`](../../locales/be.json) |
| <img src="../../assets/flags/crh.svg" alt="" width="28"> | Qırımtatarca | Crimean Tatar · Latin | [`crh-Latn`](../../locales/crh-Latn.json) |
| <img src="../../assets/flags/crh.svg" alt="" width="28"> | Къырымтатарджа | Crimean Tatar · Cyrillic | [`crh`](../../locales/crh.json) |
| <img src="../../assets/flags/de.svg" alt="" width="28"> | Deutsch | German | [`de`](../../locales/de.json) |
| <img src="../../assets/flags/pl.svg" alt="" width="28"> | Polski | Polish | [`pl`](../../locales/pl.json) |
| <img src="../../assets/flags/fr.svg" alt="" width="28"> | Français | French | [`fr`](../../locales/fr.json) |
| <img src="../../assets/flags/es.svg" alt="" width="28"> | Español | Spanish | [`es`](../../locales/es.json) |
| <img src="../../assets/flags/it.svg" alt="" width="28"> | Italiano | Italian | [`it`](../../locales/it.json) |
| <img src="../../assets/flags/pt.svg" alt="" width="28"> | Português | Portuguese | [`pt`](../../locales/pt.json) |
| <img src="../../assets/flags/nl.svg" alt="" width="28"> | Nederlands | Dutch | [`nl`](../../locales/nl.json) |
| <img src="../../assets/flags/ge.svg" alt="" width="28"> | Аҧсуа | Abkhaz | [`ab`](../../locales/ab.json) |
| <img src="../../assets/flags/al.svg" alt="" width="28"> | Shqip | Albanian | [`sq`](../../locales/sq.json) |
| <img src="../../assets/flags/es.svg" alt="" width="28"> | Aragonés | Aragonese | [`an`](../../locales/an.json) |
| <img src="../../assets/flags/es-ct.svg" alt="" width="28"> | Aranés | Aranese | [`oc-aran`](../../locales/oc-aran.json) |
| <img src="../../assets/flags/am.svg" alt="" width="28"> | Հայերեն | Armenian | [`hy`](../../locales/hy.json) |
| <img src="../../assets/flags/es.svg" alt="" width="28"> | Asturianu | Asturian | [`ast`](../../locales/ast.json) |
| <img src="../../assets/flags/ru.svg" alt="" width="28"> | Авар мацӀ | Avar | [`av`](../../locales/av.json) |
| <img src="../../assets/flags/az.svg" alt="" width="28"> | Azərbaycanca | Azerbaijani | [`az`](../../locales/az.json) |
| <img src="../../assets/flags/ru.svg" alt="" width="28"> | Башҡортса | Bashkir | [`ba`](../../locales/ba.json) |
| <img src="../../assets/flags/es-pv.svg" alt="" width="28"> | Euskara | Basque | [`eu`](../../locales/eu.json) |
| <img src="../../assets/flags/ba.svg" alt="" width="28"> | Bosanski | Bosnian | [`bs`](../../locales/bs.json) |
| <img src="../../assets/flags/fr.svg" alt="" width="28"> | Brezhoneg | Breton | [`br`](../../locales/br.json) |
| <img src="../../assets/flags/bg.svg" alt="" width="28"> | Български | Bulgarian | [`bg`](../../locales/bg.json) |
| <img src="../../assets/flags/es-ct.svg" alt="" width="28"> | Català | Catalan | [`ca`](../../locales/ca.json) |
| <img src="../../assets/flags/ru.svg" alt="" width="28"> | Нохчийн | Chechen | [`ce`](../../locales/ce.json) |
| <img src="../../assets/flags/ru.svg" alt="" width="28"> | Чӑвашла | Chuvash | [`cv`](../../locales/cv.json) |
| <img src="../../assets/flags/fr.svg" alt="" width="28"> | Corsu | Corsican | [`co`](../../locales/co.json) |
| <img src="../../assets/flags/hr.svg" alt="" width="28"> | Hrvatski | Croatian | [`hr`](../../locales/hr.json) |
| <img src="../../assets/flags/cz.svg" alt="" width="28"> | Čeština | Czech | [`cs`](../../locales/cs.json) |
| <img src="../../assets/flags/dk.svg" alt="" width="28"> | Dansk | Danish | [`da`](../../locales/da.json) |
| <img src="../../assets/flags/eu.svg" alt="" width="28"> | Esperanto | Esperanto | [`eo`](../../locales/eo.json) |
| <img src="../../assets/flags/ee.svg" alt="" width="28"> | Eesti | Estonian | [`et`](../../locales/et.json) |
| <img src="../../assets/flags/fo.svg" alt="" width="28"> | Føroyskt | Faroese | [`fo`](../../locales/fo.json) |
| <img src="../../assets/flags/fi.svg" alt="" width="28"> | Suomi | Finnish | [`fi`](../../locales/fi.json) |
| <img src="../../assets/flags/fr.svg" alt="" width="28"> | Arpitan | Franco-Provençal | [`frp`](../../locales/frp.json) |
| <img src="../../assets/flags/it.svg" alt="" width="28"> | Furlan | Friulian | [`fur`](../../locales/fur.json) |
| <img src="../../assets/flags/es-ga.svg" alt="" width="28"> | Galego | Galician | [`gl`](../../locales/gl.json) |
| <img src="../../assets/flags/ge.svg" alt="" width="28"> | ქართული | Georgian | [`ka`](../../locales/ka.json) |
| <img src="../../assets/flags/gr.svg" alt="" width="28"> | Ελληνικά | Greek | [`el`](../../locales/el.json) |
| <img src="../../assets/flags/hu.svg" alt="" width="28"> | Magyar | Hungarian | [`hu`](../../locales/hu.json) |
| <img src="../../assets/flags/is.svg" alt="" width="28"> | Íslenska | Icelandic | [`is`](../../locales/is.json) |
| <img src="../../assets/flags/ie.svg" alt="" width="28"> | Gaeilge | Irish | [`ga`](../../locales/ga.json) |
| <img src="../../assets/flags/kz.svg" alt="" width="28"> | Қазақша | Kazakh | [`kk`](../../locales/kk.json) |
| <img src="../../assets/flags/ru.svg" alt="" width="28"> | Коми | Komi | [`kv`](../../locales/kv.json) |
| <img src="../../assets/flags/tr.svg" alt="" width="28"> | Kurdî | Kurdish | [`ku`](../../locales/ku.json) |
| <img src="../../assets/flags/lv.svg" alt="" width="28"> | Latgalīšu | Latgalian | [`ltg`](../../locales/ltg.json) |
| <img src="../../assets/flags/va.svg" alt="" width="28"> | Latina | Latin | [`la`](../../locales/la.json) |
| <img src="../../assets/flags/lv.svg" alt="" width="28"> | Latviešu | Latvian | [`lv`](../../locales/lv.json) |
| <img src="../../assets/flags/it.svg" alt="" width="28"> | Ligure | Ligurian | [`lij`](../../locales/lij.json) |
| <img src="../../assets/flags/lt.svg" alt="" width="28"> | Lietuvių | Lithuanian | [`lt`](../../locales/lt.json) |
| <img src="../../assets/flags/it.svg" alt="" width="28"> | Lombard | Lombard | [`lmo`](../../locales/lmo.json) |
| <img src="../../assets/flags/lu.svg" alt="" width="28"> | Lëtzebuergesch | Luxembourgish | [`lb`](../../locales/lb.json) |
| <img src="../../assets/flags/mk.svg" alt="" width="28"> | Македонски | Macedonian | [`mk`](../../locales/mk.json) |
| <img src="../../assets/flags/mt.svg" alt="" width="28"> | Malti | Maltese | [`mt`](../../locales/mt.json) |
| <img src="../../assets/flags/im.svg" alt="" width="28"> | Gaelg | Manx | [`gv`](../../locales/gv.json) |
| <img src="../../assets/flags/ru.svg" alt="" width="28"> | Олык марий | Meadow Mari | [`mhr`](../../locales/mhr.json) |
| <img src="../../assets/flags/me.svg" alt="" width="28"> | Crnogorski | Montenegrin | [`cnr`](../../locales/cnr.json) |
| <img src="../../assets/flags/sami.svg" alt="" width="28"> | Davvisámegiella | Northern Sámi | [`se`](../../locales/se.json) |
| <img src="../../assets/flags/no.svg" alt="" width="28"> | Norsk bokmål | Norwegian Bokmål | [`no`](../../locales/no.json) |
| <img src="../../assets/flags/no.svg" alt="" width="28"> | Norsk nynorsk | Norwegian Nynorsk | [`nn`](../../locales/nn.json) |
| <img src="../../assets/flags/fr.svg" alt="" width="28"> | Occitan | Occitan | [`oc`](../../locales/oc.json) |
| <img src="../../assets/flags/ge.svg" alt="" width="28"> | Ирон | Ossetian | [`os`](../../locales/os.json) |
| <img src="../../assets/flags/eu.svg" alt="" width="28"> | Romani čhib | Romani | [`rom`](../../locales/rom.json) |
| <img src="../../assets/flags/ro.svg" alt="" width="28"> | Română | Romanian | [`ro`](../../locales/ro.json) |
| <img src="../../assets/flags/ch.svg" alt="" width="28"> | Rumantsch | Romansh | [`rm`](../../locales/rm.json) |
| <img src="../../assets/flags/ru.svg" alt="" width="28"> | Русский | Russian | [`ru`](../../locales/ru.json) |
| <img src="../../assets/flags/it.svg" alt="" width="28"> | Sardu | Sardinian | [`sc`](../../locales/sc.json) |
| <img src="../../assets/flags/gb-sct.svg" alt="" width="28"> | Gàidhlig | Scottish Gaelic | [`gd`](../../locales/gd.json) |
| <img src="../../assets/flags/rs.svg" alt="" width="28"> | Српски | Serbian | [`sr`](../../locales/sr.json) |
| <img src="../../assets/flags/rs.svg" alt="" width="28"> | Srpski | Serbian · Latin | [`sr-Latn`](../../locales/sr-Latn.json) |
| <img src="../../assets/flags/it.svg" alt="" width="28"> | Sicilianu | Sicilian | [`scn`](../../locales/scn.json) |
| <img src="../../assets/flags/pl.svg" alt="" width="28"> | Ślōnski | Silesian | [`szl`](../../locales/szl.json) |
| <img src="../../assets/flags/sk.svg" alt="" width="28"> | Slovenčina | Slovak | [`sk`](../../locales/sk.json) |
| <img src="../../assets/flags/si.svg" alt="" width="28"> | Slovenščina | Slovenian | [`sl`](../../locales/sl.json) |
| <img src="../../assets/flags/se.svg" alt="" width="28"> | Svenska | Swedish | [`sv`](../../locales/sv.json) |
| <img src="../../assets/flags/ru.svg" alt="" width="28"> | Татарча | Tatar | [`tt`](../../locales/tt.json) |
| <img src="../../assets/flags/tr.svg" alt="" width="28"> | Türkçe | Turkish | [`tr`](../../locales/tr.json) |
| <img src="../../assets/flags/ru.svg" alt="" width="28"> | Удмурт | Udmurt | [`udm`](../../locales/udm.json) |
| <img src="../../assets/flags/es.svg" alt="" width="28"> | Valencià | Valencian | [`ca-valencia`](../../locales/ca-valencia.json) |
| <img src="../../assets/flags/it.svg" alt="" width="28"> | Vèneto | Venetian | [`vec`](../../locales/vec.json) |
| <img src="../../assets/flags/gb-wls.svg" alt="" width="28"> | Cymraeg | Welsh | [`cy`](../../locales/cy.json) |
| <img src="../../assets/flags/nl.svg" alt="" width="28"> | Frysk | West Frisian | [`fy`](../../locales/fy.json) |
| <img src="../../assets/flags/eu.svg" alt="" width="28"> | ייִדיש | Yiddish | [`yi`](../../locales/yi.json) |
