/**
 * Pure protocol, validation, sanitization, and match-query helpers for NkShawaLyrics.
 * Zero Discord/Vencord/Electron runtime dependencies so it can be unit-tested standalone.
 */

export const BRIDGE_HOST = "127.0.0.1";
export const BRIDGE_PORT = 17846;
export const NOW_PATH = "/now";
export const MATCH_PATH = "/match";

export const NKSHAWA_APP_ID = "1586063965748731956";
export const NKSHAWA_APP_NAME = "NkShawa";
export const FRIEND_STATE_SUFFIX = " · ♫";

export const HEARTBEAT_POLL_MS = 2000;
export const MATCH_POLL_MS = 1000;

export const MAX_RESPONSE_BYTES = 16 * 1024;
export const MAX_META_CHARS = 120;
export const MAX_LINE_CHARS = 220;

export interface NowPayload {
    active: boolean;
    title: string;
    artist: string;
    line: string;
}

export interface DiscordActivityLike {
    application_id?: unknown;
    name?: unknown;
    details?: unknown;
    state?: unknown;
    timestamps?: {
        start?: unknown;
        end?: unknown;
    } | null;
}

export interface FriendTrackMeta {
    title: string;
    artist: string;
    startMs: number;
    elapsedMs: number;
}

export type LyricSource = "local" | "friend" | "none";

export const INACTIVE_PAYLOAD: Readonly<NowPayload> = Object.freeze({
    active: false,
    title: "",
    artist: "",
    line: "",
});

/** Strip control and bidi override characters, collapse whitespace, clamp by Unicode code points. */
export function sanitizeText(raw: unknown, maxChars: number): string {
    if (typeof raw !== "string") return "";
    const cleaned = raw
        .replace(/[\u0000-\u001F\u007F-\u009F\u202A-\u202E\u2066-\u2069]/g, " ")
        .replace(/\s+/g, " ")
        .trim();
    if (!cleaned) return "";
    const chars = Array.from(cleaned);
    return chars.length <= maxChars ? cleaned : chars.slice(0, maxChars).join("");
}

/**
 * Strictly parse and validate a `/now` or `/match` JSON response.
 * No fallbacks: requires `active === true` AND a non-empty synced `line`.
 */
export function parseLyricResponse(rawBody: string): NowPayload {
    if (typeof rawBody !== "string" || rawBody.length === 0 || rawBody.length > MAX_RESPONSE_BYTES) {
        return INACTIVE_PAYLOAD;
    }
    let parsed: unknown;
    try {
        parsed = JSON.parse(rawBody);
    } catch {
        return INACTIVE_PAYLOAD;
    }
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
        return INACTIVE_PAYLOAD;
    }
    const obj = parsed as Record<string, unknown>;
    if (obj.active !== true) {
        return INACTIVE_PAYLOAD;
    }
    const line = sanitizeText(obj.line, MAX_LINE_CHARS);
    if (!line) {
        return INACTIVE_PAYLOAD;
    }
    const title = sanitizeText(obj.title, MAX_META_CHARS);
    const artist = sanitizeText(obj.artist, MAX_META_CHARS);
    return { active: true, title, artist, line };
}

/** Format track subtitle (`Artist — Title`, or whichever field is present). */
export function formatTrackMeta(payload: NowPayload): string {
    if (payload.artist && payload.title) return `${payload.artist} — ${payload.title}`;
    return payload.title || payload.artist;
}

/**
 * Decide which data source to use for a profile card:
 * - Own profile (`targetUserId === currentUserId`): local `/now` heartbeat.
 * - Any other user: friend `/match` lookup driven by their NkShawa presence.
 */
export function resolveLyricSource(
    targetUserId: string | null | undefined,
    currentUserId: string | null | undefined,
): LyricSource {
    if (!targetUserId || typeof targetUserId !== "string") return "none";
    if (currentUserId && targetUserId === currentUserId) return "local";
    return "friend";
}

/**
 * Extract track metadata from a friend's visible Discord Rich Presence.
 * Strictly requires ALL of:
 * 1. `application_id === "1586063965748731956"` OR `name === "NkShawa"`
 * 2. `state` ends with the exact opt-in marker `" · ♫"` (`artist` = state without suffix)
 * 3. non-empty `details` (`title`)
 * 4. finite positive `timestamps.start` (Unix milliseconds)
 */
export function extractFriendMatchMeta(
    activities: readonly DiscordActivityLike[] | null | undefined,
    nowMs: number = Date.now(),
): FriendTrackMeta | null {
    if (!Array.isArray(activities) || activities.length === 0) {
        return null;
    }
    for (const act of activities) {
        if (!act || typeof act !== "object") continue;
        const isNkShawa =
            act.application_id === NKSHAWA_APP_ID ||
            act.name === NKSHAWA_APP_NAME;
        if (!isNkShawa) continue;

        if (typeof act.state !== "string" || !act.state.endsWith(FRIEND_STATE_SUFFIX)) {
            continue;
        }
        const rawArtist = act.state.slice(0, act.state.length - FRIEND_STATE_SUFFIX.length);
        const artist = sanitizeText(rawArtist, MAX_META_CHARS);
        const title = sanitizeText(act.details, MAX_META_CHARS);
        const startMs = act.timestamps?.start;
        if (
            !title ||
            !artist ||
            typeof startMs !== "number" ||
            !Number.isFinite(startMs) ||
            startMs <= 0
        ) {
            continue;
        }
        const elapsedMs = Math.max(0, Math.round(nowMs - startMs));
        return { title, artist, startMs, elapsedMs };
    }
    return null;
}

/** Build the safe encoded `/match` path for `native.ts`. */
export function buildMatchPath(title: string, artist: string, elapsedMs: number): string | null {
    const cleanTitle = sanitizeText(title, MAX_META_CHARS);
    const cleanArtist = sanitizeText(artist, MAX_META_CHARS);
    if (!cleanTitle || !cleanArtist || !Number.isFinite(elapsedMs)) {
        return null;
    }
    const safeMs = Math.max(0, Math.round(elapsedMs));
    return `${MATCH_PATH}?title=${encodeURIComponent(cleanTitle)}&artist=${encodeURIComponent(cleanArtist)}&ms=${safeMs}`;
}
