<p align="center">
  <a href="../../Guide.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/Guide.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/Guide.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="../pl/Guide.md" title="Polski"><img alt="Polski" src="../buttons/pl.svg" width="86" height="32"></a>
  <a href="../de/Guide.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/Guide.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/Guide.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/Guide.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="Guide.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh-active.svg" width="137" height="32"></a>
  <a href="../tt/Guide.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Baş saife</a> ·
  <a href="BUILD.md">Derleme</a> ·
  <a href="CHANGELOG.md">Deñişiklikler</a> ·
  <a href="LANGUAGES.md">Tiller</a>
</p>

# NkShawa Ripple qullanması

Arhivni tamamen açıñız ve **NkShawa-Ripple.exe** faylını işletip başlañız. `bridge.py`, `scrobble.py` ve `runtime` qlasörü programmanıñ yanında qalsın. Python paketke kirsetilgen.

Yañartmadan evel eski sürümni qapatıp yañısını ayrı qlasörge açıñız. Ekisi de bir Windows profilini qullana.

[Tilni](LANGUAGES.md) saylañız. İlk açılışta İngliz tili saylanğan. Google esabıñıznen kiriñiz ya da musafir olaraq devam etiñiz. Tilni deñiştirmek ya da tanışuvnı tekrarlamaq içün yuqarı sağ köşedeki alqağa basıñız.

<a id="radio"></a>

## Muzıka ve radio

**Ctrl + K** tuşlarına basıñız, yır, icracı ya da stantsiya adını yazıp **Enter** tuşuna basıñız. Radio stantsiyaları yırlarnıñ üstünde kösterile. Muzıka ya da radio bölügini saylap neticelerni süzmek mümkün. Sırağa tek yırlar qoşula.

Stantsiyanıñ malümatını körmek içün kartasına basıñız. Haber ve subet yayımları desteklengen stantsiyalarnı canlı diñlemek mümkün. Muzıka stantsiyaları içün katalog malümatı berile. Logotip qıdıruvda, katalogda ve kiçik çalğıçta körüne.

Tasdıqlanğan sorğu YouTube Music ve [Radio Browser][rb] hızmetine yollana. Stantsiyalar içün ilk 96 işaret qullanıla. 20-ge qadar qıdıruv neticesi eki daqqa saqlana. Logotipler HTTPS ile yüklene ve yedi künden soñ yañartıla bile. Server IP adresini köre. Bazı stantsiyalar şifrelenmegen HTTP qullana. Dörtkoşe dögme yayımnı toqtata.

<a id="account"></a>

## Kiriş ve begenmeler

👍 YouTube Music begenmelerini deñiştire. Yürek işareti yırnı bu bilgisayarda saylanğanlarğa qoşa.

Kitaphane yoq olsa, ağnı ve YouTube Music esabınıñ sazlamalarında bağlantını teşkeriñiz. Kerek olsa, yañıdan kiriñiz. Google bağlantısını kesmek bilgisayarda saqlanğan kiriş malümatını sile. Begenmeler esapta qala. Begenme tasdıqlanmasa, tekrar denemeden evel cedvelni yañartıñız.

<a id="scrobbling"></a>

## Skrobbling ve gizli oturım

Skrobbling başta qapalı. Sazlamalarda bir hızmetni ya da ekisini de bağlamaq mümkün.

- **ListenBrainz**. Şahsiy tokeniñizni [sazlamalardan][lb] kopiyalap token yerine yapıştırıñız ve bağlantını tasdıqlañız.
- **Last.fm**. [Programmanı qayd etiñiz][fm]. **API key** ve **Shared secret** qıymetlerini kirsetiñiz. Brauzerde izin berip çalğıçta tasdıqlañız. Paroliñizni çalğıçqa kirsetmeñiz.

Soñraki yırdan başlap hızmet yır adını, icracını, albomnı, müddetni ve başlav vaqtını ala. 30 saniyeden uzun yırnıñ yarısı ya da dört daqqası diñlengende, angi biri evel olsa, yır qayd etile. Teneffüs, ileri saruv ve radio sayılmay. Profil açıq ola bile. 500-ge qadar qayd tekrar yollanmaq içün saqlana. Bağlantını kesmek hızmetniñ anahtarlarını ve sırasını bilgisayardan sile.

Gizli oturım Discord vaziyetini gizley, skrobblingni, NkShawa tarihını ve statistikasını rejim qapatılğance ya da programma yañıdan açılğance toqtata. Sıra ve şimdiki yır saqlana. YouTube Music tarihınıñ sazlamaları deñişmey.

## Studiya ve sıra

AI DJ içinde yır, begenmeler ya da tarihnı saylañız. Oqlarnen sıranı deñiştiriñiz. Evelki sıranı bu oturımda qaytarmaq mümkün. Ses sazlamalarında azır sazlama, ekvalayzer ve 1–12 saniyelik keçişni saylañız. Taymer şimdiki yır bitkende muzıkanı toqtata bile.

Karaokede yır sözlerini satır-satır kirsetip satır ve sözlerniñ başını belgileñiz, LRC faylını saqlañız. Öz yazıñızdan saz qısmını ayırmaq içün [Hybrid Demucs](BUILD.md#demucs) bar.

| Tuşlar | Amal |
| --- | --- |
| `/` · `Ctrl + K` | Qıdıruv |
| `Space` · `Ctrl + Alt + Space` | Çaluv ya da teneffüs |
| `Esc` | Keri |
| `Alt + M` · `Ctrl + Alt + M` | Kiçik çalğıç |
| `Alt + Enter` · `← / →` | Qaplar galereyası |
| `Ctrl + Alt + ← / →` | Evelki ya da soñraki yır |
| `Ctrl + Alt + ↑ / ↓` | Ses seviyesi |

Telefondan idare içün işançlı hususiy IPv4 ağı kerek. HTTP oturımı 30 daqqağa qadar devam ete. Kod, adres ve profil malümatını başqalarınen paylaşmañız.

`%LOCALAPPDATA%\NkShawa\Native8` · `listening.bin` · `google.bin` · Windows DPAPI

[rb]: https://api.radio-browser.info/
[lb]: https://listenbrainz.org/settings/
[fm]: https://www.last.fm/api/account/create
