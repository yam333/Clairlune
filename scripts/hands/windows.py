"""Windows' half of the hands (hands.py): a mouse and a keyboard, the tray, the
menus, the pickers and the screens. Needs comtypes and Pillow, and the virtual
screens the workflow installs."""

import ctypes as C
import ctypes.wintypes as W
import os
import subprocess
import sys
import time
from collections import namedtuple

import comtypes
import comtypes.client
from comtypes import COMMETHOD, GUID, HRESULT, IUnknown
from PIL import Image, ImageGrab

Gone = comtypes.COMError
app = 0

u = C.WinDLL("user32", use_last_error=True)
k = C.WinDLL("kernel32", use_last_error=True)
shell = C.WinDLL("shell32")
shcore = C.WinDLL("shcore")
u.SetProcessDpiAwarenessContext.argtypes = [C.c_void_p]
u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
u.SendMessageTimeoutW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM, W.UINT, W.UINT, C.POINTER(C.c_size_t)]
u.PostMessageW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
u.GetForegroundWindow.restype = W.HWND
u.GetAncestor.restype = u.GetWindow.restype = W.HWND
u.WindowFromPoint.argtypes, u.WindowFromPoint.restype = [W.POINT], W.HWND
u.GetDlgItem.restype = W.HWND
for f in (u.GetMenuItemCount, u.GetMenuState, u.GetMenuStringW, u.GetMenuItemRect, u.GetSubMenu):
    f.argtypes = None
u.GetMenuItemCount.argtypes = [C.c_void_p]
u.GetMenuState.argtypes = [C.c_void_p, W.UINT, W.UINT]
u.GetMenuStringW.argtypes = [C.c_void_p, W.UINT, W.LPWSTR, C.c_int, W.UINT]
u.GetMenuItemRect.argtypes = [W.HWND, C.c_void_p, W.UINT, C.POINTER(W.RECT)]

Item = namedtuple("Item", "name enabled checked middle")
Window = namedtuple("Window", "id title rect")
Control = namedtuple("Control", "name role acts on rect element")
Control.middle = property(lambda c: ((c.rect[0] + c.rect[2]) / 2, (c.rect[1] + c.rect[3]) / 2))
Screen = namedtuple("Screen", "name x y w h scale area main")
Screen.pixels = 1

# Where a title bar is held, and a corner; both in from the window's edge.
TITLE, CORNER = 18, 3


def points(n):
    return n * u.GetDpiForSystem() / 96


# A mouse and a keyboard


class MOUSE(C.Structure):
    _fields_ = [("dx", W.LONG), ("dy", W.LONG), ("data", W.DWORD), ("flags", W.DWORD), ("time", W.DWORD), ("extra", C.c_size_t)]


class KEY(C.Structure):
    _fields_ = [("vk", W.WORD), ("scan", W.WORD), ("flags", W.DWORD), ("time", W.DWORD), ("extra", C.c_size_t)]


class EITHER(C.Union):
    _fields_ = [("mouse", MOUSE), ("key", KEY)]


class INPUT(C.Structure):
    _fields_ = [("type", W.DWORD), ("of", EITHER)]


def send(i):
    if u.SendInput(1, C.byref(i), C.sizeof(INPUT)) != 1:
        raise OSError(f"the desktop takes no input ({C.get_last_error()})")


def mouse(flags, data=0):
    send(INPUT(0, EITHER(mouse=MOUSE(0, 0, data & 0xFFFFFFFF, flags, 0, 0))))


def move(x, y):
    vx, vy, vw, vh = (u.GetSystemMetrics(i) for i in (76, 77, 78, 79))
    at = [int((v - o) * 65536 / n + 65536 / n / 2) for v, o, n in ((x, vx, vw), (y, vy, vh))]
    send(INPUT(0, EITHER(mouse=MOUSE(at[0], at[1], 0, 0xC001, 0, 0))))


def click(x, y, right=False, times=1, hold=0.05):
    move(x, y)
    time.sleep(0.12)
    for _ in range(times):
        mouse(8 if right else 2)
        time.sleep(hold)
        mouse(16 if right else 4)
        time.sleep(0.05)
    time.sleep(0.1)


def wheel(x, y, notches):
    move(x, y)
    time.sleep(0.05)
    mouse(0x800, notches * 120)
    time.sleep(0.25)


def drag(path):
    move(*path[0])
    time.sleep(0.2)
    mouse(2)
    time.sleep(0.2)
    for (ax, ay), (bx, by) in zip(path, path[1:]):
        for i in range(1, 16):
            move(ax + (bx - ax) * i / 15, ay + (by - ay) * i / 15)
            time.sleep(0.015)
    time.sleep(0.25)
    mouse(4)
    time.sleep(0.2)


def freeze(on):
    """Stops the app where it is, as when the computer is busy, or lets it go on."""
    k.OpenProcess.restype = W.HANDLE
    h = W.HANDLE(k.OpenProcess(0x0800, False, app))
    if not h:
        raise OSError("the app can't be stopped")
    nt = C.WinDLL("ntdll")
    (nt.NtSuspendProcess if on else nt.NtResumeProcess)(h)
    k.CloseHandle(h)


def drag_late(a, b, released):
    """A drag whose press the app only gets to halfway, or when it's over."""

    def on_to(c, d):
        for i in range(1, 11):
            move(c[0] + (d[0] - c[0]) * i / 10, c[1] + (d[1] - c[1]) * i / 10)
            time.sleep(0.02)

    half = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)
    move(*a)
    time.sleep(0.5)
    freeze(True)
    try:
        mouse(2)
        time.sleep(0.05)
        on_to(a, half)
        if released:
            on_to(half, b)
            mouse(4)
        time.sleep(0.1)
    finally:
        freeze(False)
    time.sleep(0.5)
    if not released:
        on_to(half, b)
        time.sleep(0.25)
        mouse(4)


VK = {"enter": 13, "escape": 27, "tab": 9, "alt": 18, "ctrl": 17, "shift": 16, "win": 0x5B, "f4": 0x73, "up": 38,
      "down": 40, "left": 37, "right": 39, "menu": 0x5D, "f10": 0x79}  # fmt: skip


def keys(*names):
    """One press of keys held together: keys("alt", "f4")."""
    codes = [VK.get(n) or ord(n.upper()) for n in names]
    for c in codes:
        send(INPUT(1, EITHER(key=KEY(c, u.MapVirtualKeyW(c, 0), 1 if c in (0x5B, 0x5D, 37, 38, 39, 40) else 0, 0, 0))))
        time.sleep(0.03)
    for c in reversed(codes):
        send(INPUT(1, EITHER(key=KEY(c, u.MapVirtualKeyW(c, 0), 3 if c in (0x5B, 0x5D, 37, 38, 39, 40) else 2, 0, 0))))
        time.sleep(0.03)
    time.sleep(0.1)


def key(what):
    if what == "close":
        keys("alt", "f4")
    else:
        keys(what)


def write(text):
    units = text.encode("utf-16-le")
    for i in range(0, len(units), 2):
        c = int.from_bytes(units[i : i + 2], "little")
        send(INPUT(1, EITHER(key=KEY(0, c, 4, 0, 0))))
        send(INPUT(1, EITHER(key=KEY(0, c, 6, 0, 0))))
        time.sleep(0.004)
    time.sleep(0.2)


# Windows

EACH = C.WINFUNCTYPE(C.c_int, W.HWND, W.LPARAM)


def name_of(h):
    b = C.create_unicode_buffer(256)
    u.GetClassNameW(h, b, 256)
    return b.value


def text_of(h):
    b = C.create_unicode_buffer(512)
    u.GetWindowTextW(h, b, 512)
    return b.value


def owner(h):
    p = W.DWORD()
    u.GetWindowThreadProcessId(W.HWND(h), C.byref(p))
    return p.value


def rect_of(h):
    r = W.RECT()
    # What shows of it: GetWindowRect counts the invisible borders too.
    if C.WinDLL("dwmapi").DwmGetWindowAttribute(W.HWND(h), 9, C.byref(r), C.sizeof(r)):
        u.GetWindowRect(W.HWND(h), C.byref(r))
    return (r.left, r.top, r.right, r.bottom)


def tops(pid=None, kind=None):
    out = []

    def each(h, _):
        if u.IsWindowVisible(W.HWND(h)) and (pid is None or owner(h) == pid) and (kind is None or name_of(h) == kind):
            out.append(h)
        return 1

    u.EnumWindows(EACH(each), 0)
    return out


def windows():
    """The app's own windows, the frontmost first."""
    out = []
    for h in tops(app):
        title = text_of(h)
        if title.startswith("Clairlune") and u.GetWindowLongW(W.HWND(h), -16) & 0x80000 and name_of(h) != "#32770":
            out.append(Window(h, title, rect_of(h)))
    return out


def raise_window(w):
    front = u.GetForegroundWindow()
    if front != w.id:
        # Only who has the front window may give it away: join them.
        me, them = k.GetCurrentThreadId(), u.GetWindowThreadProcessId(W.HWND(front), None)
        u.AttachThreadInput(me, them, True)
        u.BringWindowToTop(W.HWND(w.id))
        u.SetForegroundWindow(W.HWND(w.id))
        u.AttachThreadInput(me, them, False)
        time.sleep(0.3)


def in_front(w):
    return not u.IsIconic(W.HWND(w.id)) and u.GetForegroundWindow() == w.id


def minimized(w):
    return bool(u.IsIconic(W.HWND(w.id)))


def unminimize(w):
    """Opens a minimized window again, as its taskbar button does."""
    was = minimized(w)
    if was:
        u.PostMessageW(W.HWND(w.id), 0x112, 0xF120, 0)
    return was


def front():
    h = u.GetForegroundWindow()
    return (name_of(h), text_of(h), "ours" if owner(h) == app else owner(h)) if h else None


def bare_desktop():
    for h in tops():
        if u.GetWindowLongW(W.HWND(h), -16) & 0x20000 and text_of(h) and not u.IsIconic(W.HWND(h)):
            u.ShowWindow(W.HWND(h), 6)
    r = primary()
    move(r.x + r.w / 2, r.y + r.h - 80)
    time.sleep(0.5)


def answers():
    out = C.c_size_t()
    every = [h for h in tops(app)] + [tray_window()]
    for h in every:
        if h and not u.SendMessageTimeoutW(h, 0, 0, 0, 2, 4000, C.byref(out)):
            if u.IsWindow(W.HWND(h)):
                return False
    return True


# What a screen reader sees

uia = None
ROLES = {50000: "button", 50002: "checkbox", 50004: "edit", 50005: "link", 50007: "listitem", 50011: "menuitem",
         50013: "radio", 50015: "slider", 50019: "tab", 50020: "text", 50003: "combo", 50032: "window",
         50033: "pane", 50026: "group", 50014: "scrollbar", 50006: "image"}  # fmt: skip


def automation():
    global uia, U, cache
    if uia is None:
        U = comtypes.client.GetModule("UIAutomationCore.dll")
        uia = comtypes.client.CreateObject("{ff48dba4-60ef-4201-aa87-54103eef594e}", interface=U.IUIAutomation)
        cache = uia.CreateCacheRequest()
        # Rectangle, type, name, focusable, enabled, toggle state
        for p in (30001, 30003, 30005, 30009, 30010, 30086):
            cache.AddProperty(p)
    return uia


def look(h):
    a = automation()
    root = a.ElementFromHandle(h)
    found = root.FindAllBuildCache(4, a.CreateTrueCondition(), cache)
    out = []
    for i in range(found.Length):
        e = found.GetElement(i)
        r = e.CachedBoundingRectangle
        role = ROLES.get(e.CachedControlType, str(e.CachedControlType))
        acts = role in ("button", "checkbox", "edit", "link", "radio", "slider", "tab", "combo")
        on = e.GetCachedPropertyValue(30086) if role == "checkbox" else None
        out.append(Control((e.CachedName or "").strip(), role, acts, on, (r.left, r.top, r.right, r.bottom), e))
    return out


def controls(w):
    return sorted(look(w.id), key=lambda c: (c.rect[0], c.rect[1]))


def press_control(c):
    """As Narrator presses it."""
    for pattern, kind, do in ((10015, "IUIAutomationTogglePattern", "Toggle"), (10000, "IUIAutomationInvokePattern", "Invoke")):
        p = c.element.GetCurrentPattern(pattern)
        if p:
            getattr(p.QueryInterface(getattr(U, kind)), do)()
            return
    raise OSError(f"{c.name!r} can't be pressed by a screen reader")


# The tray and its menu


class ICON(C.Structure):
    _fields_ = [("cb", W.DWORD), ("hwnd", W.HWND), ("uid", W.UINT), ("guid", C.c_byte * 16)]


def tray_window():
    h = None
    found = []
    while h := u.FindWindowExW(None, W.HWND(h), "tray_icon_app", None):
        if owner(h) == app:
            found.append(h)
    return found[0] if found else None


def tray_icon():
    """Where the icon is, out of the hidden ones."""
    h = tray_window()
    if not h:
        return None
    promote()
    for uid in range(0, 8):
        r = W.RECT()
        n = ICON(C.sizeof(ICON), h, uid)
        if shell.Shell_NotifyIconGetRect(C.byref(n), C.byref(r)) == 0:
            at = (r.left, r.top, r.right, r.bottom)
            if not among_hidden(at):
                return at
            hidden[app] = hidden.get(app, 0) + 1
            if hidden[app] == 40:
                print("  still among the hidden icons: Explorer starts over")
                restart_desktop()
            return None
    return None


hidden = {}


def among_hidden(at):
    """A hidden icon says it's where the arrow to the hidden ones is."""
    for c in taskbar():
        if "hidden icon" in c.name.lower():
            x = (at[0] + at[2]) / 2
            return c.rect[0] <= x <= c.rect[2]
    return False


def taskbar():
    """The taskbar's buttons: they are in a window inside its window."""
    bar = u.FindWindowW("Shell_TrayWnd", None)
    inside = []

    def each(h, _):
        if name_of(h).endswith("DesktopWindowContentBridge"):
            inside.append(h)
        return 1

    if bar:
        u.EnumChildWindows(W.HWND(bar), EACH(each), 0)
    return [c for h in inside for c in look(h)]


def promote():
    import winreg

    root = r"Control Panel\NotifyIconSettings"
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, root) as top:
            for i in range(winreg.QueryInfoKey(top)[0]):
                name = winreg.EnumKey(top, i)
                with winreg.OpenKey(top, name, 0, winreg.KEY_READ | winreg.KEY_WRITE) as one:
                    try:
                        path = winreg.QueryValueEx(one, "ExecutablePath")[0]
                        shown = winreg.QueryValueEx(one, "IsPromoted")[0]
                    except FileNotFoundError:
                        shown = 0
                    if "clairlune" in path.lower() and not shown:
                        winreg.SetValueEx(one, "IsPromoted", 0, winreg.REG_DWORD, 1)
    except OSError:
        pass


def click_tray():
    at = tray_icon()
    if not at:
        raise OSError("no tray icon")
    click((at[0] + at[2]) / 2, (at[1] + at[3]) / 2, right=True)


def menu_from_behind():
    """The icon's click without the right to come forward that comes with a
    real one, as it is now and then after Explorer restarted."""
    for button in (0x0204, 0x0205):
        u.PostMessageW(W.HWND(tray_window()), 6002, 0, button)


def press_tray():
    """The keyboard's way: Win+B goes to the tray, arrows to the icon, the
    menu key opens it."""
    a = automation()
    # (Now and then Windows leaves the focus on Start: press it again.)
    for _ in range(3):
        keys("win", "b")
        time.sleep(0.6)
        for _ in range(16):
            e = a.GetFocusedElement()
            if "clairlune" in (e.CurrentName or "").lower():
                keys("shift", "f10")
                return
            keys("right")
            time.sleep(0.15)
    raise OSError("the arrows never came to the icon")


def menus():
    """The open menus, the first one first."""
    return [h for h in reversed(tops(app, "#32768"))]


def menu_count():
    return len(menus())


def menu(depth=0):
    open_ = menus()
    if len(open_) <= depth:
        return None
    # Each submenu's window is over the one before it.
    h = open_[depth]
    m = C.c_size_t()
    if not u.SendMessageTimeoutW(h, 0x01E1, 0, 0, 2, 2000, C.byref(m)) or not m.value:
        return None
    out = []
    for i in range(max(u.GetMenuItemCount(m.value), 0)):
        state = u.GetMenuState(m.value, i, 0x400) & 0xFF
        text = C.create_unicode_buffer(256)
        u.GetMenuStringW(m.value, i, text, 256, 0x400)
        r = W.RECT()
        u.GetMenuItemRect(None, m.value, i, C.byref(r))
        if text.value:
            name = text.value.replace("&", "").split("\t")[0]
            out.append(Item(name, not state & 3, bool(state & 8), ((r.left + r.right) / 2, (r.top + r.bottom) / 2)))
    return out or None


def close_menu(how="escape"):
    for _ in range(4):
        if not menus():
            return
        if how == "click":
            r = primary()
            click(r.x + 30, r.y + r.h * 0.45)
        else:
            keys("escape")
        time.sleep(0.25)


# Pickers


def pickers():
    return tops(app, "#32770")


def picker():
    found = pickers()
    # Ready once it has its name field.
    return found[0] if found and any(c.role == "edit" for c in look(found[-1])) else None


def pick(path, folder=False):
    h = pickers()[-1]
    u.SetForegroundWindow(W.HWND(h))
    field = next(c for c in look(h) if c.role == "edit" and c.name.rstrip(":") in ("File name", "Folder"))
    click(*field.middle)
    keys("ctrl", "a")
    write(str(path))
    keys("enter")
    time.sleep(1.0)
    if folder and os.path.isdir(path) and u.IsWindow(W.HWND(h)):
        ok = u.GetDlgItem(W.HWND(h), 1)
        x, y, r, b = rect_of(ok)
        click((x + r) / 2, (y + b) / 2)


def cancel_picker():
    for _ in range(6):
        found = pickers()
        if not found:
            return
        u.SetForegroundWindow(W.HWND(found[0]))
        time.sleep(0.2)
        keys("escape")
        time.sleep(0.6)


# Screens


class MONITOR(C.Structure):
    _fields_ = [("cb", W.DWORD), ("all", W.RECT), ("work", W.RECT), ("flags", W.DWORD), ("name", C.c_wchar * 32)]


def screens():
    out = []

    def each(h, dc, r, l):
        m = MONITOR(C.sizeof(MONITOR))
        u.GetMonitorInfoW(W.HMONITOR(h), C.byref(m))
        dx, dy = W.UINT(), W.UINT()
        shcore.GetDpiForMonitor(W.HMONITOR(h), 0, C.byref(dx), C.byref(dy))
        a, w = m.all, m.work
        out.append(
            Screen(m.name, a.left, a.top, a.right - a.left, a.bottom - a.top, dx.value / 96,
                   (w.left, w.top, w.right, w.bottom), bool(m.flags & 1))  # fmt: skip
        )
        return 1

    u.EnumDisplayMonitors(None, None, C.WINFUNCTYPE(C.c_int, W.HMONITOR, W.HDC, C.POINTER(W.RECT), W.LPARAM)(each), 0)
    return out


def primary():
    return next(s for s in screens() if s.main)


class DEVMODE(C.Structure):
    _fields_ = [
        ("name", C.c_wchar * 32), ("spec", W.WORD), ("driver", W.WORD), ("size", W.WORD), ("extra", W.WORD),
        ("fields", W.DWORD), ("x", W.LONG), ("y", W.LONG), ("turn", W.DWORD), ("fixed", W.DWORD), ("color", C.c_short),
        ("duplex", C.c_short), ("yres", C.c_short), ("tt", C.c_short), ("collate", C.c_short), ("form", C.c_wchar * 32),
        ("logpixels", W.WORD), ("bits", W.DWORD), ("w", W.DWORD), ("h", W.DWORD), ("flags", W.DWORD), ("hz", W.DWORD),
        ("rest", W.DWORD * 8),
    ]  # fmt: skip


class DEVICE(C.Structure):
    _fields_ = [("cb", W.DWORD), ("name", C.c_wchar * 32), ("text", C.c_wchar * 128), ("flags", W.DWORD),
                ("id", C.c_wchar * 128), ("key", C.c_wchar * 128)]  # fmt: skip


def devices():
    """(name, attached, main) of every output with a screen."""
    out = []
    for i in range(32):
        d = DEVICE(C.sizeof(DEVICE))
        if not u.EnumDisplayDevicesW(None, i, C.byref(d), 0):
            break
        m = DEVICE(C.sizeof(DEVICE))
        if u.EnumDisplayDevicesW(d.name, 0, C.byref(m), 0):
            out.append((d.name, bool(d.flags & 1), bool(d.flags & 4)))
    return out


def modes(name):
    out = set()
    i = 0
    d = DEVMODE(size=C.sizeof(DEVMODE))
    while u.EnumDisplaySettingsW(name, i, C.byref(d)):
        if d.w >= 1024 and d.h >= 720:
            out.add((d.w, d.h))
        i += 1
    return sorted(out)


class Refused(Exception):
    """The screens stay as they are: this machine's doing, not the app's."""


def set_mode(name, x=None, y=None, w=None, h=None):
    d = DEVMODE(size=C.sizeof(DEVMODE))
    if x is not None:
        d.x, d.y = int(x), int(y)
        d.fields |= 0x20
    if w is not None:
        d.w, d.h = w, h
        d.fields |= 0x180000
    # The driver is busy at times.
    for _ in range(5):
        r = u.ChangeDisplaySettingsExW(name, C.byref(d), None, 0x10000001, None)
        u.ChangeDisplaySettingsExW(None, None, None, 0, None)
        if not r:
            return
        time.sleep(1.5)
    raise Refused(f"{name} doesn't take {(x, y, w, h)}: {r}")


class SCALE(C.Structure):
    _fields_ = [("type", C.c_int), ("size", C.c_uint), ("low", C.c_uint), ("high", C.c_int), ("id", C.c_uint),
                ("a", C.c_int), ("b", C.c_int), ("c", C.c_int)]  # fmt: skip


def set_scale(steps):
    """The scale of every screen that takes it, in steps from the advised one.
    Windows' own Settings does it like this; there's no documented way."""
    n, m = W.UINT(), W.UINT()
    u.GetDisplayConfigBufferSizes(2, C.byref(n), C.byref(m))
    paths, infos = (C.c_uint * (18 * n.value))(), (C.c_uint * (16 * m.value))()
    if u.QueryDisplayConfig(2, C.byref(n), paths, C.byref(m), infos, None):
        return
    for i in range(n.value):
        low, high, source = paths[18 * i], paths[18 * i + 1], paths[18 * i + 2]
        s = SCALE(-4, 24, low, C.c_int(high).value, source, steps)
        u.DisplayConfigSetDeviceInfo(C.byref(s))


def change_screens(rng):
    there = devices()
    on = [d for d in there if d[1]]
    off = [d for d in there if not d[1]]
    extra = [d for d in on if not d[2]]
    ways = ["scale"]
    if off:
        ways += ["plug"] * 4
    if extra:
        ways += ["pull", "pull", "move", "size", "size", "main"]
    ways += ["all out"] if len(there) > 1 else []
    what = rng.choice(ways)
    before = {s.name: s for s in screens()}
    right = max(s.x + s.w for s in before.values())
    if what == "plug":
        name = rng.choice(off)[0]
        side = rng.choice(["left", "right", "above"])
        x, y = {"left": (-1920, 0), "right": (right, 0), "above": (0, -1080)}[side]
        set_mode(name, x, y, 1920, 1080)
        what = f"plugged {name} in, {side}"
    elif what == "pull":
        name = rng.choice(extra)[0]
        set_mode(name, 0, 0, 0, 0)
        what = f"pulled {name} out"
    elif what == "move":
        name = rng.choice(extra)[0]
        s = before[name]
        x, y = rng.choice([(-s.w, rng.randrange(-300, 300)), (right, 100), (0, -s.h)])
        set_mode(name, x, y)
        what = f"moved {name} to {x},{y}"
    elif what == "size":
        name = rng.choice(extra)[0]
        w, h = rng.choice(modes(name))
        set_mode(name, None, None, w, h)
        what = f"made {name} {w}x{h}"
    elif what == "main":
        # Another main screen: everything moves over so that it's at 0,0.
        name = rng.choice(extra)[0]
        s = before[name]
        for o in before.values():
            d = DEVMODE(size=C.sizeof(DEVMODE), fields=0x20, x=o.x - s.x, y=o.y - s.y)
            u.ChangeDisplaySettingsExW(o.name, C.byref(d), None, 0x10000001 | (0x10 if o.name == name else 0), None)
        u.ChangeDisplaySettingsExW(None, None, None, 0, None)
        what = f"made {name} the main screen"
    elif what == "scale":
        steps = rng.choice([-1, 0, 1, 2])
        set_scale(steps)
        what = f"scale {steps:+} steps"
    else:
        # Both at once, as when a dock is pulled out, and back.
        for do in ("disable", "enable"):
            subprocess.run(
                ["pwsh", "-NoProfile", "-c", f"Get-PnpDevice -Class Display | ? InstanceId -like 'ROOT*' | {do}-PnpDevice -Confirm:$false"],
                capture_output=True, timeout=60)  # fmt: skip
            time.sleep(rng.choice([0.5, 5]))
        what = "all screens out and in again"
    time.sleep(1.5)
    return what


# Wallpapers


class IDesktopWallpaper(IUnknown):
    _iid_ = GUID("{B92B56A9-8B55-4E14-9A89-0199BBB6F93B}")
    _methods_ = [
        COMMETHOD([], HRESULT, "SetWallpaper", (["in"], W.LPCWSTR), (["in"], W.LPCWSTR)),
        COMMETHOD([], HRESULT, "GetWallpaper", (["in"], W.LPCWSTR), (["in"], C.POINTER(C.c_void_p))),
        COMMETHOD([], HRESULT, "GetMonitorDevicePathAt", (["in"], W.UINT), (["in"], C.POINTER(C.c_void_p))),
        COMMETHOD([], HRESULT, "GetMonitorDevicePathCount", (["in"], C.POINTER(W.UINT))),
        COMMETHOD([], HRESULT, "GetMonitorRECT", (["in"], W.LPCWSTR), (["in"], C.POINTER(W.RECT))),
    ]


def taken(p):
    s = C.wstring_at(p.value) if p.value else ""
    C.WinDLL("ole32").CoTaskMemFree(p)
    return s


def wallpapers():
    d = comtypes.CoCreateInstance(GUID("{C2CF3110-460E-4FC1-B9D0-8A1C0C9CC4BD}"), interface=IDesktopWallpaper)
    n = W.UINT()
    d.GetMonitorDevicePathCount(C.byref(n))
    out = []
    for i in range(n.value):
        p = C.c_void_p()
        d.GetMonitorDevicePathAt(i, C.byref(p))
        name = taken(p)
        r = W.RECT()
        try:
            d.GetMonitorRECT(name, C.byref(r))
        except Gone:
            continue
        if r.right <= r.left:
            continue
        p = C.c_void_p()
        d.GetWallpaper(name, C.byref(p))
        out.append(taken(p))
    return out


def picture_size(path):
    with Image.open(path) as im:
        return im.size


def region(s):
    # Clear of the taskbar and, on the main screen, the desktop's icons. (All
    # the rest: a balloon near the side may be all that moves.)
    left = 0.1 if s.main else 0
    return (int(s.x + s.w * left), int(s.y), int(s.x + s.w), int(s.y + s.h * 0.88))


def calm():
    """Whether Windows is asked to show no animations."""
    on = C.c_int(1)
    u.SystemParametersInfoW(0x1042, 0, C.byref(on), 0)
    return not on.value


def changes(s, seconds):
    first = ImageGrab.grab(region(s), all_screens=True).tobytes()
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        time.sleep(0.4)
        if ImageGrab.grab(region(s), all_screens=True).tobytes() != first:
            return True
    return False


def shot(path):
    try:
        ImageGrab.grab(all_screens=True).save(f"{path}.png")
    except OSError as e:
        print(f"  (no picture of it: {e})")


# Sleep, the clock, the desktop


def sleep_displays():
    out = C.c_size_t()
    u.SendMessageTimeoutW(0xFFFF, 0x112, 0xF170, 2, 2, 2000, C.byref(out))
    return True


def wake_displays():
    for i in (1, -1, 1):
        mouse(1)
        move(400 + i * 40, 300)
        time.sleep(0.2)
    wake_up()


def wake_up():
    """What Windows says after a night's sleep."""
    h = u.FindWindowW("ClairluneSystemWatcher", None)
    for what in (0x12, 0x7):
        u.PostMessageW(h, 0x218, what, 0)


def move_clock(seconds):
    subprocess.run(["pwsh", "-NoProfile", "-c", f"Set-Date -Adjust ([TimeSpan]::FromSeconds({seconds}))"], check=True, capture_output=True)


def restart_desktop():
    subprocess.run(["taskkill", "/f", "/im", "explorer.exe"], capture_output=True)
    for _ in range(20):
        time.sleep(0.5)
        if u.FindWindowW("Shell_TrayWnd", None):
            return
    subprocess.Popen(["explorer.exe"])
    time.sleep(4)


def maximize(w):
    raise_window(w)
    keys("win", "up")


COVERED, SHOWING = r"monitor covered .*covered=true", r"monitor covered .*covered=false"


def cover():
    """Another app's window, maximized on the main screen."""
    code = "import tkinter as t; r = t.Tk(); r.title('Something else'); r.state('zoomed'); r.mainloop()"
    return subprocess.Popen([sys.executable, "-c", code])


def hide(w):
    """Settings draws its own button for this."""
    click(*next(c for c in controls(w) if c.name == "Minimize").middle)


def file_in_folder(path):
    """Opens the file's folder and says where in it the file is."""
    # Only the path in quotes: with all of it in them Explorer opens Documents.
    subprocess.Popen(f'explorer.exe /select,"{path}"')
    end = time.monotonic() + 15
    while time.monotonic() < end:
        time.sleep(0.5)
        for h in tops(kind="CabinetWClass"):
            u.SetWindowPos(W.HWND(h), None, 0, 0, 640, 480, 0x14)
            try:
                inside = look(h)
            except Gone:
                continue  # Not done opening.
            for c in inside:
                if c.role == "listitem" and c.name.split(".")[0] == path.name.split(".")[0] and c.rect[2] > c.rect[0]:
                    time.sleep(0.5)
                    c = next((x for x in look(h) if x.role == "listitem" and x.name == c.name), c)
                    return (c.rect[0] + 30, (c.rect[1] + c.rect[3]) / 2)
    for h in tops(kind="CabinetWClass"):
        inside = []
        u.EnumChildWindows(W.HWND(h), EACH(lambda c, _: inside.append(name_of(c)) or 1), 0)
        print("  the folder:", set(inside), [(c.role, c.name) for c in look(h)][:40])
    return None


def close_folders():
    for h in tops(kind="CabinetWClass"):
        u.PostMessageW(W.HWND(h), 0x10, 0, 0)


def start(out):
    comtypes.CoInitialize()
    for service in ("w32time", "vmictimesync"):
        subprocess.run(["net", "stop", service], capture_output=True)
    subprocess.run(["taskkill", "/f", "/im", "SystemPropertiesRemote.exe", "/im", "SystemPropertiesPerformance.exe"], capture_output=True)
    for h in tops():
        if name_of(h) == "#32770":
            u.PostMessageW(W.HWND(h), 0x10, 0, 0)
    # As on everyone's PC, not whoever asks for the front gets it.
    u.SystemParametersInfoW(0x2001, 0, C.c_void_p(200000), 2)
    # And its animations, which servers go without.
    u.SystemParametersInfoW(0x1043, 0, C.c_void_p(1), 2)
    bare_desktop()
    shot(out / "00-desktop")
    print("outputs", devices())


def stop():
    subprocess.run(["net", "start", "w32time"], capture_output=True)


def tidy():
    close_menu()
    cancel_picker()
    for w in windows():
        u.PostMessageW(W.HWND(w.id), 0x10, 0, 0)
    time.sleep(1.0)
