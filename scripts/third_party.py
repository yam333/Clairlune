#!/usr/bin/env python3
"""Collects the licence texts of everything built into a download.

Most of the libraries Clairlune is built from ask for their copyright notice
and licence to go wherever the program goes. This writes them all into one
text file, for exactly the libraries `cargo tree` says end up in that build,
followed by the licences of the bundled typefaces.

    python scripts/third_party.py --target x86_64-pc-windows-msvc
    python scripts/third_party.py --package clairlune-web \\
        --target wasm32-unknown-unknown --out site/licenses.txt
    python scripts/third_party.py --check     every build we publish (CI)

The Release workflow puts the file in the installers, the DMGs and the
portable zip, and the Pages workflow puts one on the website. A library with
a licence that isn't known here, or without its text, is an error.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "licenses" / "THIRD-PARTY-LICENSES.txt"

# Every build we publish.
BUILDS = [
    ("clairlune", "x86_64-pc-windows-msvc"),
    ("clairlune", "aarch64-apple-darwin"),
    ("clairlune", "x86_64-apple-darwin"),
    ("clairlune-web", "wasm32-unknown-unknown"),
]

# Where a library offers a choice, the first of these it offers is used.
# The words tell a file's text apart, whatever the file is called.
LICENSES = {
    "MIT": "Permission is hereby granted, free of charge",
    "Apache-2.0": "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION",
    "Zlib": "This software is provided 'as-is'",
    "ISC": "Permission to use, copy, modify, and/or distribute this software",
    "BSD-2-Clause": "Redistribution and use in source and binary forms",
    "BSD-3-Clause": "Redistribution and use in source and binary forms",
    "0BSD": "Permission to use, copy, modify, and/or distribute this software",
    "BSL-1.0": "Boost Software License - Version 1.0",
    "Unicode-3.0": "UNICODE LICENSE V3",
}
FILES = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense)", re.I)

MIT = """MIT License

{copyright}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""


def cargo(*args: str) -> str:
    return subprocess.run(
        ["cargo", *args], cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8"
    ).stdout


def libraries(package: str, target: str, known: dict) -> list[dict]:
    """What `cargo tree` links into the build, without our own crates."""
    tree = cargo(
        "tree", "--locked", "-p", package, "--target", target,
        "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}",
    )  # fmt: skip
    found = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    out = [known[name, version.lstrip("v")] for name, version in sorted(found)]
    return [p for p in out if p["source"]]


def choose(expression: str) -> list[str]:
    """The licences to follow: one of each OR, all of each AND."""
    expression = expression.replace("/", " OR ")
    chosen = []
    for part in re.split(r"\s+AND\s+(?![^(]*\))", expression):
        offered = [
            re.sub(r"\s+WITH\s+\S+", "", o).strip()
            for o in re.split(r"\s+OR\s+", part.strip().strip("()"))
        ]
        pick = next((k for k in LICENSES if k in offered), None)
        if not pick:
            raise ValueError(f"no licence we know in {expression!r}")
        if pick not in chosen:
            chosen.append(pick)
    return chosen


def texts_of(p: dict, known: dict) -> tuple[list[tuple[str, str]], list[str]]:
    """The licence texts a library comes with, and any notice of its own."""
    folder = Path(p["manifest_path"]).parent
    files = [f for f in folder.rglob("*") if f.is_file() and FILES.search(f.name)]
    files = [f for f in files if f.suffix.lower() not in (".rs", ".html", ".json", ".toml")]
    # The library's own files first, then what it keeps in folders.
    files.sort(key=lambda f: (len(f.relative_to(folder).parts), f.name.lower()))
    read = [(f, f.read_text(encoding="utf-8", errors="replace").strip()) for f in files]
    out = []
    for name in choose(p["license"] or ""):
        words = LICENSES[name]
        text = next((t for _, t in read if words in " ".join(t.split())), None)
        if text is None and name == "MIT":
            # Says MIT without a copy of it: the standard text and its authors.
            by = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in p["authors"])
            text = MIT.format(copyright=f"Copyright (c) {by or 'the ' + p['name'] + ' authors'}")
        elif text is None and name == "Apache-2.0":
            text = (ROOT / "LICENSE-APACHE").read_text(encoding="utf-8").strip()
        elif text is None and name == "BSL-1.0":
            # clipboard-win has no copy: the same text, from its sister library.
            other = next((o for o in known.values() if o["name"] == "error-code"), None)
            if other and other is not p:
                text = texts_of(other, {})[0][0][1]
        if text is None:
            raise ValueError(f"no text of {name} in {p['name']} {p['version']}")
        out.append((name, text))
    notices = [t for f, t in read if f.name.lower().startswith("notice") and t]
    return out, notices


def typefaces(package: str) -> list[tuple[str, str]]:
    fonts = [
        ("JetBrains Mono", "crates/render/assets/fonts/OFL.txt"),
        ("Clairlune Kana (M PLUS 1 Code)", "crates/render/assets/fonts/ClairluneKana-OFL.txt"),
        ("Instrument Serif", "crates/app/assets/fonts/InstrumentSerif-OFL.txt"),
        (
            "Clairlune Sans (cut down from IBM Plex Sans)"
            if package == "clairlune-web"
            else "IBM Plex Sans",
            "crates/app/assets/fonts/OFL.txt",
        ),
    ]
    return [(n, (ROOT / f).read_text(encoding="utf-8").strip()) for n, f in fonts]


def document(package: str, target: str, known: dict) -> tuple[str, int]:
    libs = libraries(package, target, known)
    # The same text is printed once, under everything that uses it.
    groups: dict[str, tuple[str, str, list[str]]] = {}
    notices = []
    for p in libs:
        texts, own = texts_of(p, known)
        title = f"{p['name']} {p['version']}"
        for name, text in texts:
            key = " ".join(text.split())
            groups.setdefault(key, (name, text, []))[2].append(title)
        notices += [(title, n) for n in own]
    rust = MIT.format(copyright="Copyright (c) The Rust Project Contributors")
    groups[rust] = ("MIT", rust, ["The Rust standard library"])

    line = "=" * 78
    where = "the website" if package == "clairlune-web" else "the app"
    out = [
        "Third-party licences",
        "",
        f"The libraries and typefaces built into {where}, with their licences.",
        "Clairlune's own licences are in LICENSE-MIT, LICENSE-APACHE and NOTICE:",
        "https://github.com/yam333/Clairlune",
        "",
        "Libraries",
        "",
        *(f"  {p['name']} {p['version']}  ({p['license']})" for p in libs),
    ]
    order = list(LICENSES)
    for name, text, users in sorted(groups.values(), key=lambda g: (order.index(g[0]), g[2])):
        out += ["", line, f"{name}, for:", *(f"  {u}" for u in users), line, "", text]
    for title, text in notices:
        out += ["", line, f"Notice of {title}", line, "", text]
    for title, text in typefaces(package):
        out += ["", line, f"Typeface: {title}", line, "", text]
    text = "\n".join(l.rstrip() for l in "\n".join(out).splitlines()) + "\n"
    return text, len(libs)


def check_notices() -> list[str]:
    """Each published crate carries a copy of NOTICE and the licences."""
    wrong = []
    for name in ("NOTICE", "LICENSE-MIT", "LICENSE-APACHE"):
        ours = (ROOT / name).read_text(encoding="utf-8")
        for copy in sorted(ROOT.glob(f"crates/*/{name}")):
            if copy.read_text(encoding="utf-8") != ours:
                wrong.append(f"{copy.relative_to(ROOT).as_posix()} differs from {name}")
    return wrong


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--package", default="clairlune")
    ap.add_argument("--target")
    ap.add_argument("--out", type=Path, default=OUT)
    ap.add_argument("--check", action="store_true", help="every build, without writing")
    args = ap.parse_args()
    if not args.check and not args.target:
        ap.error("--target is needed (or --check)")

    meta = json.loads(cargo("metadata", "--locked", "--format-version", "1"))
    known = {(p["name"], p["version"]): p for p in meta["packages"]}
    try:
        if args.check:
            for package, target in BUILDS:
                text, n = document(package, target, known)
                print(f"{package} for {target}: {n} libraries, {len(text) // 1024} KB")
            wrong = check_notices()
            print("\n".join(wrong) or "the crates' copies of NOTICE and the licences match")
            return 1 if wrong else 0
        text, n = document(args.package, args.target, known)
    except ValueError as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(text, encoding="utf-8", newline="\n")
    print(f"wrote {args.out}: {n} libraries, {len(text) // 1024} KB")
    return 0


if __name__ == "__main__":
    sys.exit(main())
