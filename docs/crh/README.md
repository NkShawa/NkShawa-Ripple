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
  <a href="README.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh-active.svg" width="137" height="32"></a>
  <a href="../tt/README.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">Rust ve Slint ile yazılğan Windows x64 içün muzıka çalğıçı</p>
<p align="center"><a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest"><strong>Windows içün yüklep al</strong></a></p>
<p align="center">
  <a href="Guide.md">Qullanma</a> ·
  <a href="BUILD.md">Derleme</a> ·
  <a href="CHANGELOG.md">Deñişiklikler</a> ·
  <a href="LANGUAGES.md">Tiller</a>
</p>

![NkShawa Ripple](../home.png)

YouTube Music kitaphaneñizde yırları, radio stantsiyalarını ise adına köre qıdıruv imkânı bar. AI DJ ile çalınacaq yırlarnı sıralap, studiyada sesni sazlay ve yır sözlerini muzıkağa uyğunlaştıra bilesiñiz. Çalğıç ayrı pencerede çalışa. Google esabına kirmek içün brauzer açıla.

## Başlav

1. [Soñki sürümden][release] **windows-x64.zip** arhivini ve `SHA256SUMS.txt` faylını yüklep alıñız. Programmanıñ raqamlı imzası yoq. SHA-256 kontrol summasını teñleştiriñiz.
2. Arhivni tamamen açıñız ve **NkShawa-Ripple.exe** faylını işletip başlañız. `bridge.py`, `scrobble.py` ve `runtime` qlasörü programmanıñ yanında qalsın. Python paketke kirsetilgen.
3. [Tilni](LANGUAGES.md) saylañız. İlk açılışta İngliz tili saylanğan. Google esabıñıznen kiriñiz ya da musafir olaraq devam etiñiz. Tilni deñiştirmek ya da tanışuvnı tekrarlamaq içün yuqarı sağ köşedeki alqağa basıñız.

<details>
<summary>Til saylav</summary>

![NkShawa](../setup.png)

</details>

## Muzıka ve radio

**Ctrl + K** tuşlarına basıñız, yır, icracı ya da stantsiya adını yazıp **Enter** tuşuna basıñız. Radio stantsiyaları yırlarnıñ üstünde kösterile. Muzıka ya da radio bölügini saylap neticelerni süzmek mümkün. Sırağa tek yırlar qoşula.

![NkShawa](../search.png)

Stantsiyanıñ malümatını körmek içün kartasına basıñız. Haber ve subet yayımları desteklengen stantsiyalarnı canlı diñlemek mümkün. Muzıka stantsiyaları içün katalog malümatı berile. Logotip qıdıruvda, katalogda ve kiçik çalğıçta körüne.

## İmkânlar

- 👍 YouTube Music begenmelerini deñiştire. Yürek işareti yırnı bu bilgisayarda saylanğanlarğa qoşa.
- [Skrobbling](Guide.md#scrobbling) diñlev tarihını Last.fm ya da ListenBrainz hızmetine yollay.
- Sıranı çaluv cedveli olaraq saqlamaq, tekrarları ketermek, sıranı temizlemek ve soñki temizlevni keri almaq mümkün.
- Sazlamalarda açıq ve qoyu temalar, OLED, Fluid areketleri, telefondan idare ve Discord vaziyeti bar.

![Studio · AI DJ](../studio.png)

*Ekran resimlerinde uydurma yırlar ve stantsiyalar ile numüne profili kösterilgen.*

## Gizlilik

NkShawa ğayrıresmiy `ytmusicapi` kitaphanesini qullana. Tasdıqlanğan sorğu YouTube Music ve stantsiya qıdıruvı içün [Radio Browser][rb] hızmetine yollana. Yerli fayllarnı qıdıruv başta qapalı. Profil qlasörüni paylaşmañız.

`%LOCALAPPDATA%\NkShawa\Native8`

[Kiriş](Guide.md#account) · [Radio](Guide.md#radio) · [Derleme ve testler](BUILD.md) · [Menba kodu](../../src)

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
[rb]: https://api.radio-browser.info/
