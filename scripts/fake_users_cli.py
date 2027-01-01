#!/usr/bin/env python3
"""A crowd of made-up people using clairlune-cli badly, to find what breaks.

    python3 scripts/fake_users_cli.py target/release/clairlune-cli
    python3 scripts/fake_users_cli.py BIN --seconds 60 --seed 7 --only plumber

Each fake user has habits (typos, odd file names, closed pipes, damaged
files) and picks a random handful of them, so no two sit down alike. After
every command the same rules are checked:

- it never crashes, is never killed by a signal and never hangs;
- success means a readable output file of the size asked for;
- failure means a message on stderr, exit code 1 or 2, no half-written file,
  and whatever was at the output path before still there, unchanged;
- the same command gives the same bytes twice.

Nothing here sets a wallpaper: `set`, `live` and `restore` are only run where
they aren't supported (Linux). Everything is written to a temporary folder.
Standard library only.
"""

import argparse
import concurrent.futures
import hashlib
import json
import os
import random
import re
import shutil
import signal
import stat
import struct
import subprocess
import sys
import tempfile
import threading
import time
import zlib

LINUX = sys.platform.startswith("linux")
WINDOWS = os.name == "nt"
TIMEOUT = 60

BIN = ""
IDS = {}
# Seeds whose scene has a dark version, for the commands that must work:
# which ones do changes whenever there is more to compose from.
SEEDS = []
PROBLEMS = []
RUNS = [0]
LOCK = threading.Lock()


def problem(user, what, cmd, out):
    with LOCK:
        shown = " ".join(repr(a) if not isinstance(a, str) or re.search(r"[^\w./=:-]", a) else a for a in cmd)
        PROBLEMS.append((user, what, shown[:400], out.strip()[-500:]))


class Result:
    def __init__(self, code, out, err, seconds):
        self.code, self.out, self.err, self.seconds = code, out, err, seconds


def run(user, args, env=None, cwd=None, stdout=None, ok_codes=(0, 1, 2), before=None):
    """Runs the CLI and checks what holds for every command."""
    cmd = [BIN, *args]
    started = time.monotonic()
    with LOCK:
        RUNS[0] += 1
    try:
        p = subprocess.run(
            cmd, env=env, cwd=cwd, stdin=subprocess.DEVNULL,
            stdout=stdout if stdout is not None else subprocess.PIPE,
            stderr=subprocess.PIPE, timeout=TIMEOUT, preexec_fn=before,
        )
    except subprocess.TimeoutExpired:
        problem(user, f"hung for {TIMEOUT} s", args, "")
        return Result(None, "", "", TIMEOUT)
    except (OSError, ValueError):  # a name the system itself refuses
        return Result(2, "", "refused by the system", 0)
    out = (p.stdout or b"").decode("utf-8", "replace")
    err = (p.stderr or b"").decode("utf-8", "replace")
    r = Result(p.returncode, out, err, time.monotonic() - started)
    if "panicked" in err or "crashed at" in err or p.returncode == 101:
        problem(user, "crashed", args, err)
    elif p.returncode not in ok_codes:
        problem(user, f"exit code {p.returncode}", args, err)
    elif p.returncode > 0 and not err.strip():
        problem(user, "failed without saying why", args, out)
    return r


# ---- Reading what it wrote -------------------------------------------------


def png_size(path):
    """(width, height) of a whole, undamaged PNG; raises otherwise."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG")
    at, size, seen_end, idat = 8, None, False, []
    while at < len(data):
        (n,) = struct.unpack(">I", data[at : at + 4])
        kind, body = data[at + 4 : at + 8], data[at + 8 : at + 8 + n]
        if zlib.crc32(kind + body) != struct.unpack(">I", data[at + 8 + n : at + 12 + n])[0]:
            raise ValueError("bad checksum")
        if kind == b"IHDR":
            size = struct.unpack(">II", body[:8])
        elif kind == b"IDAT":
            idat.append(body)
        elif kind == b"IEND":
            seen_end = True
        at += 12 + n
    if not size or not seen_end:
        raise ValueError("cut short")
    zlib.decompress(b"".join(idat))
    return size


def gif_size(path):
    with open(path, "rb") as f:
        data = f.read()
    if data[:6] != b"GIF89a" or data[-1:] != b";":
        raise ValueError("not a whole GIF")
    return struct.unpack("<HH", data[6:10])


def digest(path):
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def render(user, args, out, size=None, reader=png_size, **kw):
    """A command that writes `out`: checks the file against the result."""
    old = digest(out) if os.path.isfile(out) else None
    r = run(user, args, **kw)
    if r.code == 0:
        try:
            got = reader(out)
            if size and tuple(got) != tuple(size):
                problem(user, f"asked for {size}, got {got}", args, r.out)
        except (OSError, ValueError, struct.error, zlib.error) as e:
            problem(user, f"said it worked, but the file is bad: {e}", args, r.out)
    elif r.code in (1, 2):
        now = digest(out) if os.path.isfile(out) else None
        if now != old:
            what = "destroyed the file that was there" if old else "left a half-written file"
            problem(user, f"failed and {what}", args, r.err)
    folder = os.path.dirname(out)
    if r.code is not None and r.code >= 0 and any(n.endswith(".part") for n in (os.listdir(folder) if os.path.isdir(folder) else [])):
        problem(user, "left its working file behind", args, r.err)
    return r


# ---- The people ------------------------------------------------------------

SMALL = ["160x90", "320x180", "200x400", "333x97"]


def pick_size(rng):
    s = rng.choice(SMALL)
    w, h = s.split("x")
    return s, (int(w), int(h))


def newcomer(rng, home):
    """Follows the docs, with typos."""
    me = "newcomer"
    commands = ["generate", "contact-sheet", "gif", "package", "monitors", "set", "restore", "live", "preview-activity"]
    for _ in range(4):
        c = rng.choice(commands)
        run(me, [c, "--help"], ok_codes=(0,))
        run(me, [c[:-1]], ok_codes=(2,))
    run(me, [], ok_codes=(2,))
    run(me, ["--version"], ok_codes=(0,))
    out = os.path.join(home, "wallpaper.png")
    bad = rng.choice([
        ["--seed", "-1"], ["--seed", "seven"], ["--seed", str(2**64)], ["--seed", ""], ["--seed", "0x7"],
        ["--size", "1920"], ["--size", "x"], ["--size", "0x0"], ["--size", "-5x5"], ["--size", "1920*1080"],
        ["--size", "99999999999x1"], ["--size", "1920x1080x3"], ["--size", "1e3x1e3"],
        ["--theme", "blue"], ["--theme", "DARK"], ["--activity", "Stroll"], ["--activity", ""],
        ["--archetype", "mountain"], ["--weather", "snowing"], ["--look", "dithered"], ["--zoom", "far"],
        ["--contrast", "max"], ["--palette", "Nord"], ["--letters", "ascii"], ["--time-ms", "-1"],
        ["--time-ms", str(2**63)],
    ])
    r = render(me, ["generate", "--out", out, *bad], out)
    if r.code == 0:
        problem(me, "took a wrong value", bad, r.out)
    size, wh = pick_size(rng)
    render(me, ["generate", "--seed", str(rng.randrange(2**64)), "--size", size, "--out", out], out, wh)
    # Unsupported here, said plainly.
    if LINUX:
        for c in (["set"], ["restore"], ["live"], ["monitors"], ["set", "--dry-run"]):
            r = run(me, c, env={"HOME": home, "PATH": "/usr/bin:/bin"})
            if r.code == 0:
                problem(me, "claims to work on Linux", c, r.out)


def picky(rng, home):
    """Forces choices, any with any, and expects to get them (or a no)."""
    me = "picky"
    flags = {"activity": IDS["activity"], "archetype": IDS["archetype"], "weather": IDS["weather"],
             "look": ["line", "dither", "engraved"], "zoom": ["close", "wide", "vast"],
             "contrast": ["soft", "normal", "high", "vary"], "palette": IDS["palette"], "letters": IDS["letters"],
             "moment": IDS["moment"]}
    for i in range(6):
        habits = rng.sample(sorted(flags), rng.randint(1, len(flags)))
        want = {k: rng.choice(flags[k]) for k in habits}
        size, wh = pick_size(rng)
        out, rec = os.path.join(home, f"p{i}.png"), os.path.join(home, f"p{i}.json")
        args = ["generate", "--seed", str(rng.randrange(2**64)), "--size", size, "--out", out, "--recipe-out", rec,
                "--theme", rng.choice(["dark", "light"])]
        for k, v in want.items():
            args += [f"--{k}", v]
        if rng.random() < 0.3:
            args.append("--no-buddy")
        r = render(me, args, out, wh)
        if r.code != 0:
            continue
        with open(rec, encoding="utf-8") as f:
            recipe = json.load(f)
        for k in ("activity", "archetype", "weather", "look", "zoom", "palette", "letters", "moment"):
            got = recipe.get(k, DEFAULTS.get(k))
            got = got["dark"].removesuffix("_night") if isinstance(got, dict) else got
            if k == "palette" and want.get(k) == "classic":
                continue  # a family of palettes with names of their own
            # Not every choice goes with every other: then it must say so.
            if k in want and got != want[k] and f"{k} {want[k]}" not in r.err:
                problem(me, f"a forced {k} was dropped without a word", args, f"wanted {want[k]}, got {got}")
        # The recipe makes the same picture again.
        again = os.path.join(home, f"p{i}-again.png")
        a = ["generate", "--recipe", rec, "--size", size, "--out", again, "--theme", args[args.index("--theme") + 1]]
        if "--no-buddy" in args:
            a.append("--no-buddy")
        if render(me, a, again, wh).code == 0 and digest(again) != digest(out):
            problem(me, "the recipe draws another picture", a, "")


DEFAULTS = {"palette": "classic", "letters": "text", "look": "line", "zoom": "close"}


def plumber(rng, home):
    """Pipes, closed pipes, full disks, no HOME, odd environments."""
    me = "plumber"
    out = os.path.join(home, "o.png")
    base = ["generate", "--seed", str(rng.randrange(1000)), "--size", "160x90", "--out", out]
    sheet = ["contact-sheet", "--count", "6", "--tile", "160x90", "--out", os.path.join(home, "s.png")]
    if not WINDOWS:
        # `... | head -1`: the reader goes away.
        for args in (base, sheet, ["--help"], ["generate", "--help"]):
            r, w = os.pipe()
            os.close(r)
            try:
                run(me, args, stdout=w, ok_codes=(0, 1, 2, -signal.SIGPIPE))
            finally:
                os.close(w)
    if LINUX:
        with open("/dev/full", "w") as full:
            run(me, base, stdout=full)
        r = run(me, ["generate", "--seed", SEEDS[0], "--size", "160x90", "--out", "/dev/full"])
        if r.code == 0:
            problem(me, "wrote to a full disk and called it done", ["--out", "/dev/full"], r.out)
        r = run(me, ["gif", "--seed", SEEDS[0], "--size", "160x90", "--out", "/dev/full"])
        if r.code == 0:
            problem(me, "wrote to a full disk and called it done", ["gif", "--out", "/dev/full"], r.out)
        run(me, ["contact-sheet", "--count", "1", "--tile", "160x90", "--out", "/dev/full"], ok_codes=(1,))
        run(me, ["generate", "--seed", SEEDS[0], "--size", "160x90", "--out", "/dev/null"])
    for env in ({}, {"HOME": ""}, {"LANG": "C", "LC_ALL": "C"}, {"CLAIRLUNE_LOG": "=,=!!"}, {"CLAIRLUNE_LOG": "trace"},
                {"NO_COLOR": "1", "TERM": "dumb"}, {"RUST_BACKTRACE": "full"}):
        e = dict(env)
        if WINDOWS:
            e["SystemRoot"] = os.environ.get("SystemRoot", "C:\\Windows")
        render(me, base, out, (160, 90), env=e)
    log = rng.choice([os.path.join(home, "no", "such", "log.txt"), home, "", os.path.join(home, "log.txt")])
    render(me, [*base, "--log-file", log, "-vvv"], out)
    if LINUX:
        import resource
        for mb in (64, 256):
            cap = lambda mb=mb: resource.setrlimit(resource.RLIMIT_FSIZE, (mb * 16, mb * 16))
            signal_ok = (0, 1, 2, -signal.SIGXFSZ)
            run(me, base, before=cap, ok_codes=signal_ok)


def archivist(rng, home):
    """File names and folders nobody plans for."""
    me = "archivist"
    names = ["with space.png", "ünïcödé-月.png", "new\nline.png", "-dash.png", "--out.png", "'quote\".png", "a" * 250 + ".png",
             "a" * 300 + ".png", "%s%n.png", "$HOME.png", "no-extension", ".hidden", "trailing.png/", "deep/er/still/x.png",
             "../up.png", "NUL.png", "tab\t.png", "\u202egnp.png", "e\u0301.png"]
    if not WINDOWS:
        names += [os.fsdecode(b"\xff\xfe.png"), "a:b*c?.png", "back\\slash.png"]
    os.makedirs(os.path.join(home, "in"), exist_ok=True)
    for name in rng.sample(names, 7):
        out = os.path.join(home, "in", name)
        arg = rng.choice([["--out", out], [f"--out={out}"]])
        r = render(me, ["generate", "--seed", SEEDS[1], "--size", "160x90", *arg], out, (160, 90))
        if r.code == 0 and name.startswith("-"):
            render(me, ["generate", "--seed", SEEDS[1], "--size", "160x90", f"--out={name}"], os.path.join(home, name), (160, 90), cwd=home)
    # A folder where a file should be, a file where a folder should be.
    folder, file = os.path.join(home, "folder"), os.path.join(home, "file")
    os.makedirs(folder, exist_ok=True)
    with open(file, "w") as f:
        f.write("mine")
    for cmd, extra in (("generate", ["--size", "160x90"]), ("gif", ["--size", "160x90"]), ("contact-sheet", ["--count", "1", "--tile", "160x90"])):
        for bad in (folder, os.path.join(file, "x.png"), ""):
            r = run(me, [cmd, *extra, "--out", bad])
            if r.code == 0:
                problem(me, f"wrote to {bad!r}", [cmd, "--out", bad], r.out)
    run(me, ["package", "--seed", SEEDS[0], "--size", "160x90", "--out", file], ok_codes=(1, 2))
    with open(file) as f:
        if f.read() != "mine":
            problem(me, "overwrote a file with a package", ["package", "--out", file], "")
    # Recipe next to a picture, in a folder that isn't there yet.
    out, rec = os.path.join(home, "a", "x.png"), os.path.join(home, "b", "c", "x.json")
    r = render(me, ["generate", "--seed", SEEDS[1], "--size", "160x90", "--out", out, "--recipe-out", rec], out)
    if r.code != 0:
        problem(me, "makes a folder for --out but not for --recipe-out", ["--recipe-out", rec], r.err)
    # Read only.
    if not WINDOWS and hasattr(os, "geteuid") and os.geteuid() != 0:
        ro = os.path.join(home, "ro")
        os.makedirs(ro, exist_ok=True)
        os.chmod(ro, stat.S_IRUSR | stat.S_IXUSR)
        r = run(me, ["generate", "--seed", SEEDS[0], "--size", "160x90", "--out", os.path.join(ro, "x.png")])
        if r.code == 0:
            problem(me, "wrote into a read-only folder", ["--out", ro], r.out)
        os.chmod(ro, stat.S_IRWXU)
    # A picture of theirs is at the output path when the command is wrong.
    for cmd in (["gif", "--loop-s", "7", "--size", "160x90"], ["gif", "--activity", "nope"], ["generate", "--activity", "nope"],
                ["generate", "--package", "nowhere"], ["gif", "--package", "nowhere"], ["gif", "--recipe", "nowhere"],
                ["contact-sheet", "--look", "nope"]):
        keep = os.path.join(home, "holiday.gif")
        with open(keep, "wb") as f:
            f.write(b"my holiday")
        render(me, [*cmd, "--out", keep], keep)


def extremist(rng, home):
    """Sizes and numbers at the ends of the scale."""
    me = "extremist"
    tiny = rng.choice(["1x1", "2x1", "16x9", "1x400", "400x1", "159x90", "160x89"])
    out = os.path.join(home, "tiny.png")
    if render(me, ["generate", "--size", tiny, "--out", out], out).code != 1:
        problem(me, "made a picture under its own minimum", ["--size", tiny], "")
    sizes = ["160x90", "161x91", "160x1500", "3000x90", "171x1001", "1999x97", "160x160", "1001x999"]
    for s in rng.sample(sizes, 3):
        w, h = map(int, s.split("x"))
        out = os.path.join(home, f"{s}.png")
        seed = rng.choice([0, 1, 2**63, 2**64 - 1, rng.randrange(2**64)])
        args = ["generate", "--seed", str(seed), "--size", s, "--out", out, "--letters", rng.choice(IDS["letters"]),
                "--zoom", rng.choice(["close", "wide", "vast"]), "--look", rng.choice(["line", "dither", "engraved"])]
        t = rng.choice([None, 0, 1, 5999, 6000, 2**32, 2**53])
        if t is not None:
            args += ["--time-ms", str(t)]
        r = render(me, args, out, (w, h))
        if r.code == 1 and "no light variant" not in r.err and "no dark variant" not in r.err:
            problem(me, "turned down a size it accepts", args, r.err)
        pkg = os.path.join(home, f"pkg-{s}")
        r = run(me, ["package", "--seed", str(seed), "--size", s, "--out", pkg])
        if r.code == 0:
            again = os.path.join(home, f"{s}-pkg.png")
            render(me, ["generate", "--package", pkg, "--out", again], again, (w, h))
            g = os.path.join(home, f"{s}.gif")
            render(me, ["gif", "--package", pkg, "--smoothness", "battery-saver", "--out", g], g, (w, h), gif_size)
    out = os.path.join(home, "sheet.png")
    render(me, ["contact-sheet", "--count", "3", "--tile", rng.choice(["160x90", "165x300", "300x95"]), "--columns",
                rng.choice(["0", "1", "3", "4294967295"]), "--from", rng.choice(["0", str(2**64 - 4)]), "--out", out], out)
    r = render(me, ["contact-sheet", "--count", "1", "--tile", "160x90", "--from", str(2**64 - 1), "--out", out], out)
    if r.code != 0:
        problem(me, "the last seed can't be on a sheet", ["--from", str(2**64 - 1), "--count", "1"], r.err)
    for bad in (["--count", "0"], ["--count", "10001"], ["--count", "10000", "--tile", "4000x4000"], ["--count", "2", "--from", str(2**64 - 1)]):
        if run(me, ["contact-sheet", *bad, "--out", out]).code == 0:
            problem(me, "made an impossible sheet", bad, "")


def mutate_json(rng, value):
    """One change somewhere inside a JSON value."""
    spots = []

    def walk(v, path):
        spots.append(path)
        if isinstance(v, dict):
            for k in v:
                walk(v[k], [*path, k])
        elif isinstance(v, list):
            for i in range(min(len(v), 40)):
                walk(v[i], [*path, i])

    walk(value, [])
    path = rng.choice(spots[1:] or spots)
    if not path:
        return value
    at = value
    for k in path[:-1]:
        at = at[k]
    k = path[-1]
    old = at[k]
    odd = [None, 0, 1, -1, 2**31 - 1, 2**32 - 1, 2**32, 2**63, 2**64 - 1, 1e308, -0.5, "", "x", "\u0000", [], {}, True]
    if isinstance(old, bool):
        at[k] = not old
    elif isinstance(old, int):
        at[k] = rng.choice([0, 1, 2, old + 1, max(old - 1, 0), old * 2, 255, 256, 65535, 65536, 2**31 - 1, 2**32 - 1, 2**53, 2**64 - 1, -1])
    elif isinstance(old, str) and rng.random() < 0.7:
        at[k] = rng.choice([*IDS["activity"], *IDS["archetype"], *IDS["weather"], "", "none", "dawn", "night", "day"])
    elif isinstance(old, list) and old and rng.random() < 0.7:
        at[k] = rng.choice([old * 3, old[:1], old[::-1], []])
    elif rng.random() < 0.3:
        del at[k]
    else:
        at[k] = rng.choice(odd)
    return value


def tinkerer(rng, home):
    """Edits recipes and saved scenes by hand, and loses bits of them."""
    me = "tinkerer"
    size, wh = pick_size(rng)
    rec, out = os.path.join(home, "r.json"), os.path.join(home, "r.png")
    args = ["generate", "--seed", str(rng.randrange(2**32)), "--size", size, "--out", out, "--recipe-out", rec]
    if rng.random() < 0.4:
        args += ["--activity", rng.choice([a for a in IDS["activity"] if "journey" in a or a in ("hike_ridge", "ski_tour", "sledding", "forest_walk", "desert_trek")])]
    if render(me, args, out, wh).code != 0:
        return
    with open(rec, encoding="utf-8") as f:
        recipe = json.load(f)
    for i in range(6):
        r = json.loads(json.dumps(recipe))
        for _ in range(rng.randint(1, 3)):
            r = mutate_json(rng, r)
        p = os.path.join(home, f"m{i}.json")
        with open(p, "w", encoding="utf-8") as f:
            json.dump(r, f)
        o = os.path.join(home, f"m{i}.png")
        res = render(me, ["generate", "--recipe", p, "--size", size, "--out", o, "--theme", rng.choice(["dark", "light"])], o, wh)
        if res.code == 101:
            keep(p)
    with open(rec, "rb") as f:
        raw = bytearray(f.read())
    for bad in (raw[: len(raw) // 2], b"", b"\xff\xfe" + bytes(raw), b"[" * 100000, bytes(raw) + b"x"):
        p = os.path.join(home, "bad.json")
        with open(p, "wb") as f:
            f.write(bad)
        run(me, ["generate", "--recipe", p, "--size", size, "--out", out], ok_codes=(1, 2))
    pkg = os.path.join(home, "pkg")
    a = ["package", "--seed", str(rng.randrange(2**32)), "--size", size, "--out", pkg]
    if "--activity" in args:
        a += ["--activity", args[args.index("--activity") + 1]]
    if run(me, a).code != 0:
        return
    files = sorted(os.listdir(pkg))
    for i in range(8):
        copy = os.path.join(home, f"pkg{i}")
        shutil.copytree(pkg, copy)
        victim = os.path.join(copy, rng.choice([*files, "package.json", "package.json"]))
        how = rng.random()
        if victim.endswith(".json") and how < 0.75:
            with open(victim, encoding="utf-8") as f:
                j = json.load(f)
            for _ in range(rng.randint(1, 2)):
                j = mutate_json(rng, j)
            with open(victim, "w", encoding="utf-8") as f:
                json.dump(j, f)
        elif how < 0.4:
            os.remove(victim)
        else:
            with open(victim, "rb") as f:
                raw = bytearray(f.read())
            if how < 0.7:
                raw = raw[: rng.randrange(len(raw) + 1)]
            else:
                for _ in range(rng.randint(1, 8)):
                    raw[rng.randrange(len(raw))] = rng.randrange(256)
            with open(victim, "wb") as f:
                f.write(raw)
        o, g = os.path.join(home, f"k{i}.png"), os.path.join(home, f"k{i}.gif")
        t = rng.choice(["dark", "light"])
        c1 = render(me, ["generate", "--package", copy, "--theme", t, "--out", o, "--time-ms", str(rng.choice([0, 777, 100000]))], o)
        c2 = render(me, ["gif", "--package", copy, "--theme", t, "--smoothness", "battery-saver", "--out", g], g, None, gif_size)
        if 101 in (c1.code, c2.code) or None in (c1.code, c2.code):
            keep(copy)


def contradictor(rng, home):
    """Gives options that don't go together, or that do nothing."""
    me = "contradictor"
    pkg, out, rec = os.path.join(home, "pkg"), os.path.join(home, "c.png"), os.path.join(home, "c.json")
    run(me, ["package", "--seed", SEEDS[3], "--size", "160x90", "--out", pkg], ok_codes=(0,))
    run(me, ["generate", "--seed", SEEDS[3], "--size", "160x90", "--out", out, "--recipe-out", rec], ok_codes=(0,))
    choices = {"--weather": "rain", "--zoom": "vast", "--palette": "nord", "--letters": "kana", "--look": "dither",
               "--contrast": "high", "--activity": "stroll", "--archetype": "shore", "--seed": "9", "--size": "320x180"}
    flag = rng.choice(sorted(choices))
    for source in (["--package", pkg], ["--recipe", rec]):
        r = render(me, ["generate", *source, flag, choices[flag], "--out", out], out)
        if r.code == 0 and not (source[0] == "--recipe" and flag == "--size"):
            problem(me, f"{flag} is silently ignored with {source[0]}", [*source, flag, choices[flag]], r.out)
    run(me, ["generate", "--seed", "1", "--seed", "2", "--out", out], ok_codes=(2,))
    run(me, ["generate", "--package", pkg, "--recipe", rec, "--out", out], ok_codes=(2,))
    # The same thing twice is the same thing.
    seed, size = str(rng.randrange(2**64)), rng.choice(SMALL)
    two = [os.path.join(home, f"t{i}.png") for i in range(2)]
    codes = [run(me, ["generate", "--seed", seed, "--size", size, "--out", t]).code for t in two]
    if codes[0] != codes[1] or (codes[0] == 0 and digest(two[0]) != digest(two[1])):
        problem(me, "two answers to one question", ["--seed", seed, "--size", size], "")
    # Freezing a scene over another leaves only the new one.
    again = os.path.join(home, "pkg2")
    s2 = str(rng.randrange(2**32))
    if run(me, ["package", "--seed", s2, "--size", "160x90", "--out", again]).code == 0:
        run(me, ["package", "--seed", s2, "--size", "160x90", "--out", pkg], ok_codes=(0,))
        a, b = sorted(os.listdir(pkg)), sorted(os.listdir(again))
        if a != b:
            problem(me, f"a package saved over another keeps its files: {sorted(set(a) - set(b))}", ["package", "--out", pkg], "")


def impatient(rng, home):
    """Presses Ctrl+C, and runs everything at once."""
    me = "impatient"
    out = os.path.join(home, "same.png")
    cmd = [BIN, "generate", "--seed", SEEDS[4], "--size", "320x180", "--out", out]
    many = [subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE) for _ in range(4)]
    for p in many:
        _, err = p.communicate(timeout=TIMEOUT)
        if p.returncode != 0 and not WINDOWS:
            problem(me, "four at once on one file: one failed", cmd[1:], err.decode("utf-8", "replace"))
    try:
        png_size(out)
    except (OSError, ValueError, struct.error, zlib.error) as e:
        if not WINDOWS:
            problem(me, f"four at once on one file: it's damaged ({e})", cmd[1:], "")
    if not WINDOWS:
        g = os.path.join(home, "stop.gif")
        p = subprocess.Popen([BIN, "gif", "--seed", SEEDS[2], "--size", "640x360", "--out", g], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        time.sleep(rng.uniform(0.02, 0.4))
        p.send_signal(rng.choice([signal.SIGINT, signal.SIGTERM]))
        p.communicate(timeout=TIMEOUT)
        if p.returncode not in (0, -signal.SIGINT, -signal.SIGTERM, 130, 143):
            problem(me, f"stopped with exit code {p.returncode}", ["gif"], "")


PEOPLE = [newcomer, picky, plumber, archivist, extremist, tinkerer, contradictor, impatient]
KEPT = None


def keep(path):
    """Keeps a file that crashed it, to look at afterwards."""
    if KEPT:
        name = f"{len(os.listdir(KEPT))}-{os.path.basename(path)}"
        to = os.path.join(KEPT, name)
        shutil.copytree(path, to) if os.path.isdir(path) else shutil.copy(path, to)


def ids_from(flag):
    """What the CLI says it knows, from its own error message."""
    p = subprocess.run([BIN, "generate", "--out", os.devnull, f"--{flag}", "?"], capture_output=True, text=True, timeout=TIMEOUT)
    return [i.strip() for i in p.stderr.strip().rsplit(": ", 1)[1].split(",")]


def seeds_that_work(count):
    """The first seeds the CLI draws without more being said."""
    found = []
    with tempfile.TemporaryDirectory() as tmp:
        for seed in map(str, range(1, 200)):
            cmd = [BIN, "generate", "--seed", seed, "--size", "160x90", "--out", os.path.join(tmp, "x.png")]
            if subprocess.run(cmd, capture_output=True, timeout=TIMEOUT).returncode == 0:
                found.append(seed)
                if len(found) == count:
                    return found
    sys.exit(f"only {len(found)} of the first 200 seeds draw")


def sit_down(person, seed):
    rng = random.Random(f"{person.__name__}-{seed}")
    home = tempfile.mkdtemp(prefix="clairlune-user-")
    try:
        person(rng, home)
    except Exception as e:  # the fake user's own mistake
        problem(person.__name__, f"fake user {seed} fell over: {type(e).__name__}: {e}", [], "")
    finally:
        shutil.rmtree(home, ignore_errors=True)


def main():
    global BIN, KEPT
    ap = argparse.ArgumentParser(description="Fake users for clairlune-cli")
    ap.add_argument("bin")
    ap.add_argument("--seconds", type=float, default=25, help="how long new people keep arriving")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--only", help="just this kind of person")
    ap.add_argument("--jobs", type=int, default=max(2, (os.cpu_count() or 4) // 2))
    ap.add_argument("--keep", help="keep files that crashed it in this folder")
    a = ap.parse_args()
    BIN = os.path.abspath(a.bin)
    KEPT = a.keep
    if KEPT:
        os.makedirs(KEPT, exist_ok=True)
    for f in ("activity", "archetype", "weather", "palette", "letters", "moment"):
        IDS[f] = ids_from(f)
    SEEDS.extend(seeds_that_work(5))
    people = [p for p in PEOPLE if not a.only or p.__name__ == a.only]
    end, n = time.monotonic() + a.seconds, 0
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        waiting = set()
        while time.monotonic() < end:
            while len(waiting) < a.jobs * 2:
                waiting.add(pool.submit(sit_down, people[n % len(people)], a.seed + n // len(people)))
                n += 1
            done, waiting = concurrent.futures.wait(waiting, 0.5, concurrent.futures.FIRST_COMPLETED)
    groups = {}
    for user, what, cmd, out in PROBLEMS:
        where = re.search(r"crashed at ([^ ]+)", out)
        key = (user, re.sub(r"\d{3,}", "N", what) if not where else f"crashed at {where.group(1)}")
        groups.setdefault(key, []).append((what, cmd, out))
    print(f"{n} fake users, {RUNS[0]} commands, {len(PROBLEMS)} problems of {len(groups)} kinds")
    for (user, what), seen in sorted(groups.items(), key=lambda g: -len(g[1])):
        _, cmd, out = min(seen, key=lambda s: len(s[1]))
        print(f"\n[{user}] {what}  (x{len(seen)})\n  {cmd}\n  " + out[-300:].replace("\n", "\n  "))
    return 1 if PROBLEMS else 0


if __name__ == "__main__":
    sys.exit(main())
