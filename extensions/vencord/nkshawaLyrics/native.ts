/*
 * Vencord native helper (runs in Electron main process).
 * Queries ONLY the hardcoded loopback host `127.0.0.1:17846` (`/now` and `/match`)
 * via Node `node:http` with no `Origin` header, no redirects, and strict size/timeout caps.
 */

import type { IpcMainInvokeEvent } from "electron";
import * as http from "node:http";

const BRIDGE_HOST = "127.0.0.1";
const BRIDGE_PORT = 17846;
const NOW_PATH = "/now";
const MATCH_PATH = "/match";
const REQUEST_TIMEOUT_MS = 1200;
const MAX_BODY_BYTES = 16 * 1024;
const MAX_PARAM_CHARS = 120;

export interface NativeBridgeResult {
    ok: boolean;
    status: number;
    body: string;
}

function sanitizeParam(raw: unknown): string {
    if (typeof raw !== "string") return "";
    const cleaned = raw
        .replace(/[\u0000-\u001F\u007F-\u009F\u202A-\u202E\u2066-\u2069]/g, " ")
        .replace(/\s+/g, " ")
        .trim();
    if (!cleaned) return "";
    const chars = Array.from(cleaned);
    return chars.length <= MAX_PARAM_CHARS ? cleaned : chars.slice(0, MAX_PARAM_CHARS).join("");
}

function requestLoopback(path: string): Promise<NativeBridgeResult> {
    return new Promise(resolve => {
        let settled = false;
        const finish = (res: NativeBridgeResult) => {
            if (!settled) {
                settled = true;
                resolve(res);
            }
        };

        const req = http.request(
            {
                hostname: BRIDGE_HOST,
                port: BRIDGE_PORT,
                path,
                method: "GET",
                timeout: REQUEST_TIMEOUT_MS,
                headers: {
                    Accept: "application/json",
                    "Cache-Control": "no-store",
                },
            },
            res => {
                const status = res.statusCode ?? 0;
                if (status !== 200) {
                    res.resume();
                    finish({ ok: false, status, body: "" });
                    return;
                }

                const chunks: Buffer[] = [];
                let total = 0;

                res.on("data", (chunk: Buffer) => {
                    total += chunk.length;
                    if (total > MAX_BODY_BYTES) {
                        req.destroy();
                        finish({ ok: false, status: 413, body: "" });
                        return;
                    }
                    chunks.push(chunk);
                });

                res.on("end", () => {
                    finish({
                        ok: true,
                        status,
                        body: Buffer.concat(chunks).toString("utf8"),
                    });
                });

                res.on("error", () => {
                    finish({ ok: false, status: 0, body: "" });
                });
            },
        );

        req.on("timeout", () => {
            req.destroy();
            finish({ ok: false, status: 0, body: "" });
        });

        req.on("error", () => {
            finish({ ok: false, status: 0, body: "" });
        });

        req.end();
    });
}

/** Poll `GET http://127.0.0.1:17846/now` (also acts as the 2s plugin heartbeat). */
export function fetchNow(_event: IpcMainInvokeEvent): Promise<NativeBridgeResult> {
    return requestLoopback(NOW_PATH);
}

/** Query viewer's local NkShawa lyric cache via `GET http://127.0.0.1:17846/match?title=...&artist=...&ms=...`. */
export function fetchMatch(
    _event: IpcMainInvokeEvent,
    title: string,
    artist: string,
    ms: number,
): Promise<NativeBridgeResult> {
    const cleanTitle = sanitizeParam(title);
    const cleanArtist = sanitizeParam(artist);
    if (!cleanTitle || !cleanArtist || typeof ms !== "number" || !Number.isFinite(ms)) {
        return Promise.resolve({ ok: false, status: 400, body: "" });
    }
    const safeMs = Math.max(0, Math.round(ms));
    const path = `${MATCH_PATH}?title=${encodeURIComponent(cleanTitle)}&artist=${encodeURIComponent(cleanArtist)}&ms=${safeMs}`;
    return requestLoopback(path);
}
