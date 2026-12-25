<p align="center">
  <a href="../../CHANGELOG.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/CHANGELOG.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/CHANGELOG.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="CHANGELOG.md" title="Polski"><img alt="Polski" src="../buttons/pl-active.svg" width="86" height="32"></a>
  <a href="../de/CHANGELOG.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/CHANGELOG.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/CHANGELOG.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/CHANGELOG.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/CHANGELOG.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/CHANGELOG.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Strona główna</a> ·
  <a href="Guide.md">Poradnik</a> ·
  <a href="BUILD.md">Kompilacja</a> ·
  <a href="LANGUAGES.md">Języki</a>
</p>

# Historia zmian

## [9.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v9.0.0)

Wersje po 8.1.4 trafiły do testerów. Wydanie 9.0.0 łączy zmiany w odtwarzaczu, zsynchronizowanych tekstach i bibliotece.

[English](../../CHANGELOG.md) · [Українська](../uk/CHANGELOG.md)

## [8.1.4 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.4)

- W ustawieniach można połączyć [Last.fm, ListenBrainz lub obie usługi](Guide.md#scrobbling). Sesja prywatna wstrzymuje scrobbling, status Discord, historię lokalną i statystyki.
- Kolejka pokazuje łączny czas. Można zapisać ją jako playlistę, usunąć duplikaty, wyczyścić listę i cofnąć ostatnie czyszczenie. Wyłącznik czasowy może zatrzymać odtwarzanie po utworze.

## [8.1.3 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.3)

- Logo stacji widać w wyszukiwaniu, katalogu, na pasku transmisji i w miniodtwarzaczu. Gdy go brakuje, pozostaje ikona radia lub kod kraju. [Pobieranie w tle i pamięć podręczna](Guide.md#radio)
- W miniodtwarzaczu można regulować głośność, zatrzymać transmisję i wrócić do pełnego okna.

## [8.1.2 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.2)

- [Wspólna wyszukiwarka](Guide.md#radio) rozdziela muzykę i stacje, pokazuje liczbę wyników i filtry. Stacje można znaleźć po nazwie i otworzyć w katalogu. Nie trafiają do kolejki.
- Dokładne wyniki są pierwsze. Aplikacja zapamiętuje ostatnie zapytania, odrzuca spóźnione odpowiedzi i wyszukuje muzykę nawet przy awarii katalogu stacji.

## [8.1.1 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.1)

- Niezweryfikowane tagi Radio Browser zastąpiono krajem, językiem, kodekiem i przepływnością. Przycisk Radia Bajraktar otwiera oficjalną stronę bez automatycznego odtwarzania.

## [8.1.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.1.0)

- Pierwsze uruchomienie oferuje [85 wariantów języków i pisma](LANGUAGES.md), opcjonalne logowanie Google i krótki samouczek. Domyślny jest angielski. Białoruski ma biało-czerwono-białą flagę, a oba warianty krymskotatarskiego złotą tamgę na błękicie.
- Dodano wyszukiwarkę Radio Browser, karty stacji muzycznych i transmisje obsługiwanych stacji informacyjnych i publicystycznych. Testy obejmują tłumaczenia, wyszukiwanie oraz uruchamianie i zatrzymywanie transmisji lokalnej.

## [8.0.0 · Ripple](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v8.0.0)

Pierwsze wydanie dla Windows x64 w tym repozytorium.

- Polubienie w YouTube Music dotyczy właściwego utworu nawet po zmianie piosenki. Usunięto limit 250 utworów. Lokalne ulubione są oddzielne. Po chwilowym błędzie odczyt profilu jest ponawiany. Ustawienia pozwalają sprawdzić połączenie, ponownie się zalogować i odłączyć Google.
- Interfejs Slint, motywy, tła z okładek, animacje Fluid, kolejka i miniodtwarzacz. Studio zawiera AI DJ, przenikanie utworów, edytor LRC i statystyki. Dodano Discord Rich Presence, sterowanie przez sieć i skróty Windows.
- ZIP zawiera Pythona i ukraiński poradnik. Suma kontrolna jest w osobnym pliku. Repozytorium zawiera zasoby Slint, testy i skrypt pakujący. Ścieżkę Pythona dla Hybrid Demucs określa `NKSHAWA_STUDIO_PYTHON`.
