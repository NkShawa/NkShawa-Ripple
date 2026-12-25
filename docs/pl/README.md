<p align="center"><img src="../../assets/icon.png" width="84" alt="NkShawa"></p>
<h1 align="center">NkShawa · Ripple 9.0.0</h1>
<p align="center">
  <a href="../../README.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/README.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/README.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="README.md" title="Polski"><img alt="Polski" src="../buttons/pl-active.svg" width="86" height="32"></a>
  <a href="../de/README.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/README.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/README.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/README.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/README.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/README.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">Odtwarzacz muzyki dla Windows x64 napisany w Rust i Slint</p>
<p align="center"><a href="https://github.com/NkShawa/NkShawa-Ripple/releases/latest"><strong>Pobierz dla Windows</strong></a></p>
<p align="center">
  <a href="Guide.md">Poradnik</a> ·
  <a href="BUILD.md">Kompilacja</a> ·
  <a href="CHANGELOG.md">Historia zmian</a> ·
  <a href="LANGUAGES.md">Języki</a>
</p>

![Strona główna z odtwarzaczem, kolejką i propozycjami](../home.png)

Przeszukuj bibliotekę YouTube Music, układaj kolejkę z AI DJ i dostosuj brzmienie w studiu. Stacje radiowe znajdziesz po nazwie. Odtwarzacz ma własne okno. Logowanie do Google odbywa się w osobnym oknie przeglądarki.

## Pierwsze kroki

1. Pobierz archiwum **windows-x64.zip** oraz `SHA256SUMS.txt` ze [strony najnowszego wydania][release]. Pakiet nie ma podpisu cyfrowego. Porównaj sumę SHA-256 archiwum z opublikowaną wartością.
2. Rozpakuj całe archiwum i uruchom **NkShawa-Ripple.exe**. Pozostaw obok niego `bridge.py`, `scrobble.py` i folder `runtime`. Pakiet zawiera Pythona.
3. Wybierz [język interfejsu](LANGUAGES.md). Domyślnie wybrany jest angielski. Zaloguj się przez Google, żeby otworzyć bibliotekę, albo kontynuuj jako gość. Pierścień w prawym górnym rogu pozwala zmienić język i powtórzyć samouczek.

<details>
<summary>Zobacz wybór języka</summary>

![Wyszukiwanie języków, nazwy rodzime i angielskie oraz flagi](../setup.png)

</details>

## Wyszukiwanie muzyki i radia

Naciśnij **Ctrl + K**, wpisz tytuł utworu, wykonawcę lub nazwę stacji i naciśnij **Enter**. W widoku **Wszystko** stacje są nad muzyką. Karty **Muzyka** i **Radio** pokazują po jednej kategorii. **Odtwórz wszystko** dodaje do kolejki tylko muzykę.

![Osobne wyniki dla radia i muzyki](../search.png)

Kliknij kartę stacji, aby otworzyć ją w katalogu. Logo widać w wynikach i katalogu, a podczas transmisji także na dolnym pasku i w miniodtwarzaczu. Na żywo działają obsługiwane stacje informacyjne i publicystyczne. Stacje muzyczne mają opisy w katalogu. Przycisk przy Radiu Bajraktar otwiera stronę stacji.

<details>
<summary>Katalog stacji radiowych</summary>

![Katalog stacji radiowych](../radio.png)

</details>

## Funkcje odtwarzacza

| Zadanie | Jak to zrobić |
| --- | --- |
| Polubić w YouTube Music | Kliknij 👍 w odtwarzaczu. Ponowne kliknięcie usuwa polubienie. Sprawdź polubione utwory w bibliotece. |
| Zapisać na komputerze | Serce dodaje utwór do ulubionych w NkShawa bez zmiany polubień w Google. |
| Zapisywać odsłuchy | W ustawieniach scrobblingu połącz [Last.fm lub ListenBrainz](Guide.md#scrobbling). |
| Uporządkować kolejkę | W trybie edycji zapisz playlistę, usuń duplikaty, wyczyść kolejkę lub cofnij ostatnie czyszczenie. |
| Ułożyć miks | W **Studio → AI DJ** wybierz utwór, polubienia lub historię. Ustal kolejność przed zastąpieniem kolejki. |
| Dostosować dźwięk | W studiu wybierz profil, ustaw korektor i długość przenikania utworów. |
| Zsynchronizować tekst | W **Studio → Karaoke** oznacz czas wersów i słów, a potem zapisz plik LRC. |
| Wygląd | Pierścień otwiera wybór motywów, tryb OLED, animacje Fluid, matowe szkło i kształty okładek. |
| Inne urządzenia | Włącz sterowanie telefonem w zaufanej sieci prywatnej. Discord Rich Presence ma osobne ustawienia prywatności. |

![Studio · AI DJ](../studio.png)

*Zrzuty ekranu pokazują profil demonstracyjny z fikcyjnymi utworami i stacjami oraz wygenerowanymi okładkami.*

## Konta i prywatność

- NkShawa korzysta z nieoficjalnej biblioteki `ytmusicapi`. Dostęp do katalogu i tekstów zależy od usługi. [Przywracanie dostępu do biblioteki](Guide.md#account)
- Zatwierdzone zapytanie trafia do YouTube Music oraz do [Radio Browser][rb] w celu wyszukania stacji. [Szczegóły](Guide.md#radio)
- Skanowanie plików lokalnych jest domyślnie wyłączone. Nie udostępniaj profilu z folderu `%LOCALAPPDATA%\NkShawa\Native8`.

## Dla programistów

[Kompilacja i testy](BUILD.md) · [Weryfikacja tłumaczeń](LANGUAGES.md) · [Instalacja Hybrid Demucs](BUILD.md#demucs)

| Kod źródłowy | Funkcja |
| --- | --- |
| [ui/app.slint](../../ui/app.slint) · [assets](../../assets) | Interfejs, animacje i zasoby Windows |
| [src/main.rs](../../src/main.rs) | Nawigacja, kolejka i przejścia |
| [src/audio.rs](../../src/audio.rs) · [src/effects.rs](../../src/effects.rs) | Odtwarzanie i obróbka dźwięku |
| [src/bridge.rs](../../src/bridge.rs) · [bridge.py](../../bridge.py) | Katalog i komunikaty JSON |
| [src/language.rs](../../src/language.rs) · [locales](../../locales) | Wybór języka, słowniki i wyszukiwanie |
| [src/broadcast.rs](../../src/broadcast.rs) · [tests/test_stations.py](../../tests/test_stations.py) | Katalog stacji, transmisja i weryfikacja adresów |
| [src/ratings.rs](../../src/ratings.rs) | Synchronizacja polubień i weryfikacja sesji |
| [src/listening.rs](../../src/listening.rs) · [scrobble.py](../../scrobble.py) | Last.fm · ListenBrainz |
| [src/studio.rs](../../src/studio.rs) | Miksy, dźwięk, karaoke, motywy i statystyki |
| [src/discord.rs](../../src/discord.rs) · [src/remote.rs](../../src/remote.rs) | Status Discord i sterowanie przez sieć |
| [tests](../../tests) · [scripts](../../scripts) | Testy i pakowanie dla Windows |

Wersje zależności · [Cargo.lock](../../Cargo.lock) · [requirements.txt](../../requirements.txt)

[release]: https://github.com/NkShawa/NkShawa-Ripple/releases/latest
[rb]: https://api.radio-browser.info/
