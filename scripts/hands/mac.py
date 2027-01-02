"""The Mac's half of the hands (hands.py), over the helper hands.m makes (its
path in HANDS_HELPER)."""

import json
import os
import shutil
import subprocess
import time
from collections import namedtuple

from PIL import Image, ImageChops


class Gone(Exception):
    """What was looked at isn't there any more."""


app = 0
helper = None

Item = namedtuple("Item", "name enabled checked middle")
Window = namedtuple("Window", "id title rect i")
Control = namedtuple("Control", "name role acts on rect i")
Control.middle = property(lambda c: ((c.rect[0] + c.rect[2]) / 2, (c.rect[1] + c.rect[3]) / 2))
Screen = namedtuple("Screen", "name x y w h scale area main n")
Screen.pixels = property(lambda s: s.scale)

TITLE, CORNER = 12, 2


def points(n):
    return n


def ask(*words):
    helper.stdin.write(" ".join(str(w) for w in words) + "\n")
    helper.stdin.flush()
    out = json.loads(helper.stdout.readline())
    if isinstance(out, dict) and "error" in out:
        raise Gone(out["error"])
    return out


# A mouse and a keyboard


def move(x, y):
    ask("move", x, y)


def click(x, y, times=1, hold=0.06):
    move(x, y)
    time.sleep(0.12)
    for i in range(1, times + 1):
        ask("down", x, y, i)
        time.sleep(hold)
        ask("up", x, y, i)
        time.sleep(0.05)
    time.sleep(0.1)


def wheel(x, y, notches):
    move(x, y)
    ask("wheel", notches * 60)
    time.sleep(0.25)


def drag(path):
    move(*path[0])
    time.sleep(0.2)
    ask("down", *path[0])
    time.sleep(0.2)
    for (ax, ay), (bx, by) in zip(path, path[1:]):
        for i in range(1, 16):
            ask("pull", ax + (bx - ax) * i / 15, ay + (by - ay) * i / 15)
            time.sleep(0.02)
    time.sleep(0.3)
    ask("up", *path[-1])
    time.sleep(0.2)


CMD, SHIFT, CTRL, ALT = 1 << 20, 1 << 17, 1 << 18, 1 << 19
CODES = {"enter": 36, "escape": 53, "tab": 48, "w": 13, "g": 5, "a": 0, "delete": 51, "m": 46, "alt": 58}


def key(what, flags=0):
    if what == "close":
        what, flags = "w", CMD
    ask("key", CODES[what], flags)
    time.sleep(0.15)


def write(text):
    ask("type", text)
    time.sleep(0.2)


# Windows


def windows():
    out = []
    for w in ask("windows", app):
        if w["name"].startswith("Clairlune"):
            out.append(Window(w["name"].split(":")[0], w["name"], tuple(w["rect"]), w["i"]))
    return out


def again(w):
    """The same window, looked up anew: numbers only last until the next look."""
    now = next((x for x in windows() if x.id == w.id), None)
    if not now:
        raise Gone(f"{w.title!r} is gone")
    return now


def raise_window(w):
    if not in_front(w):
        ask("front", app)
        ask("do", again(w).i, "AXRaise")
        time.sleep(0.4)


def in_front(w):
    return any(x["front"] and not x["minimized"] and x["name"].split(":")[0] == w.id for x in ask("windows", app))


def front():
    ours = [w["name"] for w in ask("windows", app) if w["front"]]
    ask_it = 'tell application "System Events" to get name of first process whose frontmost is true'
    done = subprocess.run(["osascript", "-e", ask_it], capture_output=True, text=True, timeout=30)
    return ours, done.stdout.strip()


def bare_desktop():
    close_folders()
    hide = 'tell application "System Events" to set visible of (every process whose visible is true and name is not "Finder" and name is not "clairlune" and name is not "Clairlune") to false'
    subprocess.run(["osascript", "-e", hide], capture_output=True, timeout=30)
    s = primary()
    move(s.x + s.w / 2, s.y + s.h - 120)
    time.sleep(0.5)


def answers():
    ask("windows", app)
    return True


ROLES = {"AXButton": "button", "AXCheckBox": "checkbox", "AXTextField": "edit", "AXTextArea": "edit", "AXLink": "link",
         "AXSlider": "slider", "AXRadioButton": "radio", "AXStaticText": "text", "AXPopUpButton": "combo",
         "AXComboBox": "combo", "AXWindow": "window", "AXSheet": "sheet"}  # fmt: skip


def controls(w):
    out = []
    for e in ask("under", again(w).i):
        role = ROLES.get(e["role"], e["role"])
        if e["sub"] == "AXTabButton":
            role = "tab"
        if e["sub"] in ("AXSwitch", "AXToggle"):
            role = "checkbox"
        # The system's own three buttons go by their kind.
        name = e["name"].strip() or {"AXCloseButton": "Close", "AXMinimizeButton": "Minimize", "AXZoomButton": "Zoom", "AXFullScreenButton": "Zoom"}.get(e["sub"], "")
        acts = role in ("button", "checkbox", "edit", "link", "radio", "slider", "tab", "combo")
        out.append(Control(name, role, acts, e["value"], tuple(e["rect"]), e["i"]))
    return sorted(out, key=lambda c: (c.rect[0], c.rect[1]))


def press_control(c):
    code = ask("do", c.i, "AXPress")["code"]
    if code:
        raise OSError(f"{c.name!r} can't be pressed by a screen reader ({code})")


# The menu bar icon and its menu


def tray_icon():
    for e in ask("tray", app, 0):
        x, y, r, b = e["rect"]
        # Before the menu bar has found it a place it's off the screen.
        if r - x > 8 and any(s.x <= x < s.x + s.w and s.y - 1 <= y < s.y + s.h for s in screens()):
            return e["rect"]
    return None


def click_tray():
    at = tray_icon()
    if not at:
        raise OSError("no icon in the menu bar")
    click((at[0] + at[2]) / 2, (at[1] + at[3]) / 2)


def press_tray():
    """VoiceOver's way."""
    for e in ask("tray", app, 0):
        print("  the icon, to a screen reader:", {k: e[k] for k in ("role", "sub", "name", "value")})
        ask("do", e["i"], "AXPress")
        return


def menu_count():
    # A menu's own layer.
    return sum(w["layer"] == 101 and w["pid"] == app for w in ask("layers"))


def menu(depth=0):
    if menu_count() <= depth:
        return None
    every = ask("tray", app, 1)
    # The items under each menu, in order; an open submenu's have a place.
    want = 2 + depth * 2
    out = []
    for e in every:
        x, y, r, b = e["rect"]
        if e["role"] == "AXMenuItem" and e["depth"] == want and e["name"] and r - x > 1 and b - y > 1:
            out.append(Item(e["name"], bool(e["enabled"]), bool(e["mark"]), ((x + r) / 2, (y + b) / 2)))
    if depth:
        # Only the one that's open: the others say where they last were.
        boxes = [w["rect"] for w in ask("layers") if w["layer"] == 101 and w["pid"] == app]
        boxes = sorted(boxes, key=lambda b: (b[2] - b[0]) * (b[3] - b[1]))
        deep = [
            [i for i in out if b[0] <= i.middle[0] <= b[2] and b[1] <= i.middle[1] <= b[3]] for b in boxes
        ]
        out = next((d for d in deep if d), [])
    return out or None


def close_menu(how="escape"):
    for _ in range(4):
        if not menu_count():
            return
        if how == "click":
            s = primary()
            click(s.x + s.w * 0.3, s.y + s.h * 0.85)
        else:
            key("escape")
        time.sleep(0.3)


# Pickers


def panel():
    for w in ask("windows", app):
        if w["sub"] in ("AXDialog", "AXSystemDialog") or "open" in w["name"].lower() or w["modal"]:
            if not w["name"].startswith("Clairlune"):
                return w
        for e in ask("under", w["i"]):
            if e["role"] == "AXSheet" and e["depth"] == 0:
                return e
    return None


def picker():
    return panel()


def pick(path, folder=False):
    key("g", CMD | SHIFT)
    time.sleep(1.2)
    key("a", CMD)
    write(str(path))
    time.sleep(0.8)
    key("enter")
    time.sleep(1.2)
    if os.path.exists(path):
        key("enter")


def cancel_picker():
    for _ in range(6):
        if not panel():
            return
        key("escape")
        time.sleep(0.8)


# Screens


def screens():
    return [
        Screen(s["id"], *s["rect"], s["scale"], tuple(s["area"]), s["main"], s["n"]) for s in ask("screens")
    ]


def primary():
    return next(s for s in screens() if s.main)


class Refused(Exception):
    """The screens stay as they are: this machine's doing, not the app's."""


def change_screens(rng):
    now = screens()
    extra = [s for s in now if s.n]
    ways = []
    if len(extra) < 2:
        ways += ["plug"] * 3
    if extra:
        ways += ["pull", "move", "move"]
    if len(extra) > 1:
        ways += ["all out"]
    what = rng.choice(ways)
    if what == "plug":
        w, h, scale = rng.choice([(1920, 1080, 1), (1440, 900, 2), (1280, 800, 2), (1080, 1920, 1), (2560, 1080, 1)])
        n = ask("add", w, h, scale)["n"]
        time.sleep(3)
        main = primary()
        x, y = rng.choice([(-w, 0), (main.w, 0), (0, -h)])
        ask("place", n, x, y)
        what = f"plugged a {w}x{h}@{scale} in at {x},{y}"
    elif what == "pull":
        s = rng.choice(extra)
        ask("remove", s.n)
        what = f"pulled the {s.w:g}x{s.h:g} out"
    elif what == "move":
        s = rng.choice(extra)
        main = primary()
        x, y = rng.choice([(-s.w, rng.randrange(-200, 200)), (main.w, 50), (0, -s.h), (0, main.h)])
        ask("place", s.n, int(x), int(y))
        what = f"moved the {s.w:g}x{s.h:g} to {x:g},{y:g}"
    else:
        for s in extra:
            ask("remove", s.n)
        time.sleep(rng.choice([0.5, 4]))
        n = ask("add", 1920, 1080, 1)["n"]
        time.sleep(2)
        what = f"all screens out, another ({n}) in"
    time.sleep(2)
    return what


def wallpapers():
    return [s["wallpaper"] for s in ask("screens")]


def picture_size(path):
    with Image.open(path) as im:
        return im.size


def grab(s, to):
    # Its middle, clear of the menu bar and the Dock.
    x, y, w, h = s.x + s.w * 0.08, s.y + s.h * 0.12, s.w * 0.8, s.h * 0.68
    subprocess.run(["screencapture", "-x", f"-R{x:g},{y:g},{w:g},{h:g}", to], check=True, capture_output=True, timeout=30)
    with Image.open(to) as im:
        return im.convert("RGB")


def changes(s, seconds):
    to = os.path.join(os.environ.get("RUNNER_TEMP", "/tmp"), "hands-look.png")
    first = grab(s, to)
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        time.sleep(0.4)
        if ImageChops.difference(first, grab(s, to)).getbbox():
            return True
    return False


def calm():
    """Whether macOS is asked to reduce motion, as it tells apps."""
    ask_it = 'ObjC.import("AppKit"); $.NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion'
    done = subprocess.run(["osascript", "-l", "JavaScript", "-e", ask_it], capture_output=True, text=True, timeout=40)
    return done.stdout.strip() != "false"


def shot(path):
    n = len(screens())
    subprocess.run(["screencapture", "-x", *(f"{path}-{i + 1}.png" for i in range(n))], capture_output=True, timeout=60)


# Sleep, the clock, the desktop


def sleep_displays():
    subprocess.run(["pmset", "displaysleepnow"], capture_output=True)
    time.sleep(3)
    print("  asleep:", [s["asleep"] for s in ask("screens")])
    return True


def wake_displays():
    subprocess.run(["caffeinate", "-u", "-t", "2"], capture_output=True)
    print("  asleep:", [s["asleep"] for s in ask("screens")])


def wake_up():
    """The Mac tells of a changed clock by itself."""


def move_clock(seconds):
    to = time.localtime(time.time() + seconds)
    subprocess.run(["sudo", "date", time.strftime("%m%d%H%M%Y.%S", to)], check=True, capture_output=True)


def restart_desktop():
    subprocess.run(["killall", "Dock", "ControlCenter", "SystemUIServer", "WallpaperAgent"], capture_output=True)
    time.sleep(5)


def maximize(w):
    """The green button. (It zooms: a menu bar app's windows don't get a
    screen of their own.)"""
    raise_window(w)
    click(*next(c for c in controls(w) if c.name == "Zoom").middle)
    time.sleep(1)


COVERED, SHOWING = "live: covered, paused", "live: showing again, playing"


def cover():
    """Another app's window, as big as the main screen has room for."""
    return subprocess.Popen([os.environ["HANDS_HELPER"], "cover"])


def hide(w):
    """Settings can't be minimized here: another app goes over it."""
    subprocess.run(["open", "-a", "Finder", os.path.expanduser("~")], capture_output=True)


def unminimize(w):
    """A Mac moves windows over when a screen goes, it doesn't minimize them."""
    return False


def file_in_folder(path):
    """Shows the file in the Finder and says where in the window it is."""
    # Alone in a folder: icons lie over each other, and another one is taken.
    alone = path.parent.parent / f"only {path.stem}"
    alone.mkdir(exist_ok=True)
    path = shutil.copy2(path, alone / path.name)
    script = f"""tell application "Finder"
        activate
        open (POSIX file "{path.parent}" as alias)
        set current view of front window to icon view
        set bounds of front window to {{20, 60, 620, 460}}
        set position of (item "{path.name}" of front window) to {{100, 100}}
    end tell"""
    done = subprocess.run(["osascript", "-e", script], capture_output=True, text=True, timeout=40)
    if done.returncode:
        print("  Finder:", done.stderr.strip())
        return None
    time.sleep(1.5)
    finder = int(subprocess.run(["pgrep", "-x", "Finder"], capture_output=True, text=True).stdout.split()[0])
    seen, files = [], None
    for w in ask("windows", finder):
        if w["name"] != path.parent.name:
            continue
        for e in ask("under", w["i"]):
            seen.append((e["role"], e["name"]))
            x, y, r, b = e["rect"]
            if e["role"] in ("AXImage", "AXGroup", "AXCell") and e["name"].split(".")[0] == path.stem and r > x:
                return ((x + r) / 2, y + min((b - y) / 2, 40))
            # (The first one is the sidebar.)
            if e["role"] == "AXScrollArea":
                files = (x, y, r, b)
        break
    print("  Finder:", files, seen[-30:])
    # Where it was put, then.
    return files and (files[0] + 100, files[1] + 100)


def close_folders():
    subprocess.run(["osascript", "-e", 'tell application "Finder" to close every window'], capture_output=True)


def start(out):
    global helper
    helper = subprocess.Popen([os.environ["HANDS_HELPER"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    print("allowed", ask("trusted"))
    subprocess.run(["sudo", "systemsetup", "-setusingnetworktime", "off"], capture_output=True)
    # Motion as on everyone's Mac: these machines come with it reduced.
    motion = ["defaults", "write", "com.apple.universalaccess", "reduceMotion", "-bool", "false"]
    done = subprocess.run(motion, capture_output=True, text=True)
    print("reduced motion", calm(), done.stderr.strip())
    ask("add", 1440, 900, 2)
    time.sleep(3)
    main = primary()
    ask("place", 1, int(main.w), 0)
    time.sleep(3)
    bare_desktop()
    shot(out / "00-desktop")


def stop():
    subprocess.run(["sudo", "systemsetup", "-setusingnetworktime", "on"], capture_output=True)
    if helper:
        helper.kill()


def tidy():
    close_menu()
    cancel_picker()
    for _ in range(8):
        left = windows()
        if not left:
            break
        raise_window(left[0])
        key("close")
        time.sleep(0.5)
