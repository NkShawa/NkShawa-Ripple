import {
    buildMatchPath,
    extractFriendMatchMeta,
    formatTrackMeta,
    FRIEND_STATE_SUFFIX,
    HEARTBEAT_POLL_MS,
    MATCH_POLL_MS,
    MAX_LINE_CHARS,
    MAX_META_CHARS,
    MAX_RESPONSE_BYTES,
    NKSHAWA_APP_ID,
    NKSHAWA_APP_NAME,
    parseLyricResponse,
    resolveLyricSource,
    sanitizeText,
} from "../nkshawaLyrics/protocol.ts";

function assert(cond: unknown, msg: string): void {
    if (!cond) throw new Error(`Assertion failed: ${msg}`);
}

function assertEq<T>(actual: T, expected: T, msg: string): void {
    if (actual !== expected) {
        throw new Error(`Assertion failed (${msg}): expected ${JSON.stringify(expected)}, got ${JSON.stringify(actual)}`);
    }
}

Deno.test("polling intervals match contract (2s /now heartbeat, 1s /match)", () => {
    assertEq(HEARTBEAT_POLL_MS, 2000, "2s heartbeat");
    assertEq(MATCH_POLL_MS, 1000, "1s match");
    assertEq(FRIEND_STATE_SUFFIX, " · ♫", "exact opt-in suffix");
});

Deno.test("parseLyricResponse requires active=true and non-empty line (no fallbacks)", () => {
    const valid = parseLyricResponse(JSON.stringify({
        active: true,
        title: "  Constellation\nMix ",
        artist: "NkShawa\u202E",
        line: "Світло\r\nна   краях 🎵",
    }));
    assertEq(valid.active, true, "active");
    assertEq(valid.title, "Constellation Mix", "title sanitized");
    assertEq(valid.artist, "NkShawa", "artist sanitized");
    assertEq(valid.line, "Світло на краях 🎵", "line sanitized");
    assertEq(formatTrackMeta(valid), "NkShawa — Constellation Mix", "formatted meta");

    // No fallbacks: active=false, empty line, malformed JSON, oversized body all return inactive
    const rejected = [
        "",
        "{broken",
        JSON.stringify({ active: false, title: "A", artist: "B", line: "C" }),
        JSON.stringify({ active: true, title: "A", artist: "B", line: "" }),
        JSON.stringify({ active: true, title: "A", artist: "B", line: "   \n  " }),
        " ".repeat(MAX_RESPONSE_BYTES + 1),
    ];
    for (const raw of rejected) {
        const res = parseLyricResponse(raw);
        assertEq(res.active, false, `inactive for ${raw.slice(0, 32)}`);
        assertEq(res.line, "", "empty line");
    }
});

Deno.test("extractFriendMatchMeta accepts only NkShawa presence ending with ' · ♫' and timestamps.start", () => {
    const nowMs = 1_750_000_050_000;
    const startMs = 1_750_000_000_000;

    const byId = extractFriendMatchMeta(
        [
            {
                application_id: "999",
                name: "Spotify",
                details: "Other",
                state: `Artist${FRIEND_STATE_SUFFIX}`,
                timestamps: { start: startMs },
            },
            {
                application_id: NKSHAWA_APP_ID,
                name: "Custom",
                details: "Echoes",
                state: `NkShawa${FRIEND_STATE_SUFFIX}`,
                timestamps: { start: startMs },
            },
        ],
        nowMs,
    );
    assert(byId !== null, "matched by app_id");
    assertEq(byId!.title, "Echoes", "details -> title");
    assertEq(byId!.artist, "NkShawa", "suffix stripped");
    assertEq(byId!.elapsedMs, 50_000, "elapsed ms");

    const byName = extractFriendMatchMeta(
        [
            {
                application_id: "0",
                name: NKSHAWA_APP_NAME,
                details: "Night Drive",
                state: `Synth Band${FRIEND_STATE_SUFFIX}`,
                timestamps: { start: nowMs + 5000 }, // clock skew clamps to 0
            },
        ],
        nowMs,
    );
    assert(byName !== null, "matched by name NkShawa");
    assertEq(byName!.elapsedMs, 0, "future start clamps to 0");

    // Must hide if suffix missing, details empty, artist empty, or timestamps.start absent
    const invalidCases = [
        [{ application_id: NKSHAWA_APP_ID, name: NKSHAWA_APP_NAME, details: "Song", state: "Artist", timestamps: { start: startMs } }],
        [{ application_id: NKSHAWA_APP_ID, name: NKSHAWA_APP_NAME, details: "Song", state: `Artist · ♪`, timestamps: { start: startMs } }],
        [{ application_id: NKSHAWA_APP_ID, name: NKSHAWA_APP_NAME, details: "", state: `Artist${FRIEND_STATE_SUFFIX}`, timestamps: { start: startMs } }],
        [{ application_id: NKSHAWA_APP_ID, name: NKSHAWA_APP_NAME, details: "Song", state: FRIEND_STATE_SUFFIX, timestamps: { start: startMs } }],
        [{ application_id: NKSHAWA_APP_ID, name: NKSHAWA_APP_NAME, details: "Song", state: `Artist${FRIEND_STATE_SUFFIX}` }],
        [{ application_id: NKSHAWA_APP_ID, name: NKSHAWA_APP_NAME, details: "Song", state: `Artist${FRIEND_STATE_SUFFIX}`, timestamps: { start: 0 } }],
    ];
    for (const acts of invalidCases) {
        assertEq(extractFriendMatchMeta(acts, nowMs), null, "must hide invalid friend presence");
    }
});

Deno.test("buildMatchPath encodes title, artist, and integer elapsed ms safely", () => {
    const p = buildMatchPath("Пісня & Мікс", "A / B", 12345.7);
    assertEq(
        p,
        `/match?title=${encodeURIComponent("Пісня & Мікс")}&artist=${encodeURIComponent("A / B")}&ms=12346`,
        "properly encoded /match path",
    );
    assertEq(buildMatchPath("", "Artist", 1000), null, "rejects empty title");
    assertEq(buildMatchPath("Title", "", 1000), null, "rejects empty artist");
});

Deno.test("sanitizeText clamps Unicode emoji lengths safely", () => {
    const out = sanitizeText("🎧".repeat(MAX_LINE_CHARS + 30), MAX_LINE_CHARS);
    assertEq(Array.from(out).length, MAX_LINE_CHARS, "line clamped");
    const meta = sanitizeText("Я".repeat(MAX_META_CHARS + 10), MAX_META_CHARS);
    assertEq(Array.from(meta).length, MAX_META_CHARS, "meta clamped");
});

Deno.test("resolveLyricSource separates self (local) and friends (friend)", () => {
    assertEq(resolveLyricSource("100", "100"), "local", "self");
    assertEq(resolveLyricSource("200", "100"), "friend", "friend");
    assertEq(resolveLyricSource("", "100"), "none", "empty");
});

Deno.test("end-to-end loopback /now and /match contract verification", async () => {
    const server = Deno.serve({ hostname: "127.0.0.1", port: 0, onListen() {} }, req => {
        const url = new URL(req.url);
        if (url.pathname === "/now") {
            return new Response(
                JSON.stringify({ active: true, title: "Now Song", artist: "Me", line: "Мій рядок" }),
                { status: 200, headers: { "Content-Type": "application/json" } },
            );
        }
        if (url.pathname === "/match") {
            const title = url.searchParams.get("title") ?? "";
            const artist = url.searchParams.get("artist") ?? "";
            const ms = Number(url.searchParams.get("ms") ?? "-1");
            if (title === "Echoes" && artist === "NkShawa" && ms === 42000) {
                return new Response(
                    JSON.stringify({ active: true, title, artist, line: "Рядок із локального кешу" }),
                    { status: 200, headers: { "Content-Type": "application/json" } },
                );
            }
            return new Response(
                JSON.stringify({ active: false, title: "", artist: "", line: "" }),
                { status: 200, headers: { "Content-Type": "application/json" } },
            );
        }
        return new Response("not found", { status: 404 });
    });

    try {
        const port = (server.addr as Deno.NetAddr).port;
        const nowRes = await (await fetch(`http://127.0.0.1:${port}/now`)).text();
        assertEq(parseLyricResponse(nowRes).line, "Мій рядок", "/now contract");

        const matchPath = buildMatchPath("Echoes", "NkShawa", 42000)!;
        const matchRes = await (await fetch(`http://127.0.0.1:${port}${matchPath}`)).text();
        const matched = parseLyricResponse(matchRes);
        assertEq(matched.active, true, "/match active");
        assertEq(matched.line, "Рядок із локального кешу", "/match line");

        const missPath = buildMatchPath("Unknown", "Nobody", 1000)!;
        const missRes = await (await fetch(`http://127.0.0.1:${port}${missPath}`)).text();
        assertEq(parseLyricResponse(missRes).active, false, "/match miss hides bubble");
    } finally {
        await server.shutdown();
    }
});

Deno.test("native.ts hardcodes 127.0.0.1:17846 (/now & /match) without Origin or Discord tokens", async () => {
    const src = await Deno.readTextFile(new URL("../nkshawaLyrics/native.ts", import.meta.url));
    const codeOnly = src.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\/\/.*$/gm, "");
    assert(codeOnly.includes('const BRIDGE_HOST = "127.0.0.1"'), "loopback host");
    assert(codeOnly.includes("const BRIDGE_PORT = 17846"), "fixed port");
    assert(codeOnly.includes('const NOW_PATH = "/now"'), "/now path");
    assert(codeOnly.includes('const MATCH_PATH = "/match"'), "/match path");
    assert(!/origin/i.test(codeOnly), "no Origin header");
    assert(!/authorization|cookie|token/i.test(codeOnly), "no auth/cookies/tokens");
});
