"""Real hands at the real Clairlune, on a machine made for it.

The fake users in crates/app sit inside the app. This one sits in front of it:
a real mouse and keyboard on the tray menu, the system's file pickers and the
windows' edges, screens plugged in and pulled out, displays asleep, the clock
moved, the desktop restarted. It takes the whole desktop over, so it only runs
on GitHub's runners (the "Check: real hands" workflow).

    python scripts/hands/hands.py <clairlune> --seconds 180 --seed 1 --out out

With --share 2/4, four machines with the same seed do everything once between
them, then each goes on with anything until its time is up.
"""

import argparse
import os
import random
import re
import shutil
import subprocess
import sys
import time
import traceback
from datetime import datetime, timedelta
from pathlib import Path

MAC = sys.platform == "darwin"
if MAC:
    import mac as system
else:
    import windows as system

if MAC:
    CONFIG = DATA = Path.home() / "Library/Application Support/clairlune"
else:
    CONFIG = Path(os.environ.get("APPDATA", ".")) / "clairlune"
    DATA = Path(os.environ.get("LOCALAPPDATA", ".")) / "clairlune"


class Wrong(Exception):
    """A rule was broken."""


class Skip(Exception):
    """Can't be done here and now."""


def wait(what, check, seconds=20.0, every=0.25):
    """Waits until `check` gives something, or says that it never did."""
    end = time.monotonic() + seconds
    last = None
    while True:
        try:
            got = check()
            if got:
                return got
        except (OSError, system.Gone) as e:
            last = e
        if time.monotonic() > end:
            raise Wrong(f"{what}: not after {seconds:g} s" + (f" ({last})" if last else ""))
        time.sleep(every)


class Hands:
    def __init__(self, exe, seed, out):
        self.exe, self.out = Path(exe).resolve(), Path(out).resolve()
        self.rng = random.Random(seed)
        self.saves = self.out / "saved images"
        self.files = self.out / "to open"
        self.app = None
        self.starts = 0
        self.did, self.problems, self.skipped, self.count = [], {}, {}, {}
        self.shots = 0
        self.log_at = {}
        self.crashes = set()
        # Where each window was when it was closed.
        self.left = {}

    # The app

    def write_settings(self, extra=""):
        CONFIG.mkdir(parents=True, exist_ok=True)
        folder = str(self.saves).replace("\\", "/")
        (CONFIG / "settings.toml").write_text(
            "[general]\nasked_start_at_login = true\ncheck_updates = false\n"
            f"mac_live_moved = true\ndetailed_logging_until = {int(time.time()) + 86400 * 3}\n"
            f'[export]\nfolder = "{folder}"\n{extra}',
            encoding="utf-8",
        )

    def settings(self):
        """settings.toml, near enough: {"theme.mode": "dark", ...}"""
        out, table = {}, ""
        for line in (CONFIG / "settings.toml").read_text(encoding="utf-8").splitlines():
            line = line.strip()
            if line.startswith("["):
                table = line.strip("[]")
            elif "=" in line:
                k, v = line.split("=", 1)
                v = v.strip()
                if v[:1] in "\"'":
                    v = v[1:-1]
                out[f"{table}.{k.strip()}"] = v
        return out

    def start(self, *args):
        self.starts += 1
        log = open(self.out / f"app-{self.starts}.txt", "wb")
        self.app = subprocess.Popen([str(self.exe), *args], stdout=log, stderr=subprocess.STDOUT)
        system.app = self.app.pid
        # The menu bar moves its icons while a new one comes in.
        at = [None]

        def stays():
            was, at[0] = at[0], system.tray_icon()
            return at[0] and at[0] == was

        wait("the tray icon", stays, 40, 0.7)
        self.settle()

    def log(self):
        """Lines logged since the last call."""
        new = []
        for f in sorted((DATA / "logs").glob("*")):
            at = self.log_at.get(f, 0)
            with open(f, "rb") as h:
                h.seek(at)
                text = h.read()
            self.log_at[f] = at + len(text)
            new += text.decode("utf-8", "replace").splitlines()
        return [re.sub(r"\x1b\[[0-9;]*m", "", l) for l in new]

    def archive(self):
        return sorted(p.name for p in (DATA / "archive").glob("*") if p.is_dir())

    def saved(self):
        return {p.name: p.stat().st_mtime_ns for p in self.saves.glob("*") if not p.name.endswith(".part")}

    def settle(self, seconds=45):
        """Every screen has its picture, the size the screen is."""

        def right():
            screens, on = system.screens(), system.wallpapers()
            if len(on) != len(screens):
                self.why = f"{len(on)} pictures on {len(screens)} screens"
                return False
            sizes = []
            for p in on:
                if not str(p).startswith(str(DATA)):
                    self.why = f"{p} is on a screen"
                    return False
                sizes.append(system.picture_size(p))
            want = sorted((round(s.w * s.pixels), round(s.h * s.pixels)) for s in screens)
            self.why = f"pictures of {sorted(sizes)} on screens of {want}"
            return sorted(sizes) == want

        self.why = ""
        try:
            wait("the wallpaper on every screen", right, seconds, 0.5)
        except Wrong as e:
            raise Wrong(f"{e}: {self.why}") from None

    # The menu

    def menu(self):
        """Opens the tray menu, as a click does."""
        system.click_tray()
        return wait("the tray menu", system.menu, 6)

    def choose(self, *path):
        """Clicks through the menu: "Save wallpaper", "As PNG"."""
        self.did.append("menu " + " > ".join(path))
        items = self.menu()
        for depth, name in enumerate(path):
            item = next((i for i in items if i.name == name), None)
            if item is None:
                system.close_menu()
                raise Wrong(f"no {name!r} in the menu: {[i.name for i in items]}")
            if not item.enabled:
                system.close_menu()
                raise Skip(f"{name!r} is grey")
            before = system.menu_count()
            system.click(*item.middle)
            if depth + 1 < len(path):
                items = wait(
                    f"what's under {name!r}",
                    lambda: system.menu_count() > before and system.menu(depth + 1),
                    5,
                )
        wait("the menu to close", lambda: system.menu_count() == 0, 5)

    def ready(self):
        """Waits out a wallpaper being made: the menu isn't grey."""

        def enabled():
            items = self.menu()
            system.close_menu()
            time.sleep(0.3)
            return any(i.name == "New wallpaper" and i.enabled for i in items)

        wait("the menu to be ready again", enabled, 40, 1.0)

    # The windows

    def window(self, title, seconds=15):
        return wait(
            f"the {title} window",
            lambda: next((w for w in system.windows() if title in w.title), None),
            seconds,
        )

    def control(self, window, name, role=None, nth=0, seconds=8):
        """A control in a window, by what a screen reader calls it."""

        def look():
            found = [
                c
                for c in system.controls(window)
                if c.name == name and (role is None or c.role == role)
            ]
            return found[nth] if len(found) > nth else None

        try:
            return wait(f"{name!r} in {window.title!r}", look, seconds)
        except Wrong:
            names = sorted({f"{c.role} {c.name!r}" for c in system.controls(window)})
            raise Wrong(f"no {role or 'control'} {name!r} in {window.title!r}: {names[:60]}")

    def press(self, window, name, role=None, nth=0):
        system.raise_window(window)
        c = self.control(window, name, role, nth)
        # Scrolled out of sight: the wheel brings it.
        for _ in range(12):
            now = next((w for w in system.windows() if w.id == window.id), window)
            x, y, r, b = now.rect
            low, high = y + system.points(50), b - system.points(12)
            if low < c.middle[1] < high:
                break
            system.wheel((x + r) / 2 + system.points(60), (y + b) / 2, 2 if c.middle[1] <= low else -2)
            c = self.control(window, name, role, nth)
        else:
            raise Wrong(f"{name!r} can't be scrolled to in {window.title!r}: at {c.rect}, the window at {now.rect}")
        # Now and then the button is held for long, which is still a click.
        system.click(*c.middle, hold=self.rng.choice((0.05, 0.05, 0.05, 0.2, 1.2)))
        time.sleep(0.4)
        return c

    def open_settings(self, section):
        there = next((w for w in system.windows() if "Settings" in w.title), None)
        if there and not self.all_there(there):
            # Stretched or moved past an edge: opened anew it's all there.
            self.close_windows()
            there = None
        if not there:
            self.choose("Settings\u2026")
        w = self.window("Clairlune Settings")
        self.press(w, section)
        return self.window(f"Settings: {section}")

    def close_windows(self):
        for _ in range(8):
            open_ = system.windows()
            if not open_:
                return
            system.raise_window(open_[0])
            self.left[open_[0].title.split(":")[0]] = open_[0].rect
            system.key("close")
            # (A machine without a graphics card takes its time.)
            end = time.monotonic() + 6
            while len(system.windows()) == len(open_) and time.monotonic() < end:
                time.sleep(0.2)
            time.sleep(0.4)
        raise Wrong(f"windows that don't close: {[w.title for w in system.windows()]}")

    # What people do. Each checks its own outcome.

    def new_wallpaper(self):
        self.ready()
        before = self.archive()
        self.choose("New wallpaper")
        wait("a new wallpaper in the archive", lambda: set(self.archive()) - set(before), 40)
        self.settle()

    def previous_wallpaper(self):
        self.ready()
        able = next(i.enabled for i in self.menu() if i.name == "Previous wallpaper")
        system.close_menu()
        if not able:
            self.new_wallpaper()
        before = system.wallpapers()
        self.choose("Previous wallpaper")
        wait("another picture after Previous", lambda: system.wallpapers() != before, 30)
        self.settle()

    def pause_and_resume(self):
        for _ in range(2):
            paused = self.settings().get("schedule.paused") == "true"
            self.choose("Resume changes" if paused else "Pause changes")
            wait(
                "the pause in settings.toml",
                lambda: (self.settings().get("schedule.paused") == "true") != paused,
                5,
            )
            now = {i.name for i in self.menu()}
            system.close_menu()
            if ("Pause changes" if paused else "Resume changes") not in now:
                raise Wrong(f"the menu still says the old thing: {sorted(now)}")

    def theme(self):
        name, value = self.rng.choice(
            [("Follow system", "follow_system"), ("Light", "light"), ("Dark", "dark")]
        )
        self.choose("Theme", name)
        wait("the theme in settings.toml", lambda: self.settings()["theme.mode"] == value, 5)
        items = self.menu()
        system.click(*next(i for i in items if i.name == "Theme").middle)
        sub = wait("the themes", lambda: system.menu(1), 5)
        ticked = [i.name for i in sub if i.checked]
        system.close_menu()
        if ticked != [name]:
            raise Wrong(f"{name} was chosen, but {ticked} is ticked")
        self.settle()

    def live(self):
        """Live and still, and whether anything really moves."""
        for _ in range(2):
            was = self.settings().get("display.mode", "live")
            self.choose("Live wallpaper")
            now = "still" if was == "live" else "live"
            wait("the mode in settings.toml", lambda: self.settings().get("display.mode") == now, 5)
            time.sleep(4)
            self.moving(now == "live")

    def watch_the_change(self):
        """The next wallpaper comes in the windows that play, letter by letter."""
        if system.calm():
            # (Every machine's start sees to that.)
            raise Wrong("the system is asked not to move things")
        if self.settings().get("display.mode", "live") != "live":
            self.choose("Live wallpaper")
            time.sleep(4)
        self.ready()
        self.close_windows()
        system.bare_desktop()
        self.log()
        seen = []

        def logged(what):
            seen.extend(self.log())
            return any(what in l for l in seen)

        self.choose("New wallpaper")
        wait("the next scene coming", lambda: logged("the next scene comes"), 40, 0.05)
        if self.count["watch_the_change"] == 1:
            for i in range(5):
                system.shot(self.out / f"change-{i + 1}")
        time.sleep(4)
        if logged("live wallpaper started") or logged("live frame failed"):
            raise Wrong("the next scene came, but live started over")
        self.moving(True)

    def moving(self, want):
        """Whether the wallpaper moves, on every screen, with nothing in front."""
        self.close_windows()
        system.bare_desktop()
        time.sleep(2)
        still = []
        for s in system.screens():
            if system.changes(s, 6 if want else 2) != want:
                still.append(f"{s.w:g}x{s.h:g} at {s.x:g},{s.y:g}")
        if still:
            raise Wrong(("nothing moves on " if want else "it moves in Still frame on ") + "; ".join(still))

    def save(self):
        how = self.rng.choice(["As PNG", "As GIF", "To library"])
        library = DATA / "library"
        if how == "To library":
            before = len(list(library.glob("lib_*")))
            self.choose("Save wallpaper", how)
            time.sleep(4)
            if len(list(library.glob("lib_*"))) < before:
                raise Wrong("saving to the library lost an item")
            wait("anything in the library", lambda: list(library.glob("lib_*")), 20)
            return
        end = "." + how[-3:].lower()
        before = self.saved()
        self.choose("Save wallpaper", how)
        # (The same picture saved again is the same file, written again.)
        name = wait(
            f"a saved {end}",
            lambda: next((n for n, at in self.saved().items() if before.get(n) != at and n.endswith(end)), None),
            90,
        )
        lost = set(before) - set(self.saved())
        if lost:
            raise Wrong(f"saving {name} lost {lost}")
        w, h = system.picture_size(self.saves / name)
        if w < 100 or h < 100:
            raise Wrong(f"{name} is {w}x{h}")

    def look_at_the_menu(self):
        """Opens the menu and changes their mind."""
        for _ in range(3):
            items = self.menu()
            for want in ("New wallpaper", "Settings\u2026", "Quit Clairlune"):
                if want not in [i.name for i in items]:
                    raise Wrong(f"no {want!r} in {[i.name for i in items]}")
            system.close_menu(self.rng.choice(["escape", "click"]))
            wait("the menu to go", lambda: system.menu_count() == 0, 5)

    def menu_from_behind(self):
        """The menu goes away again also when Windows wouldn't have the app
        come forward for it."""
        if MAC:
            raise Skip("Windows only")
        self.close_windows()
        system.bare_desktop()
        for how in ("escape", "click"):
            other = system.cover()
            time.sleep(3)
            try:
                system.menu_from_behind()
                wait("the menu from behind", system.menu, 6)
                system.close_menu(how)
                wait(f"the menu to go ({how})", lambda: system.menu_count() == 0, 5)
            finally:
                other.kill()

    def menu_by_accessibility(self):
        """A screen reader's or the keyboard's way to the menu."""
        system.press_tray()
        wait("the menu, opened without a mouse", system.menu, 6)
        system.close_menu()

    def open_from_menu(self):
        self.choose("About Clairlune")
        w = self.window("Settings: About")
        wait("About in front", lambda: system.in_front(w), 3)
        self.inside_a_screen(w)
        self.choose("Settings\u2026")
        self.window("Clairlune Settings")

    def one_monitor(self):
        """New wallpaper on: a new scene on that one, the others keep theirs."""
        n = len(system.screens())
        items = self.menu()
        there = next((i for i in items if i.name == "New wallpaper on"), None)
        system.close_menu()
        if n < 2:
            if there:
                raise Wrong("one screen, and the menu offers New wallpaper on")
            raise Skip("one screen")
        if not there:
            raise Wrong(f"{n} screens, but no New wallpaper on in the menu")
        self.ready()
        items = self.menu()
        system.click(*next(i for i in items if i.name == "New wallpaper on").middle)
        sub = wait("the monitors", lambda: system.menu(1), 5)
        names = [i.name for i in sub]
        system.close_menu()
        if len(names) != n:
            raise Wrong(f"{n} screens, but the menu lists {names}")
        self.choose("New wallpaper on", self.rng.choice(names))
        time.sleep(3)
        self.settle()

    def quit_and_come_back(self):
        self.choose("Quit Clairlune")
        try:
            code = self.app.wait(15)
        except subprocess.TimeoutExpired:
            raise Wrong("Quit didn't quit within 15 s") from None
        if code:
            raise Wrong(f"it ended with {code}")
        if system.menu_count():
            raise Wrong("a menu was left behind")
        self.start(*self.rng.choice([(), ("--background",)]))

    def second_start(self):
        """Opening it again brings the running one's Settings up."""
        self.close_windows()
        other = subprocess.Popen([str(self.exe)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.window("Clairlune Settings", 20)
        try:
            other.wait(20)
        except subprocess.TimeoutExpired:
            other.kill()
            raise Wrong("the second copy kept running") from None

    # The system's file pickers

    def pick_folder(self):
        w = self.open_settings("Export")
        before = self.settings().get("export.folder")
        self.press(w, "Choose\u2026")
        wait("the folder picker", system.picker, 15)
        how = self.rng.choice(["choose", "cancel", "nowhere", "menu"])
        self.did.append(f"  {how}")
        if how == "choose":
            to = self.out / self.rng.choice(["saved images", "\u5199\u771f \u00e9", "a b"])
            to.mkdir(exist_ok=True)
            system.pick(to, folder=True)
            wait(
                f"{to.name!r} in settings.toml",
                lambda: Path(self.settings()["export.folder"].replace("\\\\", "\\")) == to,
                10,
            )
            self.saves = to
            return
        if how == "nowhere":
            system.pick(self.out / "not here" / "either", folder=True)
            time.sleep(1.5)
        if how == "menu":
            # The menu still works while the picker waits.
            self.choose("Pause changes" if self.settings().get("schedule.paused") != "true" else "Resume changes")
        system.cancel_picker()
        wait("the picker to close", lambda: not system.picker(), 10)
        if self.settings().get("export.folder") != before:
            raise Wrong(f"cancelled, but the folder is {self.settings().get('export.folder')}")
        # And it opens again.
        self.press(w, "Choose\u2026")
        wait("the folder picker, a second time", system.picker, 15)
        system.cancel_picker()
        wait("the picker to close", lambda: not system.picker(), 10)

    def ascii_window(self):
        if not any("Image to ASCII" in w.title for w in system.windows()):
            w = self.open_settings("Rotation")
            self.press(w, "Open\u2026")
        return self.window("Image to ASCII")

    def pick_image(self):
        w = self.ascii_window()
        self.press(w, "Choose image\u2026")
        wait("the image picker", system.picker, 15)
        name = self.rng.choice(sorted(p.name for p in self.files.glob("*")) + [None])
        self.did.append(f"  {name}")
        if name is None:
            system.cancel_picker()
            wait("the picker to close", lambda: not system.picker(), 10)
            return
        system.pick(self.files / name)
        wait("the picker to close", lambda: not system.picker(), 10)
        stem = name.rsplit(".", 1)[0]

        def told():
            names = [c.name for c in system.controls(w)]
            if name.startswith("bad"):
                return any("Couldn't open" in n for n in names)
            return any(n.lower().startswith(stem[:6].lower()) for n in names)

        wait(f"{name} opened, or why not", told, 15)

    def close_under_picker(self):
        """The window goes, or the app does, while its picker is open."""
        w = self.ascii_window()
        self.press(w, "Choose image\u2026")
        wait("the image picker", system.picker, 15)
        self.choose("Quit Clairlune")
        try:
            self.app.wait(15)
        except subprocess.TimeoutExpired:
            raise Wrong("Quit didn't quit with a file picker open") from None
        self.start()

    # Windows by their edges

    def all_there(self, w):
        x, y, r, b = w.rect
        areas = [s.area for s in system.screens()]
        return any(x >= ax - 9 and y >= ay - 1 and r <= ar + 9 and b <= ab + 9 for ax, ay, ar, ab in areas)

    def inside_a_screen(self, w):
        """A window that just opened is all there, clear of the taskbar, or
        where it was left."""
        x, y, r, b = w.rect
        left = self.left.get(w.title.split(":")[0])
        if left and max(abs(a - b) for a, b in zip(left, w.rect)) <= 4:
            return
        if self.all_there(w):
            return
        areas = [s.area for s in system.screens()]
        raise Wrong(f"{w.title!r} opened at {w.rect}, not all inside {areas}")

    def alt_tap(self):
        """A tap on Alt (Option) doesn't swallow the next click."""
        w = self.open_settings("Display")
        system.key("alt")
        self.press(w, "Export")
        self.window("Settings: Export", 5)
        self.press(w, "General")
        self.window("Settings: General", 5)

    def openings(self):
        """Every window opens where all of it shows."""
        self.close_windows()
        w = self.open_settings("Rotation")
        self.inside_a_screen(w)
        self.press(w, "Open\u2026")
        self.inside_a_screen(self.window("Image to ASCII"))
        w = self.open_settings("Archive")
        self.press(w, "Open", nth=0)
        self.inside_a_screen(self.window("Library"))

    def drag_window(self):
        """By its title bar, also to another screen, and it opens there again."""
        w = self.open_settings("Display")
        screens = system.screens()
        s = self.rng.choice(screens)
        x, y, r, b = w.rect
        hold = (x + (r - x) * 0.6, y + system.TITLE)
        ax, ay, ar, ab = s.area
        to = (
            min(ax + self.rng.uniform(40, 160) + hold[0] - x, ar - 60),
            ay + self.rng.uniform(30, 60),
        )
        system.drag([hold, ((hold[0] + to[0]) / 2, (hold[1] + to[1]) / 2), to])
        time.sleep(1.5)
        now = self.window("Settings: Display")
        self.did.append(f"  {w.rect} to {now.rect} on {s.w:g}x{s.h:g}@{s.scale:g}")
        if now.rect[:2] == w.rect[:2] and abs(to[0] - hold[0]) + abs(to[1] - hold[1]) > 20:
            raise Wrong(f"dragged from {hold} to {to}, but it stayed at {w.rect}")
        off = abs((now.rect[1] + system.TITLE) - to[1])
        if off > 40:
            raise Wrong(f"let go at {to}, but it is at {now.rect}")
        # It still draws, and answers.
        self.press(now, "Live")
        self.window("Settings: Live")
        self.press(now, "Display")
        now = self.window("Settings: Display")
        self.close_windows()
        self.choose("Settings\u2026")
        again = self.window("Clairlune Settings")
        time.sleep(0.8)
        again = self.window("Clairlune Settings")
        # (Squeezed by a small screen, it takes the room it has here. Left
        # partly outside, it comes in.)
        squeezed = now.rect[2] - now.rect[0] < 980 * (1 if MAC else s.scale)
        moved = max(abs(a - b) for a, b in zip(again.rect, now.rect)) > 4
        if moved and not squeezed and self.all_there(now):
            raise Wrong(f"closed at {now.rect}, it opened again at {again.rect}")

    def drag_when_busy(self):
        """The window goes as far as the mouse, also when the app comes to the
        press late."""
        if MAC:
            raise Skip("Windows only: the system moves it on a Mac")
        self.close_windows()
        self.open_settings("Display")
        for released in (False, True):
            x, y, r, b = self.window("Settings: Display").rect
            hold = (x + (r - x) * 0.6, y + system.TITLE)
            by = self.rng.randint(60, 160), self.rng.randint(40, 90)
            system.drag_late(hold, (hold[0] + by[0], hold[1] + by[1]), released)
            time.sleep(1)
            now = self.window("Settings: Display").rect
            went = (now[0] - x, now[1] - y)
            self.did.append(f"  {by} {'after' if released else 'while'}: went {went}")
            if max(abs(went[0] - by[0]), abs(went[1] - by[1])) > 12:
                raise Wrong(f"the mouse went {by}, the window {went} ({'let go already' if released else 'still held'})")

    def resize_window(self):
        w = self.open_settings("Content")
        x, y, r, b = w.rect
        edge = system.CORNER
        way = self.rng.choice([(-140, -90), (-900, -700), (90, 40)])
        system.drag([(r - edge, b - edge), (r - edge + way[0] / 2, b - edge + way[1] / 2), (r - edge + way[0], b - edge + way[1])])
        time.sleep(1.0)
        now = self.window("Settings: Content")
        self.did.append(f"  {w.rect} by {way} to {now.rect}")
        if now.rect[2] - now.rect[0] < 400 or now.rect[3] - now.rect[1] < 300:
            raise Wrong(f"squeezed to {now.rect}")
        if way[0] == -140 and now.rect == w.rect and (r - x) > system.points(1100):
            raise Wrong(f"its corner was dragged by {way}, but it stayed {w.rect}")
        self.press(now, "About")
        self.window("Settings: About")

    def put_on(self, title, screen):
        """A window dragged to a screen by its title bar."""
        for _ in range(3):
            w = self.window(title)
            x, y, r, b = w.rect
            ax, ay, ar, ab = screen.area
            if ax <= (x + r) / 2 < ar and ay <= (y + b) / 2 < ab:
                return w
            system.raise_window(w)
            hold = (x + (r - x) * 0.6, y + system.TITLE)
            to = (min(ax + 40 + hold[0] - x, ar - 60), ay + 40)
            system.drag([hold, ((hold[0] + to[0]) / 2, (hold[1] + to[1]) / 2), to])
            time.sleep(1.5)
        raise Skip(f"{title} doesn't go to that screen")

    def drag_across(self):
        """Back and forth between two screens, the window stays in the hand."""
        if len(system.screens()) < 2:
            raise Skip("one screen")
        self.close_windows()
        w = self.open_settings("General")
        two = self.rng.sample(system.screens(), 2)
        off = []
        for i in range(8):
            ax, ay, ar, ab = two[i % 2].area
            x, y, r, b = w.rect
            hold = (x + (r - x) * 0.6, y + system.TITLE)
            to = (min(ax + self.rng.uniform(40, 160) + hold[0] - x, ar - 60), ay + self.rng.uniform(30, 60))
            system.drag([hold, ((hold[0] + to[0]) / 2, (hold[1] + to[1]) / 2), to])
            time.sleep(1)
            w = self.window("Clairlune Settings")
            off.append(round(abs(w.rect[1] + system.TITLE - to[1])))
        self.did.append(f"  {[s.scale for s in two]}: off by {off}")
        if max(off) > 40:
            raise Wrong("let go of on the way to another screen")

    def front_across_screens(self):
        """What's picked in the menu comes to the front, also when it's on
        another screen than the rest of the windows."""
        if len(system.screens()) < 2:
            raise Skip("one screen")
        self.close_windows()
        one, other = self.rng.sample(system.screens(), 2)
        self.did.append(f"  Settings on {other.name}, Image to ASCII on {one.name}")
        self.open_settings("General")
        self.put_on("Clairlune Settings", other)
        self.ascii_window()
        self.put_on("Image to ASCII", one)
        for title, pick in [("Clairlune Settings", "Settings\u2026")] * 3 + [("Settings: About", "About Clairlune")]:
            w = self.window("Clairlune Settings")
            system.raise_window(w)
            system.hide(w)
            wait("Settings out of the way", lambda: not system.in_front(w), 8)
            self.choose(pick)
            w = self.window(title)
            wait(f"{pick} in front of Image to ASCII", lambda: system.in_front(w), 5)
            # And it stays there.
            time.sleep(1.5)
            if not system.in_front(w):
                raise Wrong(f"{pick} came to the front and left it again")

    def minimize(self):
        w = self.open_settings("General")
        system.hide(w)
        wait("Settings out of the way", lambda: not system.in_front(w), 8)
        self.choose("Settings\u2026")
        w = self.window("Clairlune Settings")
        wait("Settings in front again", lambda: system.in_front(w), 8)
        self.press(w, "Rotation")
        self.window("Settings: Rotation")

    def maximize(self):
        """As big as the screen, used like that, closed, and opened again."""
        w = self.ascii_window()
        was = w.rect
        system.maximize(w)
        time.sleep(1.5)
        big = self.window("Image to ASCII")
        self.did.append(f"  {was} to {big.rect}")
        if big.rect == was:
            raise Wrong(f"it stayed at {was}")
        self.press(big, "Inspire")
        self.close_windows()
        time.sleep(1)
        self.ascii_window()
        time.sleep(1)
        w = self.window("Image to ASCII")
        self.inside_a_screen(w)
        self.press(w, "Inspire")

    def drop_image(self):
        """An image dragged from its folder onto Image to ASCII."""
        self.close_windows()
        w = self.ascii_window()
        path = self.files / self.rng.choice(["sunset.png", "ribbon.png"])
        try:
            at = system.file_in_folder(path)
            if not at:
                raise Skip("the folder doesn't say where the file is")
            x, y, r, b = self.window("Image to ASCII").rect
            # A place on the window the folder isn't over.
            to = (r - 60, b - 60)
            self.did.append(f"  {path.name} from {at} to {to}")
            system.drag([at, (at[0] + 30, at[1] + 20), ((at[0] + to[0]) / 2, (at[1] + to[1]) / 2), to])
            wait(
                f"{path.stem} after the drop",
                lambda: any(c.name.lower().startswith(path.stem) for c in system.controls(w)),
                10,
            )
        finally:
            system.close_folders()

    def covered(self):
        """Live rests under a window as big as the screen, and plays again."""
        if self.settings().get("display.mode", "live") != "live":
            raise Skip("Still frame")
        self.close_windows()
        system.bare_desktop()
        time.sleep(3)
        self.log()
        other = system.cover()
        seen = []

        def logged(what):
            seen.extend(self.log())
            return any(re.search(what, l) for l in seen)

        try:
            wait("a rest while it's covered", lambda: logged(system.COVERED), 20)
        finally:
            other.kill()
        wait("playing again, uncovered", lambda: logged(system.SHOWING), 20)
        self.moving(True)

    def read_aloud(self):
        """What a screen reader finds: every control has a name, and pressing
        one its way does what a click does."""
        nameless, outside = [], []

        def listen(w):
            time.sleep(0.5)
            x, _, r, _ = next((o for o in system.windows() if o.id == w.id), w).rect
            for c in system.controls(w):
                if c.acts and not c.name:
                    nameless.append(f"{w.title}: a {c.role} at {c.rect}")
                if c.acts and not x <= c.middle[0] <= r:
                    outside.append(f"{w.title}: {c.name!r} at {c.rect}, the window from {x} to {r}")

        for section in ("Rotation", "Display", "Live", "Content", "Archive", "Export", "General", "About"):
            listen(self.open_settings(section))
        listen(self.ascii_window())
        w = self.open_settings("Archive")
        for nth, title in ((0, "Clairlune Library"), (1, "Clairlune Archive")):
            self.press(w, "Open", nth=nth)
            listen(self.window(title))
        if nameless:
            raise Wrong("controls a screen reader can't name: " + "; ".join(nameless))
        if outside:
            raise Wrong("controls beside their window: " + "; ".join(outside))
        w = self.open_settings("Rotation")
        before = self.settings().get("schedule.change_at_login", "true")
        system.press_control(self.control(w, "Change at login", "checkbox"))
        wait(
            "Change at login, pressed by a screen reader",
            lambda: self.settings().get("schedule.change_at_login", "true") != before,
            5,
        )

    # Screens, sleep, the clock, the desktop

    def screens(self):
        """Plugs a screen in, pulls one out, moves or changes one."""
        what = system.change_screens(self.rng)
        if not what:
            raise Skip("no screens to change")
        self.did.append(f"  {what}: {[(s.x, s.y, s.w, s.h, s.scale) for s in system.screens()]}")
        time.sleep(3)
        self.settle(60)
        # Windows minimizes what was on a screen that's pulled out. Opened
        # again, it has to come back on one that's there.
        back = [w.title for w in system.windows() if system.unminimize(w)]
        if back:
            self.did.append(f"  opened again: {back}")
            time.sleep(1.5)
        for w in system.windows():
            x, y, r, b = w.rect
            if not any(x < s.x + s.w and r > s.x and y < s.y + s.h and b > s.y for s in system.screens()):
                raise Wrong(f"{w.title!r} is on no screen now: {w.rect}")

    def screens_with_menu_open(self):
        self.menu()
        try:
            what = system.change_screens(self.rng)
            self.did.append(f"  {what}")
            time.sleep(2)
        finally:
            # (Also when the system refuses: the next click would only close it.)
            system.close_menu()
        time.sleep(2)
        self.settle(60)

    def spread(self):
        """One scene across all screens, and back."""
        if len(system.screens()) < 2:
            raise Skip("one screen")
        w = self.open_settings("Display")
        for name, want in (("Spread across", "true"), ("One each", "false")):
            self.press(w, name)
            wait("the spread in settings.toml", lambda: self.settings().get("display.span", "false") == want, 5)
            time.sleep(3)
            self.settle()
        self.ready()

    def displays_sleep(self):
        """The displays go dark and come back, and live plays again."""
        self.log()
        if not system.sleep_displays():
            raise Skip("this machine's displays don't sleep")
        time.sleep(6)
        system.wake_displays()
        time.sleep(4)
        self.settle()
        if self.settings().get("display.mode", "live") == "live":
            self.moving(True)

    def the_clock(self):
        """The timeline follows a clock that jumps, as after a night's sleep."""
        now = datetime.now()
        if not (1 <= now.hour <= 21):
            raise Skip("too near midnight for this")
        later = (now + timedelta(minutes=20)).replace(second=0, microsecond=0)
        slots = [("00:00", "forest"), (later.strftime("%H:%M"), "shore")]
        text = 'layout = "single"\n' + "".join(
            f'[[single.slot]]\nstart = "{t}"\ncontent = {{ type = "random", archetypes = ["{a}"] }}\n'
            for t, a in slots
        )
        self.close_windows()
        self.log()
        (CONFIG / "timeline.toml").write_text(text, encoding="utf-8")
        old = (CONFIG / "settings.toml").read_text(encoding="utf-8")
        s = re.sub(r"(?m)^paused = true", "paused = false", old)
        s = re.sub(r"\[rotation\]\s*\nmode = \"\w+\"\n?", "", s) + '\n[rotation]\nmode = "timeline"\n'
        (CONFIG / "settings.toml").write_text(s, encoding="utf-8")
        seen = []

        def shown(land):
            seen.extend(l for l in self.log() if "wallpaper applied" in l)
            return seen and f"archetype={land}" in seen[-1]

        moved = 0
        try:
            wait("the forest slot", lambda: shown("forest"), 60, 1)
            moved = 25 * 60
            system.move_clock(moved)
            system.wake_up()
            wait("the shore slot, after the clock went 25 minutes on", lambda: shown("shore"), 60, 1)
            system.move_clock(-moved)
            moved = 0
            system.wake_up()
            wait("the forest slot, after the clock went back", lambda: shown("forest"), 60, 1)
        finally:
            if moved:
                system.move_clock(-moved)
            s = (CONFIG / "settings.toml").read_text(encoding="utf-8")
            s = re.sub(r"(\[rotation\]\s*\nmode = )\"\w+\"", r'\1"generate"', s)
            (CONFIG / "settings.toml").write_text(s, encoding="utf-8")
            time.sleep(22)

    def desktop_restarts(self):
        """Explorer (the Dock and the menu bar on a Mac) crashes and returns."""
        system.restart_desktop()
        wait("the tray icon again", system.tray_icon, 40)
        time.sleep(4)
        self.look_at_the_menu()
        self.settle(60)
        if self.settings().get("display.mode", "live") == "live":
            self.moving(True)

    # The rules that always hold

    def always(self):
        if self.app.poll() is not None:
            code = self.app.returncode
            self.start()
            raise Wrong(f"the app ended by itself ({code})")
        found = {p.name for p in (DATA / "crashes").glob("*")} - self.crashes
        if found:
            self.crashes |= found
            text = (DATA / "crashes" / sorted(found)[-1]).read_text(encoding="utf-8", errors="replace")
            raise Wrong(f"a crash report: {text[:1500]}")
        wait("an answer from the app", system.answers, 10)

    def run(self, seconds, share=(1, 1), only=None):
        deck = [
            self.new_wallpaper, self.previous_wallpaper, self.pause_and_resume, self.theme, self.live, self.watch_the_change,
            self.save, self.save, self.look_at_the_menu, self.menu_by_accessibility, self.menu_from_behind, self.open_from_menu,
            self.one_monitor, self.quit_and_come_back, self.second_start, self.pick_folder, self.pick_folder,
            self.pick_image, self.pick_image, self.close_under_picker, self.openings, self.drag_window,
            self.drag_window, self.drag_when_busy, self.resize_window, self.minimize, self.front_across_screens, self.drag_across, self.maximize, self.drop_image, self.covered, self.read_aloud, self.screens, self.screens,
            self.screens, self.screens_with_menu_open, self.spread, self.displays_sleep, self.the_clock,
            self.desktop_restarts, self.alt_tap,
        ]  # fmt: skip
        if only:
            deck = [t for t in deck if t.__name__ in only]
        end = time.monotonic() + seconds
        self.start()
        self.rng.shuffle(deck)
        # Its share once, however long that takes.
        for task in deck[share[0] - 1 :: share[1]]:
            self.one(task)
        self.rng.seed(self.rng.random() + share[0])
        while time.monotonic() < end:
            self.one(self.rng.choice(deck))
        return self.report()

    def one(self, task):
        name = task.__name__
        self.did.append(name)
        self.count[name] = self.count.get(name, 0) + 1
        began = time.monotonic()
        said = "ok"
        self.left |= {w.title.split(":")[0]: w.rect for w in system.windows()}
        for step in (task, self.always):
            try:
                step()
            except (Skip, system.Refused) as e:
                said = f"skipped: {e}"
                self.skipped[f"{name}: {e}"] = self.skipped.get(f"{name}: {e}", 0) + 1
            except Exception as e:  # noqa: BLE001 (a broken helper is worth a report too)
                what = str(e) if isinstance(e, Wrong) else traceback.format_exc()
                said = f"WRONG: {what}"
                self.shots += 1
                shot = f"{self.shots:02}-{name}"
                try:
                    print("  in front:", system.front())
                except Exception as gone:  # noqa: BLE001 (the app may have ended)
                    print("  in front:", gone)
                system.shot(self.out / shot)
                if f"{name}: {what}" not in self.problems:
                    self.problems[f"{name}: {what}"] = f"{shot}, after " + "; ".join(self.did[-9:])
                self.tidy()
        print(f"{time.monotonic() - began:6.1f} s  {name}: {said}", flush=True)

    def tidy(self):
        """Back to a desktop the next task can start from."""
        for _ in range(3):
            try:
                self.left |= {w.title.split(":")[0]: w.rect for w in system.windows()}
                system.tidy()
                if self.app.poll() is None:
                    return
                self.start()
            except Exception:  # noqa: BLE001
                time.sleep(2)

    def report(self):
        print(f"\nhands: {sum(self.count.values())} things done, {len(self.problems)} problems")
        for what, how in self.problems.items():
            print(f"- {what}\n    {how}")
        print(f"did: {self.count}\nskipped: {self.skipped}")
        logs = self.out / "logs"
        if (DATA / "logs").is_dir():
            shutil.copytree(DATA / "logs", logs, dirs_exist_ok=True)
        odd = {}
        for f in (DATA / "logs").glob("*"):
            for line in f.read_text(encoding="utf-8", errors="replace").splitlines():
                line = re.sub(r"\x1b\[[0-9;]*m", "", line)
                if re.search(r" (WARN|ERROR) ", line):
                    key = re.sub(r"\d+", "N", line.split(" ", 1)[1].strip())[:200]
                    odd[key] = odd.get(key, 0) + 1
        for line, n in sorted(odd.items(), key=lambda x: -x[1])[:25]:
            print(f"  logged x{n}: {line}")
        return not self.problems


def pictures_to_open(where):
    from PIL import Image

    where.mkdir(parents=True, exist_ok=True)
    im = Image.linear_gradient("L").resize((320, 200)).convert("RGB")
    im.save(where / "sunset.png")
    im.save(where / "meadow \u82b1 \u00fc.jpg")
    im.save(where / "really a png.png")
    os.replace(where / "really a png.png", where / "really a png.jpg")
    im.resize((4000, 3)).save(where / "ribbon.png")
    (where / "bad picture.png").write_bytes(b"\x89PNG\r\n\x1a\n nothing here")
    (where / "bad empty.jpg").write_bytes(b"")


def main():
    a = argparse.ArgumentParser()
    a.add_argument("exe")
    a.add_argument("--seconds", type=float, default=300)
    a.add_argument("--seed", type=int, default=1)
    a.add_argument("--out", default="out")
    a.add_argument("--share", default="1/1")
    a.add_argument("--only", default="", help="names of tasks, by commas")
    a = a.parse_args()
    if os.environ.get("GITHUB_ACTIONS") != "true":
        sys.exit("These hands take the whole desktop over: only on GitHub's runners.")
    hands = Hands(a.exe, a.seed, a.out)
    hands.saves.mkdir(parents=True, exist_ok=True)
    pictures_to_open(hands.files)
    hands.write_settings()
    system.start(hands.out)
    print(f"seed {a.seed}, screens {system.screens()}", flush=True)
    try:
        share = tuple(int(n) for n in a.share.split("/"))
        ok = hands.run(a.seconds, share, [n for n in a.only.split(",") if n])
    finally:
        if hands.app and hands.app.poll() is None:
            hands.app.kill()
        system.stop()
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
