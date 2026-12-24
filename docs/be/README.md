<p align="center"><img src="../../assets/icon.png" width="84" alt="NkShawa"></p>
<h1 align="center">NkShawa · Ripple</h1>
<p align="center">
  <a href="../../README.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/README.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/README.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/README.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/README.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/README.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/README.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="README.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be-active.svg" width="132" height="32"></a>
  <a href="../crh/README.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/README.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">Музычны прайгравальнік для Windows x64 на Rust і Slint</p>
<p align="center"><a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest"><strong>Спампаваць для Windows</strong></a></p>
<p align="center">
  <a href="Guide.md">Дапаможнік</a> ·
  <a href="BUILD.md">Зборка</a> ·
  <a href="CHANGELOG.md">Змены</a> ·
  <a href="LANGUAGES.md">Мовы</a>
</p>

![NkShawa Ripple](../home.png)

Шукай песні ў бібліятэцы YouTube Music і радыёстанцыі па назве. З AI DJ можна скласці чаргу, а ў студыі наладзіць гук і сінхранізаваць тэкст песні. Прайгравальнік працуе ва ўласным акне. Для ўваходу праз Google адкрываецца браўзер.

## Пачатак працы

1. З [апошняга выпуску][release] спампуй архіў **windows-x64.zip** і `SHA256SUMS.txt`. Зборка без лічбавага подпісу. Звер кантрольную суму SHA-256.
2. Распакуй увесь архіў і запусці **NkShawa-Ripple.exe**. Пакінь побач `bridge.py`, `scrobble.py` і папку `runtime`. Python ужо ў камплекце.
3. Выберы [мову](LANGUAGES.md). Спачатку прапануецца англійская. Увайдзі праз Google або працягні як госць. Каб змяніць мову ці паўтарыць агляд, націсні кольца ў правым верхнім куце.

<details>
<summary>Выбар мовы</summary>

![NkShawa](../setup.png)

</details>

## Музыка і радыё

Націсні **Ctrl + K**, увядзі назву песні, імя выканаўцы ці назву станцыі і націсні **Enter**. Станцыі паказваюцца над музыкай. Выберы ўкладку музыкі ці радыё, каб звузіць спіс. У чаргу трапляюць толькі песні.

![NkShawa](../search.png)

Націсні станцыю, каб адкрыць яе картку. У прамым эфіры можна слухаць падтрыманыя навінавыя і размоўныя станцыі. Для музычных станцый даступныя звесткі з каталога. Лагатып бачны ў пошуку, каталогу і міні-прайгравальніку.

## Магчымасці

- 👍 змяняе адзнаку ў YouTube Music. Сэрцайка захоўвае песню ў абраным на гэтым ПК.
- [Скроблінг](Guide.md#scrobbling) перадае гісторыю праслухоўванняў у Last.fm або ListenBrainz.
- У чарзе можна захаваць плэйліст, прыбраць паўторы, ачысціць спіс і адмяніць апошнюю ачыстку.
- У наладах ёсць светлая і цёмная тэмы, OLED, анімацыі Fluid, кіраванне з тэлефона і статус Discord.

![Studio · AI DJ](../studio.png)

*На здымках паказаны дэманстрацыйны профіль з выдуманымі песнямі і станцыямі.*

## Прыватнасць

NkShawa карыстаецца неафіцыйнай бібліятэкай `ytmusicapi`. Пасля пацвярджэння запыт ідзе ў YouTube Music і для пошуку станцый у [Radio Browser][rb]. Пошук лакальных файлаў спачатку выключаны. Не публікуй змест папкі профілю.

`%LOCALAPPDATA%\NkShawa\Native8`

[Уваход](Guide.md#account) · [Радыё](Guide.md#radio) · [Зборка і тэсты](BUILD.md) · [Зыходны код](../../src)

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
[rb]: https://api.radio-browser.info/
