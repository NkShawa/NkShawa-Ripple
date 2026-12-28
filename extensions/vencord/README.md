# NkShawaLyrics — Vencord Userplugin (NkShawa Ripple 10.0.0)

Локальний userplugin для **Vencord / Vesktop**, який показує синхронізовану бульбашку рядка пісні під власною карткою профілю та в картках друзів — коли плагін працює у глядача разом із NkShawa, а профіль співрозмовника містить сигнал сумісності. У штатному режимі сигнал з’являється при роботі плагіна на боці співрозмовника. Це не перевірка автентичності. Інші програми на тому самому ПК також можуть звернутися до localhost. 
   
Для профілю друга потрібен локальний збіг назви й виконавця у списках NkShawa та синхронізований текст із локального кешу або Studio. Позначка ♫ у звичайному полі виконавця видима всім, хто бачить активність. Слова з’являються лише у віджеті плагіна. У NkShawa увімкни Vencord у налаштуваннях Discord, а для показу своєї активності друзям також увімкни RPC, стандартні шаблони й час. Підтримується швидкість 1×. Без збігу бульбашка ховається.

## Приватність і принцип роботи (жодних рядків через RPC)
- **Текст пісні ніколи не передається через Discord RPC.**
- **Для себе (своя картка внизу + свій профіль):**
  - `native.ts` опитує `GET http://127.0.0.1:17846/now` **кожні 2 секунди** (у тому числі в простої як heartbeat для NkShawa), напряму з Electron main process (`node:http`, без заголовка `Origin`, без редиректів, ліміт `16 KiB`, таймаут `1200 мс`).
- **Для друга (відкрита картка профілю іншого користувача):**
  - Плагін перевіряє видиму активність у `PresenceStore.getActivities(userId)`:
    - `application_id === "1586063965748731956"` **або** `name === "NkShawa"`,
    - `state` закінчується на точний маркер **`" · ♫"`** (`artist` = `state` без суфікса),
    - `details` = назва композиції,
    - `timestamps.start` = Unix timestamp у мілісекундах (`ms = max(0, Date.now() - start)`).
  - Кожну **1 секунду** `native.ts` запитує локальний кеш текстів **глядача**:
    ```http
    GET http://127.0.0.1:17846/match?title=<encodeURIComponent>&artist=<encodeURIComponent>&ms=<elapsed>
    ```
  - Якщо `/match` недоступний (у глядача вимкнена NkShawa), або `active === false`, або `line` порожня — **нічого не відображається, без фолбеків**.
- **Без втручання в Discord:** не змінює статус, не читає токени й не звертається до Discord API.

## Контракт локального моста NkShawa (`127.0.0.1:17846`)
Обидва ендпоїнти (`/now` та `/match`) повертають однаковий JSON (`200 OK`):
```json
{
  "active": true,
  "title": "Назва треку",
  "artist": "Виконавець",
  "line": "Поточний синхронізований рядок"
}
```
Коли рядок неактивний: `{"active": false, "title": "", "artist": "", "line": ""}`.

## Vencord-патчі
1. **Власна нижня картка акаунта:** `#{intl::USER_PROFILE_ACCOUNT_POPOUT_BUTTON_A11Y_LABEL}` (аналогічно офіційному `SpotifyControls`).
2. **Картка профілю (User Popout / Modal / DM Side Profile):** `#{intl::USER_PROFILE_PRONOUNS}` (аналогічно офіційному `UserVoiceShow`).

## Структура
- `nkshawaLyrics/index.tsx` — Vencord userplugin (`definePlugin`, `definePluginSettings`, 2s `/now` heartbeat, 1s `/match` для друзів).
- `nkshawaLyrics/native.ts` — Electron main-process helper (`fetchNow`, `fetchMatch`).
- `nkshawaLyrics/protocol.ts` — чиста логіка парсингу, фільтрації `" · ♫"`, кодування `/match` і санітизації.
- `nkshawaLyrics/styles.css` — компактне оформлення під змінні тем Discord.
- `tests/protocol.test.ts` — unit-тести (`deno test`).

## Встановлення в дереві Vencord
1. Скопіюй `nkshawaLyrics/` у `Vencord/src/userplugins/nkshawaLyrics/`.
2. Збери Vencord (`pnpm build`) та увімкни **NkShawaLyrics** у налаштуваннях плагінів.

## Запуск тестів
```powershell
deno test --allow-net=127.0.0.1 --allow-read=. tests/protocol.test.ts
```
