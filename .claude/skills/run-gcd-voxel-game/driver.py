#!/usr/bin/env python3
"""Run gcd_voxel_game in a hidden desktop session, and drive it.

The game needs a window, a GPU and real input events. This script gives it
all three without touching the desktop of whoever is logged in. It starts a
second, headless KWin compositor with an X server of its own, runs the game
on that X display, and talks to the display to send keys and mouse input
(through the XTEST extension) and to read the window back as a PNG.

Everything it creates lives under target/run-skill, or $RUN_STATE_DIR.
It uses the Python standard library, libX11 and libXtst, and nothing else.

SKILL.md, beside this file, lists the commands.
"""

import ctypes as C
import hashlib
import json
import os
import re
import shlex
import shutil
import signal
import struct
import subprocess
import sys
import time
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
STATE = Path(os.environ.get("RUN_STATE_DIR") or ROOT / "target" / "run-skill").resolve()

# The window's title, which src/main.rs sets to the crate's name.
TITLE = "gcd_voxel_game"
CARGO_ARGS = ["--features", "dev"]
# The nested session's one screen. The game's 1280x720 window fits inside
# it, title bar included, so the whole window can be read back.
OUTPUT_WIDTH, OUTPUT_HEIGHT = 1600, 900
SOCKET = "wl-agent"
# KWin makes a socket named kwin-xwayland-eis-socket.<pid> in its runtime
# folder, and a Unix socket's path can't pass 107 bytes. A runtime folder
# longer than this leaves no room for the name, and then KWin's X server
# never starts.
RUNTIME_PATH_LIMIT = 70

SESSION_FILE = STATE / "session.json"
GAME_FILE = STATE / "game.json"
GAME_LOG = STATE / "game.log"
KWIN_LOG = STATE / "kwin.log"
CONFIG_DIR = STATE / "config"
SHOTS_DIR = STATE / "shots"

READY_PATTERN = r"Loading state .* is done"
ANSI = re.compile(r"\x1b\[[0-9;]*m")

KEY_ALIASES = {
    "esc": "Escape",
    "enter": "Return",
    "shift": "Shift_L",
    "ctrl": "Control_L",
    "alt": "Alt_L",
}


def die(message):
    print(f"driver: {message}", file=sys.stderr)
    sys.exit(1)


# --- small helpers ---------------------------------------------------------


def load(path):
    try:
        return json.loads(path.read_text())
    except (FileNotFoundError, json.JSONDecodeError):
        return None


def save(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value))


def alive(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    # A finished child that nobody has waited for still answers to kill.
    try:
        state = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0]
    except (FileNotFoundError, IndexError):
        return False
    return state != "Z"


def session_members(session_id):
    """The pids of the live processes in a session, by its id."""
    members = []
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit():
            continue
        try:
            fields = (entry / "stat").read_text().rsplit(")", 1)[1].split()
        except (FileNotFoundError, ProcessLookupError, IndexError):
            continue
        if fields[0] != "Z" and int(fields[3]) == session_id:
            members.append(int(entry.name))
    return members


def stop_group(pid, grace=5.0):
    """Ends the process group this script started with `pid` as its leader."""
    try:
        os.killpg(pid, signal.SIGTERM)
    except ProcessLookupError:
        return
    deadline = time.time() + grace
    while time.time() < deadline and session_members(pid):
        time.sleep(0.1)
    if session_members(pid):
        try:
            os.killpg(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass


def mounted(path):
    target = str(path)
    for line in Path("/proc/mounts").read_text().splitlines():
        parts = line.split()
        if len(parts) > 1 and parts[1] == target:
            return True
    return False


def x_answers(display, timeout=20.0):
    """Whether an X server answers on `display` within `timeout` seconds.

    Xlib waits for ever on a display whose socket exists but whose server
    never started, so the attempt is made in a child that can be given up on.
    """
    code = (
        "import ctypes as C, sys\n"
        "x = C.CDLL('libX11.so.6')\n"
        "x.XOpenDisplay.restype = C.c_void_p\n"
        "x.XOpenDisplay.argtypes = [C.c_char_p]\n"
        "sys.exit(0 if x.XOpenDisplay(sys.argv[1].encode()) else 1)\n"
    )
    try:
        return subprocess.run([sys.executable, "-c", code, display], timeout=timeout).returncode == 0
    except subprocess.TimeoutExpired:
        return False


def runtime_dir():
    """The hidden session's runtime folder, which must have a short path.

    It is $RUN_RUNTIME_DIR if that is set. Otherwise it is a folder of its
    own inside the user's runtime folder, named after the state folder so
    that two checkouts don't share one.
    """
    override = os.environ.get("RUN_RUNTIME_DIR")
    if override:
        path = Path(override).resolve()
    else:
        base = Path(os.environ.get("XDG_RUNTIME_DIR") or STATE)
        path = base / ("rgvg-" + hashlib.sha1(str(STATE).encode()).hexdigest()[:8])
    if len(str(path)) > RUNTIME_PATH_LIMIT:
        die(
            f"{path} is too long a path for the hidden session's sockets ({len(str(path))} bytes, "
            f"and the limit is {RUNTIME_PATH_LIMIT}): set RUN_RUNTIME_DIR to a shorter folder"
        )
    return path


def game_log_text():
    try:
        return ANSI.sub("", GAME_LOG.read_text(errors="replace"))
    except FileNotFoundError:
        return ""


# --- X11, through ctypes ---------------------------------------------------


class XImage(C.Structure):
    """The leading fields of Xlib's XImage, which are all this reads."""

    _fields_ = [
        ("width", C.c_int),
        ("height", C.c_int),
        ("xoffset", C.c_int),
        ("format", C.c_int),
        ("data", C.c_void_p),
        ("byte_order", C.c_int),
        ("bitmap_unit", C.c_int),
        ("bitmap_bit_order", C.c_int),
        ("bitmap_pad", C.c_int),
        ("depth", C.c_int),
        ("bytes_per_line", C.c_int),
        ("bits_per_pixel", C.c_int),
        ("red_mask", C.c_ulong),
        ("green_mask", C.c_ulong),
        ("blue_mask", C.c_ulong),
    ]


class XClientMessageEvent(C.Structure):
    _fields_ = [
        ("type", C.c_int),
        ("serial", C.c_ulong),
        ("send_event", C.c_int),
        ("display", C.c_void_p),
        ("window", C.c_ulong),
        ("message_type", C.c_ulong),
        ("format", C.c_int),
        ("l", C.c_long * 5),
    ]


class XEvent(C.Union):
    _fields_ = [("xclient", XClientMessageEvent), ("pad", C.c_long * 24)]


ERROR_HANDLER = C.CFUNCTYPE(C.c_int, C.c_void_p, C.c_void_p)


class X11:
    """A connection to the nested session's X display."""

    def __init__(self, display):
        try:
            x = C.CDLL("libX11.so.6")
            t = C.CDLL("libXtst.so.6")
        except OSError as e:
            die(f"couldn't load the X libraries: {e}")
        self.x, self.t = x, t
        ptr, win, ulong, cint, uint = C.c_void_p, C.c_ulong, C.c_ulong, C.c_int, C.c_uint
        P = C.POINTER

        def sig(lib, name, restype, *argtypes):
            fn = getattr(lib, name)
            fn.restype, fn.argtypes = restype, list(argtypes)

        sig(x, "XOpenDisplay", ptr, C.c_char_p)
        sig(x, "XCloseDisplay", cint, ptr)
        sig(x, "XDefaultRootWindow", win, ptr)
        sig(x, "XSync", cint, ptr, cint)
        sig(x, "XFree", cint, ptr)
        sig(x, "XSetErrorHandler", ptr, ERROR_HANDLER)
        sig(x, "XQueryTree", cint, ptr, win, P(win), P(win), P(P(win)), P(uint))
        sig(x, "XFetchName", cint, ptr, win, P(ptr))
        sig(x, "XTranslateCoordinates", cint, ptr, win, win, cint, cint, P(cint), P(cint), P(win))
        sig(x, "XGetGeometry", cint, ptr, win, P(win), P(cint), P(cint), P(uint), P(uint), P(uint), P(uint))
        sig(x, "XGetImage", P(XImage), ptr, win, cint, cint, uint, uint, ulong, cint)
        sig(x, "XDestroyImage", cint, P(XImage))
        sig(x, "XInternAtom", ulong, ptr, C.c_char_p, cint)
        sig(x, "XSendEvent", cint, ptr, win, cint, C.c_long, P(XEvent))
        sig(x, "XStringToKeysym", ulong, C.c_char_p)
        sig(x, "XKeysymToKeycode", C.c_ubyte, ptr, ulong)
        sig(t, "XTestFakeKeyEvent", cint, ptr, uint, cint, ulong)
        sig(t, "XTestFakeButtonEvent", cint, ptr, uint, cint, ulong)
        sig(t, "XTestFakeMotionEvent", cint, ptr, cint, cint, cint, ulong)
        sig(t, "XTestFakeRelativeMotionEvent", cint, ptr, cint, cint, ulong)

        # Xlib's own handler ends the process on any error, such as a window
        # that closed between two calls. This one lets the call fail instead.
        self._handler = ERROR_HANDLER(lambda _display, _event: 0)
        x.XSetErrorHandler(self._handler)

        self.d = x.XOpenDisplay(display.encode())
        if not self.d:
            die(f"couldn't open X display {display}: is the session up?")
        self.root = x.XDefaultRootWindow(self.d)
        self.held_keys = []
        self.held_buttons = []

    def sync(self):
        self.x.XSync(self.d, 0)

    def close(self):
        for code in reversed(self.held_keys):
            self.t.XTestFakeKeyEvent(self.d, code, 0, 0)
        for button in reversed(self.held_buttons):
            self.t.XTestFakeButtonEvent(self.d, button, 0, 0)
        self.sync()
        # Events sent just before the connection closes can be dropped.
        time.sleep(0.25)
        self.x.XCloseDisplay(self.d)

    # windows

    def _children(self, window):
        root, parent, count = C.c_ulong(), C.c_ulong(), C.c_uint()
        children = C.POINTER(C.c_ulong)()
        if not self.x.XQueryTree(self.d, window, root, parent, children, count):
            return []
        found = [children[i] for i in range(count.value)]
        if children:
            self.x.XFree(children)
        return found

    def _name(self, window):
        name = C.c_void_p()
        if not self.x.XFetchName(self.d, window, name) or not name.value:
            return None
        text = C.string_at(name.value).decode(errors="replace")
        self.x.XFree(name)
        return text

    def find_window(self, title):
        stack = [self.root]
        while stack:
            window = stack.pop()
            if self._name(window) == title and self.size(window)[0] > 1:
                return window
            stack.extend(self._children(window))
        return None

    def size(self, window):
        root = C.c_ulong()
        x, y = C.c_int(), C.c_int()
        w, h, border, depth = C.c_uint(), C.c_uint(), C.c_uint(), C.c_uint()
        if not self.x.XGetGeometry(self.d, window, root, x, y, w, h, border, depth):
            return (0, 0)
        return (w.value, h.value)

    def origin(self, window):
        x, y, child = C.c_int(), C.c_int(), C.c_ulong()
        self.x.XTranslateCoordinates(self.d, window, self.root, 0, 0, x, y, child)
        return (x.value, y.value)

    def close_window(self, window):
        """Asks the window to close, as its title bar's close button does."""
        event = XEvent()
        event.xclient.type = 33  # ClientMessage
        event.xclient.window = window
        event.xclient.message_type = self.x.XInternAtom(self.d, b"WM_PROTOCOLS", 0)
        event.xclient.format = 32
        event.xclient.l[0] = self.x.XInternAtom(self.d, b"WM_DELETE_WINDOW", 0)
        self.x.XSendEvent(self.d, window, 0, 0, event)
        self.sync()

    def screenshot(self, window, path):
        width, height = self.size(window)
        if width < 2:
            die("the game's window is gone")
        image = self.x.XGetImage(self.d, window, 0, 0, width, height, C.c_ulong(-1).value, 2)
        if not image:
            die("couldn't read the window's pixels")
        i = image.contents
        if i.bits_per_pixel != 32:
            die(f"unexpected pixel format: {i.bits_per_pixel} bits per pixel")
        raw = C.string_at(i.data, i.bytes_per_line * i.height)
        offsets = []
        for mask, fallback in ((i.red_mask, 2), (i.green_mask, 1), (i.blue_mask, 0)):
            offset = mask.bit_length() // 8 - 1 if mask else fallback
            offsets.append(3 - offset if i.byte_order == 1 else offset)
        rows = []
        for y in range(i.height):
            row = raw[y * i.bytes_per_line : y * i.bytes_per_line + i.width * 4]
            rgb = bytearray(i.width * 3)
            for channel, offset in enumerate(offsets):
                rgb[channel::3] = row[offset::4]
            rows.append(b"\x00" + bytes(rgb))
        size = (i.width, i.height)
        self.x.XDestroyImage(image)
        write_png(path, size[0], size[1], b"".join(rows))

    # input

    def keycode(self, name):
        name = KEY_ALIASES.get(name.lower(), name)
        keysym = self.x.XStringToKeysym(name.encode())
        code = self.x.XKeysymToKeycode(self.d, keysym) if keysym else 0
        if not code:
            die(f"unknown key {name!r}: use an X keysym name, such as Escape, F4, w, space, Shift_L")
        return code

    def key_down(self, name):
        code = self.keycode(name)
        self.t.XTestFakeKeyEvent(self.d, code, 1, 0)
        self.held_keys.append(code)
        self.sync()

    def key_up(self, name):
        code = self.keycode(name)
        self.t.XTestFakeKeyEvent(self.d, code, 0, 0)
        if code in self.held_keys:
            self.held_keys.remove(code)
        self.sync()

    def button(self, button, down):
        self.t.XTestFakeButtonEvent(self.d, button, 1 if down else 0, 0)
        if down:
            self.held_buttons.append(button)
        elif button in self.held_buttons:
            self.held_buttons.remove(button)
        self.sync()

    def move_to(self, x, y):
        self.t.XTestFakeMotionEvent(self.d, -1, int(x), int(y), 0)
        self.sync()

    def move_by(self, dx, dy):
        self.t.XTestFakeRelativeMotionEvent(self.d, int(dx), int(dy), 0)
        self.sync()


def write_png(path, width, height, scanlines):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(scanlines, 6))
        + chunk(b"IEND", b"")
    )


# --- the nested session ----------------------------------------------------


def session():
    """The running session's record, or None."""
    record = load(SESSION_FILE)
    if record and alive(record["pid"]):
        return record
    return None


def cmd_up():
    record = session()
    if record:
        print(f"session already up on DISPLAY={record['display']}")
        return record
    for tool in ("kwin_wayland", "Xwayland", "dbus-run-session"):
        if not shutil.which(tool):
            die(f"{tool} isn't installed: the hidden session needs KWin, Xwayland and dbus-run-session")
    if re.search(r"\s", str(STATE)):
        die(f"the state folder's path has whitespace in it ({STATE}): set RUN_STATE_DIR to one without")

    runtime = runtime_dir()
    if mounted(runtime / "doc"):
        subprocess.call(["fusermount3", "-u", str(runtime / "doc")])
    shutil.rmtree(runtime, ignore_errors=True)
    runtime.mkdir(parents=True)
    runtime.chmod(0o700)

    # KWin's setting for taking the input that X clients inject without
    # asking first. With it KWin starts its X server without
    # -enable-ei-portal, and that is how the game has been driven. Keys
    # also reached a test client without it, but the game wasn't tried.
    kwin_config = STATE / "kwin-config"
    kwin_config.mkdir(exist_ok=True)
    (kwin_config / "kwinrc").write_text("[Xwayland]\nXwaylandEisNoPrompt=true\n")

    # KWin runs this once its X server is ready. It is how the display's
    # number gets out.
    env_file = STATE / "session.env"
    env_file.unlink(missing_ok=True)
    entry = STATE / "entry.sh"
    entry.write_text(f"#!/bin/sh\nenv > {shlex.quote(str(env_file))}.tmp\nmv {shlex.quote(str(env_file))}.tmp {shlex.quote(str(env_file))}\n")
    entry.chmod(0o755)

    env = dict(os.environ)
    for name in ("WAYLAND_DISPLAY", "DISPLAY", "XAUTHORITY", "DBUS_SESSION_BUS_ADDRESS", "QT_QPA_PLATFORM"):
        env.pop(name, None)
    env.update(
        XDG_RUNTIME_DIR=str(runtime),
        XDG_CONFIG_HOME=str(kwin_config),
        XDG_CACHE_HOME=str(STATE / "kwin-cache"),
        XDG_STATE_HOME=str(STATE / "kwin-state"),
    )
    command = [
        "dbus-run-session", "--",
        "kwin_wayland", "--virtual",
        "--width", str(OUTPUT_WIDTH), "--height", str(OUTPUT_HEIGHT),
        "--xwayland", "--socket", SOCKET,
        "--no-lockscreen", "--no-global-shortcuts", "--no-kactivities",
        str(entry),
    ]  # fmt: skip
    with open(KWIN_LOG, "w") as log:
        process = subprocess.Popen(
            command, env=env, cwd=STATE, stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
            start_new_session=True,
        )  # fmt: skip

    deadline = time.time() + 30
    while not env_file.exists():
        if process.poll() is not None or time.time() > deadline:
            stop_group(process.pid)
            die(f"the hidden session didn't start: see {KWIN_LOG}")
        time.sleep(0.1)
    display = None
    for line in env_file.read_text().splitlines():
        if line.startswith("DISPLAY="):
            display = line.split("=", 1)[1]
    if not display:
        stop_group(process.pid)
        die(f"the hidden session gave no X display: see {KWIN_LOG}")

    if not x_answers(display):
        stop_group(process.pid)
        shutil.rmtree(runtime, ignore_errors=True)
        die(f"the hidden session's X server on {display} didn't answer: see {KWIN_LOG}")

    record = {"pid": process.pid, "display": display, "runtime": str(runtime)}
    save(SESSION_FILE, record)
    print(f"session up on DISPLAY={display}")
    return record


def cmd_down():
    record = load(SESSION_FILE)
    if not record:
        print("no session")
        return
    if game():
        cmd_quit()
    stop_group(record["pid"])
    runtime = Path(record.get("runtime") or runtime_dir())
    if mounted(runtime / "doc"):
        subprocess.call(["fusermount3", "-u", str(runtime / "doc")])
    shutil.rmtree(runtime, ignore_errors=True)
    SESSION_FILE.unlink(missing_ok=True)
    print("session down")


# --- the game --------------------------------------------------------------


def game():
    """The running game's record, or None."""
    record = load(GAME_FILE)
    if record and alive(record["pid"]):
        return record
    return None


def connect():
    """An X connection and the game's window, or an exit if either is missing."""
    record = session()
    if not record:
        die("no session: run `start` first")
    x = X11(record["display"])
    window = x.find_window(TITLE)
    if not window:
        die("the game has no window: run `launch`, or see `log`")
    return x, window


def cmd_launch(fresh=False, build=True):
    if game():
        die("the game is already running: `quit` it first")
    if build:
        if subprocess.call(["cargo", "build", *CARGO_ARGS], cwd=ROOT) != 0:
            die("the build failed")
    record = cmd_up()

    if fresh:
        shutil.rmtree(CONFIG_DIR, ignore_errors=True)
    CONFIG_DIR.mkdir(parents=True, exist_ok=True)

    env = dict(os.environ)
    # With no Wayland display in sight, winit takes X11.
    env.pop("WAYLAND_DISPLAY", None)
    env.pop("XAUTHORITY", None)
    env["DISPLAY"] = record["display"]
    # The game keeps settings.ron under here, so the real one is left alone.
    env["XDG_CONFIG_HOME"] = str(CONFIG_DIR)
    with open(GAME_LOG, "w") as log:
        process = subprocess.Popen(
            ["cargo", "run", *CARGO_ARGS], cwd=ROOT, env=env, stdin=subprocess.DEVNULL, stdout=log,
            stderr=subprocess.STDOUT, start_new_session=True,
        )  # fmt: skip
    save(GAME_FILE, {"pid": process.pid})

    x = X11(record["display"])
    deadline = time.time() + 300
    window = None
    while not window:
        if process.poll() is not None:
            die(f"the game exited before it opened a window:\n{game_log_text()[-2000:]}")
        if time.time() > deadline:
            die("no window after five minutes: see `log`")
        time.sleep(0.2)
        window = x.find_window(TITLE)
    deadline = time.time() + 120
    while not re.search(READY_PATTERN, game_log_text()):
        if process.poll() is not None:
            die(f"the game exited while loading:\n{game_log_text()[-2000:]}")
        if time.time() > deadline:
            die("the assets didn't finish loading in two minutes: see `log`")
        time.sleep(0.2)
    width, height = x.size(window)
    x.close()
    print(f"game ready: window {width}x{height}, settings under {CONFIG_DIR / TITLE}")


def cmd_quit():
    record = game()
    if not record:
        GAME_FILE.unlink(missing_ok=True)
        print("the game isn't running")
        return
    live = session()
    if live:
        x = X11(live["display"])
        window = x.find_window(TITLE)
        if window:
            x.close_window(window)
        x.close()
    deadline = time.time() + 15
    while alive(record["pid"]) and time.time() < deadline:
        time.sleep(0.1)
    if alive(record["pid"]):
        print("the game didn't close when asked, so it was stopped")
        stop_group(record["pid"])
    else:
        print("game closed")
    GAME_FILE.unlink(missing_ok=True)


def cmd_status():
    live = session()
    print(f"state folder: {STATE}")
    print(f"session: {'up on DISPLAY=' + live['display'] if live else 'down'}")
    running = game()
    print(f"game: {'running, pid ' + str(running['pid']) if running else 'not running'}")
    if live and running:
        x = X11(live["display"])
        window = x.find_window(TITLE)
        if window:
            print(f"window: {'x'.join(map(str, x.size(window)))} at {x.origin(window)} on the hidden screen")
        else:
            print("window: none yet")
        x.close()


def cmd_log(count=40):
    lines = game_log_text().splitlines()
    print("\n".join(lines[-count:]))


# --- driving ---------------------------------------------------------------


def next_shot_path(name):
    if name:
        path = Path(name)
        if path.suffix != ".png":
            path = path.with_suffix(".png")
        return path if path.is_absolute() or len(path.parts) > 1 else SHOTS_DIR / path
    SHOTS_DIR.mkdir(parents=True, exist_ok=True)
    number = len(list(SHOTS_DIR.glob("shot-*.png"))) + 1
    return SHOTS_DIR / f"shot-{number:03}.png"


def run_commands(commands):
    x, window = connect()
    ox, oy = x.origin(window)

    def at(px, py):
        x.move_to(ox + float(px), oy + float(py))

    try:
        for text in commands:
            words = shlex.split(text, comments=True)
            if not words:
                continue
            verb, args = words[0], words[1:]
            if verb == "key":
                x.key_down(args[0])
                time.sleep(0.08)
                x.key_up(args[0])
                time.sleep(0.05)
            elif verb == "keydown":
                x.key_down(args[0])
            elif verb == "keyup":
                x.key_up(args[0])
            elif verb == "hold":
                x.key_down(args[0])
                time.sleep(float(args[1]))
                x.key_up(args[0])
            elif verb == "move":
                at(args[0], args[1])
            elif verb == "click":
                button = int(args[2]) if len(args) > 2 else 1
                at(args[0], args[1])
                # egui wants to see the pointer arrive before the press.
                time.sleep(0.1)
                x.button(button, True)
                time.sleep(0.08)
                x.button(button, False)
                time.sleep(0.05)
            elif verb == "drag":
                x1, y1, x2, y2 = map(float, args[:4])
                seconds = float(args[4]) if len(args) > 4 else 0.4
                steps = 12
                at(x1, y1)
                time.sleep(0.1)
                x.button(1, True)
                for step in range(1, steps + 1):
                    time.sleep(seconds / steps)
                    at(x1 + (x2 - x1) * step / steps, y1 + (y2 - y1) * step / steps)
                time.sleep(0.1)
                x.button(1, False)
                time.sleep(0.05)
            elif verb == "look":
                dx, dy = float(args[0]), float(args[1])
                steps = max(1, int(max(abs(dx), abs(dy)) // 40))
                for _ in range(steps):
                    x.move_by(dx / steps, dy / steps)
                    time.sleep(0.02)
            elif verb == "scroll":
                count = int(args[0])
                for _ in range(abs(count)):
                    button = 4 if count > 0 else 5
                    x.button(button, True)
                    x.button(button, False)
                    time.sleep(0.03)
            elif verb == "wait":
                time.sleep(float(args[0]))
            elif verb == "ss":
                path = next_shot_path(args[0] if args else None)
                x.screenshot(window, path)
                print(path)
            elif verb == "waitlog":
                timeout = float(args[1]) if len(args) > 1 else 10.0
                deadline = time.time() + timeout
                while not re.search(args[0], game_log_text()):
                    if time.time() > deadline:
                        die(f"the log never matched {args[0]!r} in {timeout:g} s")
                    time.sleep(0.1)
            else:
                die(f"unknown command {verb!r}")
    except IndexError:
        die(f"too few arguments in {text!r}")
    finally:
        x.close()


INPUT_VERBS = {"key", "keydown", "keyup", "hold", "move", "click", "drag", "look", "scroll", "wait", "ss", "waitlog"}

USAGE = """\
usage: driver.py <command>

  start [--fresh] [--no-build]   build, start the hidden session, launch the game
  stop                           close the game and end the hidden session
  launch [--fresh] [--no-build]  launch the game (the session is started if needed)
  quit                           close the game's window and wait for it to exit
  up / down                      start / end the hidden session alone
  status                         what is running, and where
  log [N]                        the last N lines of the game's output (40)

  do "<cmd>" "<cmd>" ...         run input commands in order, in one connection
  do -                           the same, reading one command a line from stdin
  <cmd>                          a single input command, such as: key Escape

input commands (x and y are pixels from the window's top left corner):
  key K            press and release a key (an X keysym name: Escape, F4, w, space, Shift_L)
  hold K SECS      hold a key down for a time
  keydown K / keyup K
  click X Y [B]    move there and click (button 1 unless B is given)
  drag X1 Y1 X2 Y2 [SECS]
  move X Y         move the pointer
  look DX DY       relative mouse motion, which turns the camera while the menu is closed
  scroll N         N wheel steps up, or down if negative
  wait SECS
  ss [NAME]        save the window as a PNG and print its path
  waitlog REGEX [SECS]   wait until the game's log matches (10 s)

--fresh empties the game's scratch settings folder first.
"""


def main(argv):
    if not argv or argv[0] in ("-h", "--help", "help"):
        print(USAGE, end="")
        return
    command, args = argv[0], argv[1:]
    STATE.mkdir(parents=True, exist_ok=True)
    # The hidden session's X server asks for no cookie, and one meant for
    # another display would only get in the way.
    os.environ.pop("XAUTHORITY", None)
    flags = {"fresh": "--fresh" in args, "build": "--no-build" not in args}
    if command == "start" or command == "launch":
        cmd_launch(**flags)
    elif command == "stop" or command == "down":
        cmd_down()
    elif command == "up":
        cmd_up()
    elif command == "quit":
        cmd_quit()
    elif command == "status":
        cmd_status()
    elif command == "log":
        cmd_log(int(args[0]) if args else 40)
    elif command == "do":
        if args == ["-"]:
            args = sys.stdin.read().splitlines()
        run_commands(args)
    elif command in INPUT_VERBS:
        run_commands([shlex.join(argv)])
    else:
        die(f"unknown command {command!r}\n\n{USAGE}")


if __name__ == "__main__":
    main(sys.argv[1:])
