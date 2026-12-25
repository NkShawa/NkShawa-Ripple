<p align="center"><img src="../../assets/icon.png" width="84" alt="NkShawa"></p>
<h1 align="center">NkShawa · Ripple 9.0.0</h1>
<p align="center">
  <a href="../../README.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/README.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/README.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/README.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/README.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/README.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/README.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/README.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/README.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="README.md" title="Татарча"><img alt="Татарча" src="../buttons/tt-active.svg" width="111" height="32"></a>
</p>
<p align="center">Rust һәм Slint белән язылган Windows x64 өчен музыка уйнаткыч</p>
<p align="center"><a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest"><strong>Windows өчен йөкләп алу</strong></a></p>
<p align="center">
  <a href="Guide.md">Кулланма</a> ·
  <a href="BUILD.md">Җыю</a> ·
  <a href="CHANGELOG.md">Үзгәрешләр</a> ·
  <a href="LANGUAGES.md">Телләр</a>
</p>

![NkShawa Ripple](../home.png)

YouTube Music китапханәсеннән җырларны, радиостанцияләрне исеме буенча эзләгез. AI DJ ярдәмендә чират төзегез, студиядә тавышны көйләгез һәм җыр сүзләрен музыкага туры китерегез. Уйнаткыч аерым тәрәзәдә эшли. Google хисабына керү өчен браузер ачыла.

## Эшне башлау

1. [Соңгы чыгарылыштан][release] **windows-x64.zip** архивын һәм `SHA256SUMS.txt` файлын йөкләп алыгыз. Җыелманың санлы имзасы юк. SHA-256 контроль суммасын чагыштырыгыз.
2. Архивны тулысынча ачып, **NkShawa-Ripple.exe** файлын эшләтегез. Янәшәсендә `bridge.py`, `scrobble.py` һәм `runtime` папкасы калсын. Python җыелмага керә.
3. [Телне](LANGUAGES.md) сайлагыз. Башта инглиз теле тәкъдим ителә. Google хисабы аша керегез яки кунак булып дәвам итегез. Телне үзгәртү яки танышуны кабатлау өчен өске уң почмактагы боҗрага басыгыз.

<details>
<summary>Тел сайлау</summary>

![NkShawa](../setup.png)

</details>

## Музыка һәм радио

**Ctrl + K** төймәләренә басыгыз, җыр, башкаручы яки станция исемен языгыз һәм **Enter** төймәсенә басыгыз. Станцияләр музыка өстендә күренә. Исемлекне кыскарту өчен музыка яки радио бүлеген сайлагыз. Чиратка җырлар гына өстәлә.

![NkShawa](../search.png)

Станциянең мәгълүматын күрү өчен карточкасына басыгыз. Яңалыклар һәм сөйләшүләр тапшыручы станцияләрнең кайберләрен туры эфирда тыңлап була. Музыкаль станцияләр турында каталог мәгълүматы күрсәтелә. Эзләүдә, каталогта һәм кечкенә уйнаткычта логотип күренә.

## Мөмкинлекләр

- 👍 YouTube Music билгесен үзгәртә. Йөрәк җырны бу санактагы сайланганнарга өсти.
- [Скробблинг](Guide.md#scrobbling) тыңлау тарихын Last.fm яки ListenBrainz хезмәтенә җибәрә.
- Чиратны плейлист итеп саклап, кабатланган җырларны бетереп, исемлекне чистартып яки соңгы чистартуны кире кайтарып була.
- Көйләүләрдә якты һәм караңгы темалар, OLED, Fluid анимацияләре, телефоннан идарә итү һәм Discord статусы бар.

![Studio · AI DJ](../studio.png)

*Скриншотларда уйдырма җырлар һәм станцияләр белән үрнәк профиль күрсәтелгән.*

## Хосусыйлык

NkShawa рәсми булмаган `ytmusicapi` китапханәсен куллана. Расланган сорау YouTube Music хезмәтенә һәм станцияләр эзләү өчен [Radio Browser][rb] хезмәтенә җибәрелә. Җирле файлларны эзләү башта сүндерелгән. Профиль папкасын башкаларга бирмәгез.

`%LOCALAPPDATA%\NkShawa\Native8`

[Керү](Guide.md#account) · [Радио](Guide.md#radio) · [Җыю һәм сынаулар](BUILD.md) · [Чыганак коды](../../src)

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
[rb]: https://api.radio-browser.info/
