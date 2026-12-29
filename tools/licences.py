#!/usr/bin/env python3
"""Writes the licence texts that go with the program for macOS and Windows to target/licences.txt.

It holds the crates in the program, the C code inside them and the standard library of the compiler
that `rustc` starts. It stops, without a file, when a crate has

- a licence that is not in ALLOWED, or none;
- no text of a licence it may be used under;
- C code or a compiled library, and no notices/<crate>.txt that says what that is.

    python3 -B tools/licences.py
    python3 -B tools/licences.py --self-test
"""
import hashlib
import json
import re
import subprocess
import sys
import tempfile
from html.parser import HTMLParser
from pathlib import Path

TARGETS = [
    "aarch64-apple-darwin", "x86_64-apple-darwin",
    "aarch64-pc-windows-msvc", "x86_64-pc-windows-msvc",
]
# Licences that fit a program under MIT, each with words that only its full text has.
# The coordinator decides about a new one.
ALLOWED = {
    "Apache-2.0": r"apache license,? version 2\.0, january 2004",
    "BSD-2-Clause": r"redistribution and use in source and binary forms",
    "BSD-3-Clause": r"redistribution and use in source and binary forms.*neither the names? ",
    "CDLA-Permissive-2.0": r"community data license agreement",
    "ISC": r"permission to use, copy, modify, and(/or)? distribute this software",
    "MIT": r"permission is hereby granted, free of charge.*the above copyright notice and this permission notice",
    "Unicode-3.0": r"unicode license v3",
    "Zlib": r"altered source versions must be plainly marked",
}
# Parts of the standard library for other systems; nothing of them is in the program.
OTHER_SYSTEMS = {
    "fortanix-sgx-abi": "Intel SGX", "r-efi": "UEFI", "r-efi-alloc": "UEFI", "vex-sdk": "VEX V5",
}
TEXT_NAME = re.compile(r"(un)?licen[cs]e|copying|copyright|notice", re.I)
NOT_TEXT = {".rs", ".c", ".h", ".go", ".py", ".sh", ".js", ".json", ".toml", ".yml", ".yaml"}
FOREIGN = {
    ".c", ".cc", ".cpp", ".cxx", ".m", ".mm", ".s", ".asm",
    ".a", ".lib", ".o", ".obj", ".so", ".dylib", ".dll", ".wasm",
}
LINE = "=" * 80


class Unfit(Exception):
    pass


def fits(expression, usable):
    """Whether an SPDX expression can be met with the licences in `usable`."""
    # Old crates write MIT/Apache-2.0. A licence with an exception counts as another licence.
    text = re.sub(r"\s+WITH\s+", "+WITH+", expression.replace("/", " OR "))
    tokens = re.findall(r"[()]|[^\s()]+", text)

    def either():
        value = both()
        while tokens and tokens[0] == "OR":
            tokens.pop(0)
            value = both() or value
        return value

    def both():
        value = one()
        while tokens and tokens[0] == "AND":
            tokens.pop(0)
            value = one() and value
        return value

    def one():
        token = tokens.pop(0) if tokens else ""
        if token == "(":
            value = either()
            if not tokens or tokens.pop(0) != ")":
                raise Unfit(f"cannot read the licence {expression!r}")
            return value
        if token in ("", ")", "AND", "OR"):
            raise Unfit(f"cannot read the licence {expression!r}")
        return token in usable

    value = either()
    if tokens:
        raise Unfit(f"cannot read the licence {expression!r}")
    return value


def check(expression, texts):
    if not expression:
        raise Unfit("names no licence")
    if not fits(expression, ALLOWED):
        raise Unfit(f"licence {expression} is not in the allowed list")
    words = [re.sub(r"\s+", " ", text).lower() for text in texts]
    found = {name for name, mark in ALLOWED.items() if any(re.search(mark, text) for text in words)}
    if not fits(expression, found):
        raise Unfit(f"licence {expression}, but texts only for: {', '.join(sorted(found)) or 'none'}")


def clean(text):
    text = re.sub(r"[ \t\r\f]+$", "", text.replace("\r\n", "\n"), flags=re.M)
    return re.sub(r"\n{3,}", "\n\n", text).strip("\n")


def crate_texts(package, notices):
    """The licence files of a crate as (name, text), checked against its licence."""
    folder = Path(package["manifest_path"]).parent
    files = sorted((path.relative_to(folder).as_posix(), path) for path in folder.rglob("*") if path.is_file())
    named = package.get("license_file")
    texts = [
        (name, clean(path.read_text(encoding="utf-8"))) for name, path in files
        if name == named or TEXT_NAME.match(path.name) and path.suffix.lower() not in NOT_TEXT
    ]
    check(package.get("license"), [text for _, text in texts])
    foreign = [name for name, path in files if path.suffix.lower() in FOREIGN]
    if foreign and not (notices / f"{package['name']}.txt").is_file():
        raise Unfit(f"has code that is not Rust ({foreign[0]}), but no notices/{package['name']}.txt")
    return texts


class PlainText(HTMLParser):
    def __init__(self):
        super().__init__()
        self.parts = []

    def handle_data(self, data):
        self.parts.append(data)


def plain(page):
    parser = PlainText()
    parser.feed(page)
    parser.close()
    return clean("".join(parser.parts))


def standard_library(folder):
    """The licences of the standard library, from the page that comes with the compiler."""
    page = (folder / "COPYRIGHT-library.html").read_text(encoding="utf-8")
    start, middle = '<h2 id="in-tree-files">', '<h2 id="out-of-tree-dependencies">'
    if page.count(start) != 1 or page.count(middle) != 1:
        raise Unfit("its page of licences has a new form")
    own, others = page[page.index(start):].split(middle)
    licence = re.compile(r"<b>License:</b>\s*([^<]+?)\s*</p>")

    # The page names the licences of Rust's own files. Their texts lie beside it.
    names = sorted({name for line in licence.findall(own) for name in ALLOWED if name in line})
    texts = [clean((folder / "licenses" / f"{name}.txt").read_text(encoding="utf-8")) for name in names]
    for line in licence.findall(own) or [""]:
        check(line, texts)
    parts = [plain(own)] + [f"{name}\n\n{text}" for name, text in zip(names, texts)]

    crates = others.split("<h3>")[1:]
    if not crates:
        raise Unfit("its page of licences has a new form")
    for crate in crates:
        text = plain(crate)
        title = re.match(r"\W*(\S+)-\d", text)
        if title and title[1] in OTHER_SYSTEMS:
            continue
        try:
            check(" AND ".join(f"({line})" for line in licence.findall(crate)), [text])
        except Unfit as problem:
            raise Unfit(f"{text.splitlines()[0]}: {problem}") from None
        parts.append(text)
    return parts


def run(root, *command):
    return subprocess.run(
        command, cwd=root, check=True, stdout=subprocess.PIPE, encoding="utf-8",
    ).stdout


def packages(root):
    """The crates in the program. Those that only help to build it are not in it."""
    known = json.loads(run(root, "cargo", "metadata", "--locked", "--format-version", "1"))
    by_name = {(package["name"], package["version"]): package for package in known["packages"]}
    targets = [word for target in TARGETS for word in ("--target", target)]
    # With macros: what they write into the program may hold parts of them.
    tree = run(root, "cargo", "tree", "--locked", "-e", "normal", "--prefix", "none", "-f", "{p}", *targets)
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    found = [by_name[name, version.removeprefix("v")] for name, version in sorted(used)]
    own = known["resolve"]["root"]
    return [package for package in found if package["id"] != own]


def write(root):
    goal = root / "target" / "licences.txt"
    goal.unlink(missing_ok=True)
    problems, crates, texts = [], [], {}
    for package in packages(root):
        title = f"{package['name']} {package['version']}"
        try:
            for name, text in crate_texts(package, root / "notices"):
                texts.setdefault(text, []).append(f"{title}: {name}")
            crates.append(f"{title} ({package['license']})")
        except (Unfit, UnicodeDecodeError) as problem:
            problems.append(f"{title}: {problem}")
    compiler = run(root, "rustc", "--version").strip()
    library = []
    try:
        library = standard_library(Path(run(root, "rustc", "--print", "sysroot").strip()) / "share/doc/rust")
    except (Unfit, OSError) as problem:
        problems.append(f"standard library of {compiler}: {problem}")
    if problems:
        sys.exit("\n".join(problems))

    parts = [
        "BookWeave contains the software listed here. Each part stays under its own licence.\n\n"
        + "\n".join(crates) + f"\nThe Rust standard library ({compiler})"
    ]
    parts += [clean(path.read_text(encoding="utf-8")) for path in sorted((root / "notices").glob("*.txt"))]
    parts += ["\n".join(names) + "\n\n" + text for text, names in texts.items()]
    parts += ["The Rust standard library\n\n" + library[0]] + library[1:]
    data = (f"\n\n{LINE}\n".join(parts) + "\n").encode()
    goal.parent.mkdir(exist_ok=True)
    goal.write_bytes(data)
    digest = hashlib.sha256(data).hexdigest()[:16]
    print(f"target/licences.txt: {len(crates)} crates, {len(data) // 1024} KB, sha256 {digest}")


def self_test():
    mit = "Permission is hereby granted, free of charge\nThe above copyright notice\n and this permission notice"
    wrong = []

    def expect(want, action):
        try:
            action()
            got = "fits"
        except Unfit as problem:
            got = str(problem)
        if want not in got:
            wrong.append(f"{want!r} expected, got {got!r}")

    for expression, want in {
        "MIT": "fits", "GPL-3.0-only OR MIT": "fits", "Apache-2.0/MIT": "fits", "(MIT)": "fits",
        "MIT AND GPL-3.0-only": "not in the allowed list", "LGPL-2.1-or-later": "not in the allowed list",
        "MIT AND (GPL-2.0-only OR MPL-2.0)": "not in the allowed list",
        "GPL-2.0-only OR MIT AND MPL-2.0": "not in the allowed list",
        "GPL-2.0-only WITH Classpath-exception-2.0": "not in the allowed list",
        "Apache-2.0": "texts only for: MIT", "MIT AND BSD-3-Clause": "texts only for: MIT",
        "": "names no licence", "MIT OR": "cannot read", "(MIT": "cannot read", "MIT MIT": "cannot read",
    }.items():
        expect(want, lambda: check(expression, [mit]))
    expect("texts only for: none", lambda: check("MIT", ["MIT"]))

    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        crate, notices = root / "crate", root / "notices"
        (crate / "src").mkdir(parents=True)
        notices.mkdir()
        package = {"name": "some", "license": "MIT", "manifest_path": str(crate / "Cargo.toml")}
        (crate / "src" / "license.rs").write_text(mit, encoding="utf-8")
        expect("texts only for: none", lambda: crate_texts(package, notices))
        (crate / "LICENSE-MIT").write_text(mit, encoding="utf-8")
        expect("fits", lambda: crate_texts(package, notices))
        (crate / "src" / "fast.S").write_text("", encoding="utf-8")
        expect("not Rust (src/fast.S)", lambda: crate_texts(package, notices))
        (notices / "some.txt").write_text("What it is", encoding="utf-8")
        expect("fits", lambda: crate_texts(package, notices))
    if wrong:
        sys.exit("self-test failed:\n" + "\n".join(wrong))
    print("self-test passed")


if __name__ == "__main__":
    self_test() if "--self-test" in sys.argv[1:] else write(Path(__file__).resolve().parent.parent)
