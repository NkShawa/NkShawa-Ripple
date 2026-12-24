<p align="center">
  <a href="../../Guide.md" title="English"><img alt="English" src="../buttons/en.svg" width="101" height="32"></a>
  <a href="../uk/Guide.md" title="Українська"><img alt="Українська" src="../buttons/uk.svg" width="126" height="32"></a>
  <a href="../ru/Guide.md" title="Русский"><img alt="Русский" src="../buttons/ru.svg" width="103" height="32"></a>
  <a href="Guide.md" title="Polski"><img alt="Polski" src="../buttons/pl-active.svg" width="86" height="32"></a>
  <a href="../de/Guide.md" title="Deutsch"><img alt="Deutsch" src="../buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="../fr/Guide.md" title="Français"><img alt="Français" src="../buttons/fr.svg" width="106" height="32"></a>
  <a href="../es/Guide.md" title="Español"><img alt="Español" src="../buttons/es.svg" width="101" height="32"></a>
  <a href="../be/Guide.md" title="Беларуская"><img alt="Беларуская" src="../buttons/be.svg" width="132" height="32"></a>
  <a href="../crh/Guide.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="../buttons/crh.svg" width="137" height="32"></a>
  <a href="../tt/Guide.md" title="Татарча"><img alt="Татарча" src="../buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="README.md">Strona główna</a> ·
  <a href="BUILD.md">Kompilacja</a> ·
  <a href="CHANGELOG.md">Historia zmian</a> ·
  <a href="LANGUAGES.md">Języki</a>
</p>

# Poradnik użytkownika NkShawa Ripple

## Pierwsze kroki

Rozpakuj całe archiwum i uruchom **NkShawa-Ripple.exe**. Pozostaw obok niego `bridge.py`, `scrobble.py` i folder `runtime`. Pakiet zawiera Pythona.

Przed aktualizacją zamknij odtwarzacz. Rozpakuj nową wersję do osobnego folderu. Obie wersje korzystają z tego samego profilu Windows.

Wybierz [język interfejsu](LANGUAGES.md). Domyślnie wybrany jest angielski. Zaloguj się przez Google, żeby otworzyć bibliotekę, albo kontynuuj jako gość. Pierścień w prawym górnym rogu pozwala zmienić język i powtórzyć samouczek.

Wyszukaj język kodem `uk`, `be` lub `crh`. Ostatni wyświetli oba warianty krymskotatarskiego. Jeśli biblioteka jest już podłączona, nie trzeba logować się ponownie.

Naciśnij **/**, by wyszukać utwór. W menu **⋯** dodaj go jako następny lub na końcu kolejki. Utwórz playlistę na komputerze i dodawaj utwory z tego samego menu.

<a id="radio"></a>

## Wyszukiwanie muzyki i radia

Naciśnij **Ctrl + K**, wpisz tytuł utworu, wykonawcę lub nazwę stacji i naciśnij **Enter**. W widoku **Wszystko** stacje są nad muzyką. Karty **Muzyka** i **Radio** pokazują po jednej kategorii. **Odtwórz wszystko** dodaje do kolejki tylko muzykę.

Wyszukaj stację po nazwie. Jeśli są też utwory, u góry pojawią się maksymalnie dwie stacje. Przycisk **Radio** obok wyszukiwarki otwiera katalog. Na pasku transmisji ustaw głośność lub zatrzymaj odtwarzanie przyciskiem z kwadratem.

Kliknij kartę stacji, aby otworzyć ją w katalogu. Logo widać w wynikach i katalogu, a podczas transmisji także na dolnym pasku i w miniodtwarzaczu. Na żywo działają obsługiwane stacje informacyjne i publicystyczne. Stacje muzyczne mają opisy w katalogu. Przycisk przy Radiu Bajraktar otwiera stronę stacji.

Zapytanie trafia do YouTube Music i [Radio Browser][rb] po zatwierdzeniu. Filtry zmieniają widok. Wyszukiwanie stacji obejmuje 96 pierwszych znaków. Pomija teksty krótsze niż dwa znaki, zaczynające się od `www.` lub zawierające `/`, `\` albo `@`. Aplikacja zapamiętuje do 20 zapytań na dwie minuty. Odświeżenie pomija pamięć podręczną.

Logotypy są pobierane przez HTTPS podczas przewijania. Serwer widzi adres IP, ale nie zapytanie ani dane Google. Pamięć okładek odświeża je przy kolejnym żądaniu po siedmiu dniach. Zamiast brakującego logo pojawia się ikona radia, kod kraju lub FM. Katalog nie wymaga Google. Podczas słuchania Windows łączy się ze stacją, czasami przez nieszyfrowany HTTP.

<a id="account"></a>

## Logowanie i polubienia

W ustawieniach połącz YouTube Music i zaloguj się przez Google. Otwórz polubione utwory w bibliotece. Pierścień wokół 👍 oznacza ładowanie. Kliknij 👍 w odtwarzaczu lub w menu utworu. Drugie kliknięcie usuwa polubienie. Serce zapisuje ulubione tylko na tym komputerze.

Gdy biblioteka zniknie, poczekaj na przywrócenie sesji, sprawdź sieć i połączenie w ustawieniach konta. W razie potrzeby zaloguj się ponownie. Odłączenie Google usuwa tylko lokalną sesję. Przed powtórzeniem niepotwierdzonego polubienia odśwież listę.

<a id="scrobbling"></a>

## Scrobbling i sesja prywatna

Scrobbling jest domyślnie wyłączony. W ustawieniach połącz jedną lub obie usługi.

- **ListenBrainz**. Skopiuj token z [ustawień ListenBrainz][lb], wklej go w pole tokenu i połącz konto.
- **Last.fm**. [Zarejestruj aplikację][fm]. Wpisz **API key** i **Shared secret**, połącz konto i zezwól na dostęp w przeglądarce. Wróć do odtwarzacza i potwierdź. Nie wpisuj w nim hasła.

Od kolejnego utworu usługa otrzymuje tytuł, wykonawcę, album, jeśli jest znany, długość i godzinę rozpoczęcia. Historia obejmuje utwory dłuższe niż 30 sekund po odsłuchaniu połowy lub czterech minut, zależnie od tego, co nastąpi wcześniej. Pauzy, przewijanie i radio są pomijane. [Zasada Last.fm][rule] dotyczy też [ListenBrainz][listen].

Dotyczy to również włączonych utworów lokalnych. Profil może być publiczny. Po awarii do 500 wpisów czeka na ponowienie wysyłki. Odłączenie usuwa z komputera klucze i kolejkę usługi. Sesja prywatna ukrywa status Discord i wstrzymuje scrobbling, historię i statystyki NkShawa do wyłączenia lub restartu. Kolejka i bieżący utwór są zapisywane. Ustawienia historii YouTube Music pozostają bez zmian.

## Odtwarzacz i studio

W kolejce możesz zapisać playlistę, usunąć duplikaty lub wyczyścić listę. Cofnięcie działa do kolejnej zmiany. Znak ≥ oznacza brak niektórych czasów trwania. Zatrzymanie po utworze ma pierwszeństwo przed powtarzaniem i przenikaniem. Ręczna zmiana utworu anuluje wyłącznik.

Przycisk z falą otwiera studio. AI DJ tworzy miks z utworu, polubień lub historii. Dwie ostatnie opcje wymagają logowania. Zmień kolejność strzałkami. Poprzednią kolejkę przywrócisz w tej samej sesji. Radio utworu dobiera kolejne piosenki po zakończeniu kolejki.

Ustaw korektor i zapisz `preset.json`. Przenikanie trwa 1–12 sekund, jeśli kolejny utwór jest gotowy. Może być pomijane przy krótkich i powtarzanych utworach. Profil karaoke osłabia środek miksu stereo, czasem również instrumenty. Oddzielny podkład wymaga [dodatkowego modelu](BUILD.md#demucs).

W karaoke wybierz bieżący utwór, wprowadź tekst i zaznacz podczas słuchania początki wersów lub słów. Przechodź między wersami za pomocą − i +. Zapisz LRC i otwórz folder. W ustawieniach możesz wyłączyć efekty Fluid i szkła. Wyeksportuj `theme.json`, by przenieść kolory.

## Skróty klawiszowe

| Klawisze | Czynność |
| --- | --- |
| `/` · `Ctrl + K` | Wyszukiwanie |
| `Space` | Odtwarzanie i pauza |
| `Esc` | Zamknij panel lub wróć |
| `Alt + M` | Miniodtwarzacz |
| `Alt + Enter` | Otwórz galerię karty pod kursorem |
| `←` · `→` | Przeglądaj okładki |
| `Ctrl + Alt + Space` | Odtwarzanie i pauza |
| `Ctrl + Alt + ← / →` | Poprzedni lub następny utwór |
| `Ctrl + Alt + ↑ / ↓` | Głośność |
| `Ctrl + Alt + M` | Miniodtwarzacz |

Skróty globalne działają, jeśli Windows może je zarejestrować i są wolne.

## Konta i prywatność

Discord Rich Presence pokazuje aktualny utwór. Możesz ukryć pliki lokalne, okładki i status podczas pauzy. Aby sterować z telefonu, połącz się z tą samą zaufaną siecią prywatną IPv4, otwórz wyświetlony adres i wpisz kod. Sesja HTTP trwa do 30 minut. Zachowaj adres i kod dla siebie.

Skanowanie lokalne jest domyślnie wyłączone. Po włączeniu obejmuje foldery muzyki i importu. Wyszukiwanie okładek wysyła tytuły i wykonawców do YouTube Music. Folder profilu Windows to `%LOCALAPPDATA%\NkShawa\Native8`.

| Plik lub folder | Zawartość |
| --- | --- |
| `listening.bin` · `google.bin` | Klucze scrobblingu, oczekujące wpisy i sesja Google chronione przez Windows DPAPI |
| `AuthBrowser` | Oddzielny profil przeglądarki do logowania |
| `state.json` · `studio-library.json` | Ustawienia, kolejka, playlisty i historia |
| `catalog.sqlite3` · `Covers` · `AudioCache` | Pamięć podręczna katalogu, okładek i audio |
| `Studio` · `Import` | Teksty, ustawienia dźwięku, statystyki, motywy, eksport i pliki do importu |

W zgłoszeniu podaj wersje NkShawa i Windows, kroki i treść błędu bez danych osobowych. Nie publikuj profilu, plików cookie, nagłówków żądań ani kodów dostępu.

[rb]: https://api.radio-browser.info/
[lb]: https://listenbrainz.org/settings/
[fm]: https://www.last.fm/api/account/create
[rule]: https://www.last.fm/api/scrobbling
[listen]: https://listenbrainz.readthedocs.io/en/latest/users/api/core.html
