/*
 * NkShawaLyrics — Vencord userplugin for NkShawa Ripple 10.0.0 Constellation.
 *
 * Strictly private, dual opt-in synced lyric bubbles:
 * - NO lyric text is ever sent over Discord RPC.
 * - Own local NkShawa bridge is polled via `native.ts` (`GET http://127.0.0.1:17846/now`)
 *   every 2 seconds even while idle (heartbeat).
 * - Friend's profile card shows a bubble ONLY when:
 *   1. Friend's Discord Presence is NkShawa (`application_id === "1586063965748731956"` or `name === "NkShawa"`),
 *      `state` ends with `" · ♫"`, `details` is non-empty, and `timestamps.start` is Unix ms; AND
 *   2. Viewer's own local NkShawa `/match?title=...&artist=...&ms=...` returns `active: true` with a synced `line`.
 * - If `/now` or `/match` is unavailable or `active === false`, NOTHING is rendered (no fallbacks).
 */

import "./styles.css";

import { definePluginSettings } from "@api/Settings";
import ErrorBoundary from "@components/ErrorBoundary";
import definePlugin, { OptionType, PluginNative } from "@utils/types";
import { PresenceStore, React, UserStore, useStateFromStores } from "@webpack/common";

import {
    DiscordActivityLike,
    extractFriendMatchMeta,
    formatTrackMeta,
    HEARTBEAT_POLL_MS,
    INACTIVE_PAYLOAD,
    MATCH_POLL_MS,
    NowPayload,
    parseLyricResponse,
    resolveLyricSource,
} from "./protocol";

const Native = (
    typeof VencordNative !== "undefined"
        ? (VencordNative.pluginHelpers?.NkShawaLyrics as PluginNative<typeof import("./native")> | undefined)
        : undefined
);

const settings = definePluginSettings({
    showTrackMeta: {
        type: OptionType.BOOLEAN,
        description: "Show artist and track title under the synced lyric line",
        default: true,
    },
    showInProfiles: {
        type: OptionType.BOOLEAN,
        description: "Show synced lyric bubble in open user profile cards when both sides use NkShawa",
        default: true,
        restartNeeded: true,
    },
});

// Shared 2-second heartbeat store for `GET http://127.0.0.1:17846/now`
type Listener = (snapshot: NowPayload) => void;
let currentNow: NowPayload = INACTIVE_PAYLOAD;
let heartbeatTimer: ReturnType<typeof setInterval> | null = null;
const listeners = new Set<Listener>();

function publishNow(next: NowPayload) {
    if (
        currentNow.active === next.active &&
        currentNow.line === next.line &&
        currentNow.title === next.title &&
        currentNow.artist === next.artist
    ) {
        return;
    }
    currentNow = next;
    for (const fn of listeners) fn(currentNow);
}

async function pollNowHeartbeat() {
    if (!Native?.fetchNow) {
        publishNow(INACTIVE_PAYLOAD);
        return;
    }
    try {
        const res = await Native.fetchNow();
        if (!res?.ok || !res.body) {
            publishNow(INACTIVE_PAYLOAD);
            return;
        }
        publishNow(parseLyricResponse(res.body));
    } catch {
        publishNow(INACTIVE_PAYLOAD);
    }
}

function startHeartbeat() {
    if (heartbeatTimer !== null) return;
    void pollNowHeartbeat();
    heartbeatTimer = setInterval(() => {
        void pollNowHeartbeat();
    }, HEARTBEAT_POLL_MS);
}

function stopHeartbeat() {
    if (heartbeatTimer !== null) {
        clearInterval(heartbeatTimer);
        heartbeatTimer = null;
    }
    publishNow(INACTIVE_PAYLOAD);
}

function useOwnNow(): NowPayload {
    const [snap, setSnap] = React.useState<NowPayload>(currentNow);
    React.useEffect(() => {
        setSnap(currentNow);
        listeners.add(setSnap);
        return () => {
            listeners.delete(setSnap);
        };
    }, []);
    return snap;
}

function LyricBubble({ payload, compact }: { payload: NowPayload; compact?: boolean }) {
    const { showTrackMeta } = settings.use(["showTrackMeta"]);
    if (!payload.active || !payload.line) {
        return null;
    }
    const meta = formatTrackMeta(payload);
    return (
        <div
            className={compact ? "nkshawa-lyric-card nkshawa-lyric-profile" : "nkshawa-lyric-card"}
            role="status"
            aria-live="polite"
            title={meta ? `${meta} — ${payload.line}` : payload.line}
        >
            <div className="nkshawa-lyric-line">{payload.line}</div>
            {showTrackMeta && meta && (
                <div className="nkshawa-lyric-meta">{meta}</div>
            )}
        </div>
    );
}

function OwnLyricBubble({ compact }: { compact?: boolean }) {
    const snap = useOwnNow();
    return <LyricBubble payload={snap} compact={compact} />;
}

function FriendMatchLyricBubble({ userId }: { userId: string }) {
    const activities = useStateFromStores(
        [PresenceStore],
        () => PresenceStore.getActivities(userId) as DiscordActivityLike[],
        [userId],
    );
    const meta = extractFriendMatchMeta(activities);
    const [matched, setMatched] = React.useState<NowPayload>(INACTIVE_PAYLOAD);

    const title = meta?.title ?? "";
    const artist = meta?.artist ?? "";
    const startMs = meta?.startMs ?? 0;

    React.useEffect(() => {
        if (!title || !artist || startMs <= 0 || !Native?.fetchMatch) {
            setMatched(INACTIVE_PAYLOAD);
            return;
        }
        setMatched(INACTIVE_PAYLOAD);
        let disposed = false;
        let inFlight = false;

        const pollMatch = async () => {
            if (inFlight) return;
            inFlight = true;
            const elapsedMs = Math.max(0, Math.round(Date.now() - startMs));
            try {
                const res = await Native.fetchMatch(title, artist, elapsedMs);
                if (disposed) return;
                if (!res?.ok || !res.body) {
                    setMatched(INACTIVE_PAYLOAD);
                    return;
                }
                const parsed = parseLyricResponse(res.body);
                setMatched(prev =>
                    prev.active === parsed.active &&
                    prev.line === parsed.line &&
                    prev.title === parsed.title &&
                    prev.artist === parsed.artist
                        ? prev
                        : parsed,
                );
            } catch {
                if (!disposed) setMatched(INACTIVE_PAYLOAD);
            } finally { inFlight = false; }
        };

        void pollMatch();
        const timer = setInterval(() => {
            void pollMatch();
        }, MATCH_POLL_MS);

        return () => {
            disposed = true;
            clearInterval(timer);
        };
    }, [title, artist, startMs]);

    if (!meta) {
        return null;
    }
    return <LyricBubble payload={matched} compact />;
}

function ProfileLyricIndicator({ userId }: { userId?: string }) {
    const currentUserId = useStateFromStores([UserStore], () => UserStore.getCurrentUser()?.id);
    const source = resolveLyricSource(userId, currentUserId);

    if (source === "local") {
        return (
            <ErrorBoundary noop>
                <OwnLyricBubble compact />
            </ErrorBoundary>
        );
    }
    if (source === "friend" && userId) {
        return (
            <ErrorBoundary noop>
                <FriendMatchLyricBubble userId={userId} />
            </ErrorBoundary>
        );
    }
    return null;
}

export default definePlugin({
    name: "NkShawaLyrics",
    description:
        "Shows synced NkShawa Ripple lyric bubbles locally via 127.0.0.1:17846 (/now heartbeat & /match for friends sharing ' · ♫').",
    authors: [{ name: "NkShawa", id: 0n }],
    settings,

    patches: [
        {
            // 1. Own bottom-left account card (same anchor as Vencord SpotifyControls).
            find: "#{intl::USER_PROFILE_ACCOUNT_POPOUT_BUTTON_A11Y_LABEL}",
            replacement: {
                match: /(?<=\i\.jsxs?\)\()(\i),{(?=[^}]*?userTag:\i,occluded:)/,
                replace: "$self.PanelWrapper,{VencordOriginal:$1,",
            },
        },
        {
            // 2. User Popout, User Profile Modal, Direct Messages Side Profile
            //    (same verified Vencord anchor as UserVoiceShow).
            find: "#{intl::USER_PROFILE_PRONOUNS}",
            replacement: {
                match: /(user:(\i).{0,100}onClickDisplayName:\i,trailing:)(\i)/,
                replace: "$1[$self.ProfileLyricIndicator({userId:$2.id}),$3]",
            },
            predicate: () => settings.store.showInProfiles,
        },
    ],

    start() {
        startHeartbeat();
    },

    stop() {
        stopHeartbeat();
    },

    PanelWrapper({ VencordOriginal, ...props }: { VencordOriginal: React.ComponentType<any>; [key: string]: any }) {
        return (
            <>
                <VencordOriginal {...props} />
                <ErrorBoundary noop>
                    <OwnLyricBubble />
                </ErrorBoundary>
            </>
        );
    },

    ProfileLyricIndicator({ userId }: { userId: string }) {
        return <ErrorBoundary noop><ProfileLyricIndicator key={userId} userId={userId} /></ErrorBoundary>;
    },
});
