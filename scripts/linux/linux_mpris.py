#!/usr/bin/env python3
"""Linux desktop integration worker for NkShawa Ripple.

Provides:
- MPRIS2 (org.mpris.MediaPlayer2.nkshawa) over the session D-Bus (GDBus / python3-gi)
- StatusNotifierItem system tray + D-Bus menu (org.kde.StatusNotifierItem)
- Optional X11 global media keys (XF86Audio* + Ctrl+Alt shortcuts) via libX11

Communicates with the Rust host via newline-delimited JSON on stdin/stdout.
Degrades gracefully when D-Bus, python3-gi, or X11 are unavailable (e.g. headless CI).
"""

from __future__ import annotations

import ctypes
import json
import os
import sys
import threading
from pathlib import Path
from typing import Any, Callable

MPRIS_BUS_NAME = "org.mpris.MediaPlayer2.nkshawa"
MPRIS_OBJECT_PATH = "/org/mpris/MediaPlayer2"
SNI_OBJECT_PATH = "/StatusNotifierItem"
MENU_OBJECT_PATH = "/MenuBar"

MPRIS_XML = """
<node>
  <interface name="org.mpris.MediaPlayer2">
    <method name="Raise"/>
    <method name="Quit"/>
    <property name="CanQuit" type="b" access="read"/>
    <property name="CanRaise" type="b" access="read"/>
    <property name="HasTrackList" type="b" access="read"/>
    <property name="Identity" type="s" access="read"/>
    <property name="DesktopEntry" type="s" access="read"/>
    <property name="SupportedUriSchemes" type="as" access="read"/>
    <property name="SupportedMimeTypes" type="as" access="read"/>
  </interface>
  <interface name="org.mpris.MediaPlayer2.Player">
    <method name="Next"/>
    <method name="Previous"/>
    <method name="Pause"/>
    <method name="PlayPause"/>
    <method name="Stop"/>
    <method name="Play"/>
    <method name="Seek"><arg direction="in" name="Offset" type="x"/></method>
    <method name="SetPosition">
      <arg direction="in" name="TrackId" type="o"/>
      <arg direction="in" name="Position" type="x"/>
    </method>
    <signal name="Seeked"><arg name="Position" type="x"/></signal>
    <property name="PlaybackStatus" type="s" access="read"/>
    <property name="Rate" type="d" access="readwrite"/>
    <property name="Metadata" type="a{sv}" access="read"/>
    <property name="Volume" type="d" access="readwrite"/>
    <property name="Position" type="x" access="read"/>
    <property name="MinimumRate" type="d" access="read"/>
    <property name="MaximumRate" type="d" access="read"/>
    <property name="CanGoNext" type="b" access="read"/>
    <property name="CanGoPrevious" type="b" access="read"/>
    <property name="CanPlay" type="b" access="read"/>
    <property name="CanPause" type="b" access="read"/>
    <property name="CanSeek" type="b" access="read"/>
    <property name="CanControl" type="b" access="read"/>
  </interface>
</node>
"""

SNI_XML = """
<node>
  <interface name="org.kde.StatusNotifierItem">
    <method name="Activate">
      <arg name="x" type="i" direction="in"/>
      <arg name="y" type="i" direction="in"/>
    </method>
    <method name="SecondaryActivate">
      <arg name="x" type="i" direction="in"/>
      <arg name="y" type="i" direction="in"/>
    </method>
    <method name="Scroll">
      <arg name="delta" type="i" direction="in"/>
      <arg name="orientation" type="s" direction="in"/>
    </method>
    <signal name="NewTitle"/>
    <signal name="NewIcon"/>
    <signal name="NewStatus"><arg name="status" type="s"/></signal>
    <property name="Category" type="s" access="read"/>
    <property name="Id" type="s" access="read"/>
    <property name="Title" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="IconName" type="s" access="read"/>
    <property name="IconThemePath" type="s" access="read"/>
    <property name="ItemIsMenu" type="b" access="read"/>
    <property name="Menu" type="o" access="read"/>
  </interface>
</node>
"""

DBUSMENU_XML = """
<node>
  <interface name="com.canonical.dbusmenu">
    <method name="GetLayout">
      <arg name="parentId" type="i" direction="in"/>
      <arg name="recursionDepth" type="i" direction="in"/>
      <arg name="propertyNames" type="as" direction="in"/>
      <arg name="revision" type="u" direction="out"/>
      <arg name="layout" type="(ia{sv}av)" direction="out"/>
    </method>
    <method name="Event">
      <arg name="id" type="i" direction="in"/>
      <arg name="eventId" type="s" direction="in"/>
      <arg name="data" type="v" direction="in"/>
      <arg name="timestamp" type="u" direction="in"/>
    </method>
    <method name="AboutToShow">
      <arg name="id" type="i" direction="in"/>
      <arg name="needUpdate" type="b" direction="out"/>
    </method>
    <signal name="LayoutUpdated">
      <arg name="revision" type="u"/>
      <arg name="parent" type="i"/>
    </signal>
    <property name="Version" type="u" access="read"/>
    <property name="Status" type="s" access="read"/>
  </interface>
</node>
"""

TRAY_MENU_ACTIONS = [
    (1, "show", "Show NkShawa"),
    (2, "prev", "Previous"),
    (3, "play", "Play / pause"),
    (4, "next", "Next"),
    (5, "lyrics", "Lyrics"),
    (6, "queue", "Queue"),
    (7, "quit", "Quit"),
]

# X11 keysyms for hardware media keys and Ctrl+Alt fallback shortcuts.
X11_MEDIA_KEYSYMS = {
    0x1008FF14: "play-pause",  # XF86AudioPlay
    0x1008FF31: "play-pause",  # XF86AudioPause
    0x1008FF17: "next",        # XF86AudioNext
    0x1008FF16: "prev",        # XF86AudioPrev
    0x1008FF15: "stop",        # XF86AudioStop
    0x1008FF13: "vol-up",      # XF86AudioRaiseVolume
    0x1008FF11: "vol-down",    # XF86AudioLowerVolume
    0x1008FF12: "mute",        # XF86AudioMute
}

X11_COMBO_KEYSYMS = {
    0x0020: "play-pause",  # Space
    0xFF53: "next",        # Right
    0xFF51: "prev",        # Left
    0xFF52: "vol-up",      # Up
    0xFF54: "vol-down",    # Down
    0x006C: "lyrics",      # l
    0x006B: "queue",       # k
    0x006D: "mini",        # m
}


def clamp(value: float, lo: float, hi: float) -> float:
    return max(lo, min(hi, float(value)))


def seconds_to_us(seconds: float) -> int:
    return max(0, int(round(max(0.0, float(seconds)) * 1_000_000)))


def us_to_seconds(microseconds: int) -> float:
    return max(0.0, float(microseconds) / 1_000_000.0)


def build_mpris_metadata(state: dict[str, Any]) -> dict[str, Any]:
    """Build a pure-Python representation of MPRIS2 Metadata from host state."""
    epoch = int(state.get("epoch") or 0)
    if epoch <= 0:
        return {}
    meta: dict[str, Any] = {
        "mpris:trackid": f"/org/nkshawa/Ripple/track/{epoch}",
        "xesam:title": str(state.get("title") or ""),
        "xesam:artist": [str(state.get("artist") or "")],
        "xesam:album": str(state.get("album") or ""),
    }
    duration = float(state.get("duration") or 0.0)
    if duration > 0.0:
        meta["mpris:length"] = seconds_to_us(duration)
    cover_path = str(state.get("cover_path") or "").strip()
    if cover_path:
        p = Path(cover_path)
        if p.is_absolute() and p.is_file():
            meta["mpris:artUrl"] = p.as_uri()
    return meta


def compute_seek_target(position_s: float, duration_s: float, offset_us: int) -> float:
    """Apply a relative MPRIS Seek(offset_us) clamped to [0, duration]."""
    target = float(position_s) + (float(offset_us) / 1_000_000.0)
    if duration_s > 0.0:
        return clamp(target, 0.0, duration_s)
    return max(0.0, target)


def menu_action_for_id(item_id: int) -> str | None:
    for cid, action, _ in TRAY_MENU_ACTIONS:
        if cid == item_id:
            return action
    return None


class DesktopState:
    """Thread-safe snapshot of current playback state for MPRIS2 + Tray."""

    def __init__(self) -> None:
        self._lock = threading.Lock()
        self.active: bool = False
        self.epoch: int = 0
        self.title: str = ""
        self.artist: str = ""
        self.album: str = ""
        self.cover_path: str = ""
        self.playing: bool = False
        self.can_next: bool = False
        self.position: float = 0.0
        self.duration: float = 0.0
        self.rate: float = 1.0
        self.volume: float = 1.0
        self.labels: dict[str, str] = {action: label for _, action, label in TRAY_MENU_ACTIONS}
        self.icon_path: str = ""

    def apply_message(self, msg: dict[str, Any]) -> str:
        op = str(msg.get("op") or "")
        with self._lock:
            if op == "labels":
                raw = msg.get("labels")
                if isinstance(raw, dict):
                    for _, action, _ in TRAY_MENU_ACTIONS:
                        if isinstance(raw.get(action), str) and raw[action].strip():
                            self.labels[action] = raw[action].strip()
                icon = msg.get("icon_path")
                if isinstance(icon, str):
                    self.icon_path = icon
                return "labels"
            if op == "clear":
                self.active = False
                self.playing = False
                self.epoch = 0
                self.position = 0.0
                self.duration = 0.0
                return "state"
            if op == "state":
                self.active = True
                self.epoch = int(msg.get("epoch") or 0)
                self.title = str(msg.get("title") or "")
                self.artist = str(msg.get("artist") or "")
                self.album = str(msg.get("album") or "")
                self.cover_path = str(msg.get("cover_path") or "")
                self.playing = bool(msg.get("playing"))
                self.can_next = bool(msg.get("next"))
                self.position = max(0.0, float(msg.get("position") or 0.0))
                self.duration = max(0.0, float(msg.get("duration") or 0.0))
                self.rate = clamp(float(msg.get("rate") or 1.0), 0.5, 2.0)
                if "volume" in msg:
                    self.volume = clamp(float(msg.get("volume") or 0.0), 0.0, 1.0)
                return "state"
            if op == "quit":
                return "quit"
        return "noop"

    def snapshot(self) -> dict[str, Any]:
        with self._lock:
            return {
                "active": self.active,
                "epoch": self.epoch,
                "title": self.title,
                "artist": self.artist,
                "album": self.album,
                "cover_path": self.cover_path,
                "playing": self.playing,
                "next": self.can_next,
                "position": self.position,
                "duration": self.duration,
                "rate": self.rate,
                "volume": self.volume,
                "labels": dict(self.labels),
                "icon_path": self.icon_path,
            }


def emit(payload: dict[str, Any]) -> None:
    line = json.dumps(payload, ensure_ascii=False)
    sys.stdout.write(line + "\n")
    sys.stdout.flush()


def handle_mpris_method(
    state: DesktopState,
    method: str,
    params: tuple[Any, ...],
    sink: Callable[[dict[str, Any]], None],
) -> None:
    snap = state.snapshot()
    epoch = snap["epoch"]
    if method == "Raise":
        sink({"op": "tray-cmd", "action": "show"})
    elif method == "Quit":
        sink({"op": "tray-cmd", "action": "quit"})
    elif method == "Play":
        sink({"op": "media-command", "epoch": epoch, "action": "play"})
    elif method == "Pause":
        sink({"op": "media-command", "epoch": epoch, "action": "pause"})
    elif method == "PlayPause":
        action = "pause" if snap["playing"] else "play"
        sink({"op": "media-command", "epoch": epoch, "action": action})
    elif method == "Stop":
        sink({"op": "media-command", "epoch": epoch, "action": "stop"})
    elif method == "Next":
        sink({"op": "media-command", "epoch": epoch, "action": "next"})
    elif method == "Previous":
        sink({"op": "media-command", "epoch": epoch, "action": "prev"})
    elif method == "Seek" and len(params) >= 1:
        target = compute_seek_target(snap["position"], snap["duration"], int(params[0]))
        sink({"op": "media-command", "epoch": epoch, "action": "seek", "time": target})
    elif method == "SetPosition" and len(params) >= 2:
        expected_id = f"/org/nkshawa/Ripple/track/{epoch}"
        if str(params[0]) == expected_id and epoch > 0:
            target = us_to_seconds(int(params[1]))
            if snap["duration"] > 0.0:
                target = clamp(target, 0.0, snap["duration"])
            sink({"op": "media-command", "epoch": epoch, "action": "seek", "time": target})


def start_x11_hotkey_thread(
    stop_event: threading.Event,
    sink: Callable[[dict[str, Any]], None],
) -> threading.Thread | None:
    """Listen for X11 hardware media keys & Ctrl+Alt shortcuts when DISPLAY is set."""
    if not os.environ.get("DISPLAY"):
        return None

    def worker() -> None:
        try:
            x11 = ctypes.CDLL("libX11.so.6")
        except OSError:
            return

        x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
        x11.XOpenDisplay.restype = ctypes.c_void_p
        x11.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
        x11.XDefaultRootWindow.restype = ctypes.c_ulong
        x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
        x11.XKeysymToKeycode.restype = ctypes.c_uint
        x11.XGrabKey.argtypes = [
            ctypes.c_void_p, ctypes.c_int, ctypes.c_uint, ctypes.c_ulong,
            ctypes.c_int, ctypes.c_int, ctypes.c_int,
        ]
        x11.XPending.argtypes = [ctypes.c_void_p]
        x11.XPending.restype = ctypes.c_int
        x11.XNextEvent.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
        x11.XCloseDisplay.argtypes = [ctypes.c_void_p]

        dpy = x11.XOpenDisplay(None)
        if not dpy:
            return
        try:
            root = x11.XDefaultRootWindow(dpy)
            lock_masks = (0, 2, 16, 18)  # None, CapsLock, NumLock, Both
            ctrl_alt = (1 << 2) | (1 << 3)  # ControlMask | Mod1Mask
            grab_map: dict[tuple[int, bool], str] = {}

            for keysym, action in X11_MEDIA_KEYSYMS.items():
                kc = int(x11.XKeysymToKeycode(dpy, keysym))
                if kc:
                    grab_map[(kc, False)] = action
                    for lm in lock_masks:
                        x11.XGrabKey(dpy, kc, lm, root, 0, 1, 1)

            for keysym, action in X11_COMBO_KEYSYMS.items():
                kc = int(x11.XKeysymToKeycode(dpy, keysym))
                if kc:
                    grab_map[(kc, True)] = action
                    for lm in lock_masks:
                        x11.XGrabKey(dpy, kc, ctrl_alt | lm, root, 0, 1, 1)

            # XEvent is a 192-byte union on x86_64; XKeyEvent fields:
            # type (i32 @ 0), ..., state (u32 @ 80), keycode (u32 @ 84) on 64-bit Linux.
            ev_buf = (ctypes.c_byte * 192)()
            while not stop_event.is_set():
                if x11.XPending(dpy) <= 0:
                    stop_event.wait(0.05)
                    continue
                x11.XNextEvent(dpy, ev_buf)
                ev_type = ctypes.c_int.from_buffer(ev_buf, 0).value
                if ev_type != 2:  # KeyPress
                    continue
                state_mask = ctypes.c_uint.from_buffer(ev_buf, 80).value
                keycode = ctypes.c_uint.from_buffer(ev_buf, 84).value
                is_combo = (state_mask & ctrl_alt) == ctrl_alt
                action = grab_map.get((int(keycode), is_combo))
                if action:
                    sink({"op": "hotkey", "action": action})
        finally:
            x11.XCloseDisplay(dpy)

    t = threading.Thread(target=worker, daemon=True, name="nkshawa-x11-hotkeys")
    t.start()
    return t


def run_dbus_loop(state: DesktopState, stop_event: threading.Event) -> None:
    try:
        from gi.repository import Gio, GLib  # type: ignore
    except Exception as exc:
        emit({"op": "unavailable", "reason": f"gi unavailable: {exc}"})
        return

    try:
        bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
    except Exception as exc:
        emit({"op": "unavailable", "reason": f"session dbus unavailable: {exc}"})
        return

    mpris_node = Gio.DBusNodeInfo.new_for_xml(MPRIS_XML)
    sni_node = Gio.DBusNodeInfo.new_for_xml(SNI_XML)
    menu_node = Gio.DBusNodeInfo.new_for_xml(DBUSMENU_XML)

    def to_metadata_variant(snap: dict[str, Any]) -> Any:
        meta = build_mpris_metadata(snap)
        out: dict[str, Any] = {}
        for k, v in meta.items():
            if k == "mpris:trackid":
                out[k] = GLib.Variant("o", v)
            elif k == "mpris:length":
                out[k] = GLib.Variant("x", int(v))
            elif isinstance(v, list):
                out[k] = GLib.Variant("as", v)
            else:
                out[k] = GLib.Variant("s", str(v))
        return GLib.Variant("a{sv}", out)

    def mpris_method_call(_conn, _sender, _path, _iface, method, params, invocation):
        handle_mpris_method(state, method, params.unpack(), emit)
        invocation.return_value(None)

    def mpris_get_prop(_conn, _sender, _path, iface, prop):
        snap = state.snapshot()
        if iface == "org.mpris.MediaPlayer2":
            table = {
                "CanQuit": GLib.Variant("b", True),
                "CanRaise": GLib.Variant("b", True),
                "HasTrackList": GLib.Variant("b", False),
                "Identity": GLib.Variant("s", "NkShawa Ripple"),
                "DesktopEntry": GLib.Variant("s", "nkshawa"),
                "SupportedUriSchemes": GLib.Variant("as", ["file"]),
                "SupportedMimeTypes": GLib.Variant("as", ["audio/mpeg", "audio/flac", "audio/ogg", "video/mp4"]),
            }
            return table.get(prop)
        status = "Stopped" if not snap["active"] else ("Playing" if snap["playing"] else "Paused")
        table = {
            "PlaybackStatus": GLib.Variant("s", status),
            "Rate": GLib.Variant("d", snap["rate"]),
            "Metadata": to_metadata_variant(snap),
            "Volume": GLib.Variant("d", snap["volume"]),
            "Position": GLib.Variant("x", seconds_to_us(snap["position"])),
            "MinimumRate": GLib.Variant("d", 0.5),
            "MaximumRate": GLib.Variant("d", 2.0),
            "CanGoNext": GLib.Variant("b", snap["active"] and snap["next"]),
            "CanGoPrevious": GLib.Variant("b", snap["active"]),
            "CanPlay": GLib.Variant("b", snap["active"]),
            "CanPause": GLib.Variant("b", snap["active"]),
            "CanSeek": GLib.Variant("b", snap["active"] and snap["duration"] > 0.0),
            "CanControl": GLib.Variant("b", True),
        }
        return table.get(prop)

    def mpris_set_prop(_conn, _sender, _path, _iface, prop, value):
        if prop == "Volume":
            v = clamp(float(value.unpack()), 0.0, 1.0)
            emit({"op": "media-command", "epoch": state.snapshot()["epoch"], "action": "volume", "volume": v})
            return True
        return False

    for iface_info in mpris_node.interfaces:
        bus.register_object(MPRIS_OBJECT_PATH, iface_info, mpris_method_call, mpris_get_prop, mpris_set_prop)

    Gio.bus_own_name_on_connection(bus, MPRIS_BUS_NAME, Gio.BusNameOwnerFlags.NONE, None, None)

    # Register StatusNotifierItem + D-Bus menu for Linux system trays (GNOME/KDE/XFCE/Waybar)
    sni_registered = False
    try:
        def sni_method_call(_conn, _sender, _path, _iface, method, params, invocation):
            if method == "Activate":
                emit({"op": "tray-cmd", "action": "show"})
            elif method == "SecondaryActivate":
                emit({"op": "tray-cmd", "action": "play"})
            elif method == "Scroll":
                delta = int(params.unpack()[0])
                emit({"op": "hotkey", "action": "vol-up" if delta > 0 else "vol-down"})
            invocation.return_value(None)

        def sni_get_prop(_conn, _sender, _path, _iface, prop):
            snap = state.snapshot()
            icon_dir = str(Path(snap["icon_path"]).parent) if snap["icon_path"] else ""
            icon_name = Path(snap["icon_path"]).stem if snap["icon_path"] else "audio-x-generic"
            table = {
                "Category": GLib.Variant("s", "ApplicationStatus"),
                "Id": GLib.Variant("s", "nkshawa-ripple"),
                "Title": GLib.Variant("s", "NkShawa Ripple"),
                "Status": GLib.Variant("s", "Active"),
                "IconName": GLib.Variant("s", icon_name),
                "IconThemePath": GLib.Variant("s", icon_dir),
                "ItemIsMenu": GLib.Variant("b", False),
                "Menu": GLib.Variant("o", MENU_OBJECT_PATH),
            }
            return table.get(prop)

        def menu_method_call(_conn, _sender, _path, _iface, method, params, invocation):
            if method == "GetLayout":
                snap = state.snapshot()
                children = []
                for cid, action, default_lbl in TRAY_MENU_ACTIONS:
                    lbl = snap["labels"].get(action, default_lbl)
                    props = {"label": GLib.Variant("s", lbl), "enabled": GLib.Variant("b", True)}
                    children.append(GLib.Variant("(ia{sv}av)", (cid, props, [])))
                root = (0, {"children-display": GLib.Variant("s", "submenu")}, children)
                invocation.return_value(GLib.Variant("(u(ia{sv}av))", (1, root)))
                return
            if method == "Event":
                item_id, event_id, _data, _ts = params.unpack()
                if event_id == "clicked":
                    action = menu_action_for_id(int(item_id))
                    if action:
                        emit({"op": "tray-cmd", "action": action})
                invocation.return_value(None)
                return
            if method == "AboutToShow":
                invocation.return_value(GLib.Variant("(b)", (False,)))
                return
            invocation.return_value(None)

        def menu_get_prop(_conn, _sender, _path, _iface, prop):
            if prop == "Version":
                return GLib.Variant("u", 3)
            if prop == "Status":
                return GLib.Variant("s", "normal")
            return None

        bus.register_object(SNI_OBJECT_PATH, sni_node.interfaces[0], sni_method_call, sni_get_prop, None)
        bus.register_object(MENU_OBJECT_PATH, menu_node.interfaces[0], menu_method_call, menu_get_prop, None)
        bus.call_sync(
            "org.kde.StatusNotifierWatcher",
            "/StatusNotifierWatcher",
            "org.kde.StatusNotifierWatcher",
            "RegisterStatusNotifierItem",
            GLib.Variant("(s)", (SNI_OBJECT_PATH,)),
            None,
            Gio.DBusCallFlags.NONE,
            1500,
            None,
        )
        sni_registered = True
    except Exception:
        sni_registered = False

    emit({"op": "ready", "mpris": True, "tray": sni_registered})
    loop = GLib.MainLoop()

    def push_properties() -> bool:
        snap = state.snapshot()
        status = "Stopped" if not snap["active"] else ("Playing" if snap["playing"] else "Paused")
        changed = {
            "PlaybackStatus": GLib.Variant("s", status),
            "Metadata": to_metadata_variant(snap),
            "Rate": GLib.Variant("d", snap["rate"]),
            "Volume": GLib.Variant("d", snap["volume"]),
            "CanGoNext": GLib.Variant("b", snap["active"] and snap["next"]),
            "CanGoPrevious": GLib.Variant("b", snap["active"]),
            "CanPlay": GLib.Variant("b", snap["active"]),
            "CanPause": GLib.Variant("b", snap["active"]),
            "CanSeek": GLib.Variant("b", snap["active"] and snap["duration"] > 0.0),
        }
        try:
            bus.emit_signal(
                None,
                MPRIS_OBJECT_PATH,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                GLib.Variant("(sa{sv}as)", ("org.mpris.MediaPlayer2.Player", changed, [])),
            )
        except Exception:
            pass
        return False

    def stdin_reader() -> None:
        for raw in sys.stdin:
            raw = raw.strip()
            if not raw:
                continue
            try:
                msg = json.loads(raw)
            except ValueError:
                continue
            kind = state.apply_message(msg)
            if kind == "quit":
                break
            if kind == "state":
                GLib.idle_add(push_properties)
        stop_event.set()
        GLib.idle_add(loop.quit)

    threading.Thread(target=stdin_reader, daemon=True, name="nkshawa-mpris-stdin").start()
    loop.run()


def main() -> None:
    state = DesktopState()
    stop_event = threading.Event()
    start_x11_hotkey_thread(stop_event, emit)
    run_dbus_loop(state, stop_event)
    stop_event.set()


if __name__ == "__main__":
    main()
