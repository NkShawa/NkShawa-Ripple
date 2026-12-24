<p align="center">
  <a href="../LANGUAGES.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/LANGUAGES.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/LANGUAGES.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/LANGUAGES.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/LANGUAGES.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/LANGUAGES.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="LANGUAGES.md" title="Español"><img alt="Español" src="../buttons/es-active.svg" width="101" height="32"></a>
  <a href="../be/LANGUAGES.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/LANGUAGES.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/LANGUAGES.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Inicio</a> ·
  <a href="Guide.md">Guía</a> ·
  <a href="BUILD.md">Compilación</a> ·
  <a href="CHANGELOG.md">Historial de cambios</a>
</p>

# Idiomas de la interfaz

NkShawa Ripple 8.1 ofrece **85 opciones de idioma y escritura**. El inglés se usa al iniciar por primera vez o si el código es desconocido. Pulsa el anillo superior derecho y busca el nombre nativo, el nombre en inglés o el código. La selección se guarda en este PC. Todas las traducciones vienen incluidas.

La lista incluye una selección de lenguas nacionales, regionales y minoritarias de Europa. Muchas traducciones hechas con Google Translate y [Apertium][ap] requieren revisión. Algunos mensajes siguen en inglés o ucraniano. El catálogo proporciona los nombres de emisoras, canciones y artistas. La distribución de los paneles se mantiene para las escrituras de derecha a izquierda.

## Banderas y créditos

Varios idiomas pueden compartir bandera. Guíate por el nombre y el código. El bielorruso usa la bandera blanca, roja y blanca. Las dos escrituras del tártaro de Crimea llevan una tamga dorada sobre fondo azul celeste.

La mayoría de las banderas proceden de [flag-icons][fi] (Panayiotis Lipiridis, [MIT][mit]). Las banderas [tártara de Crimea][ct] y [sami][sa] se basan en SVG de dominio público.

## Revisar una traducción

1. Modifica los valores del diccionario. Conserva las claves en inglés, los marcadores, los nombres de archivo, los atajos y los espacios iniciales y finales.
2. Para añadir un idioma, copia [en.json][en], traduce los valores y añade al [registro][reg] una fila con el código, el nombre del archivo de la bandera sin extensión, el nombre nativo y el inglés. Separa los campos con tabuladores. Añade el SVG y los créditos.
3. Vuelve a compilar. Comprueba el inicio, la búsqueda, la cuenta, la radio y el estudio con el tamaño mínimo de ventana. Ejecuta la prueba de diccionarios.

```powershell
cargo test --release --locked dictionaries_and_flags
```

## Todas las opciones

| Bandera | Idioma | Nombre en inglés | Diccionario |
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

[ap]: https://www.apertium.org/
[fi]: https://github.com/lipis/flag-icons
[mit]: ../../assets/flags/LICENSE.txt
[ct]: https://commons.wikimedia.org/wiki/File:Flag_of_the_Crimean_Tatar_people.svg
[sa]: https://commons.wikimedia.org/wiki/File:Sami_flag.svg
[en]: ../../locales/en.json
[reg]: ../../locales/languages.tsv
