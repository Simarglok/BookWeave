#!/usr/bin/env python3
"""Writes the licence texts that go with the program for macOS and Windows to target/licences.txt.

It holds the crates in the program, the C code inside them and the standard library of the compiler
that `rustc` starts. It stops, without a file, when a crate has

- a licence that is not in ALLOWED, or none;
- no text of a licence it may be used under, and is not in TEXT_IN_NOTICE;
- C code or a compiled library, and no notices/<crate>.txt that says what that is.

The compiler needs notices/rust-<version>.txt with what its own page of licences leaves out: the two
files named in the present one, from the source of that version. notices/ported-<name>.txt is for code
copied into BookWeave, notices/font-<name>.txt for a font in it: a .ttf file in src/ without one stops
the step. So does any other notice, so none outlives its crate.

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
# One crate in one version each, and why: under a licence that BookWeave does not take in general.
# The coordinator decided about each. MPL-2.0 holds for the files of the crate alone; it asks for its
# text and the address of the source, both in notices/<crate>.txt and target/licences.txt.
ONLY_HERE = {("option-ext", "0.2.0"): {"MPL-2.0": r"mozilla public license,? version 2\.0"}}
# Parts of the standard library for other systems; nothing of them is in the program.
OTHER_SYSTEMS = {
    "fortanix-sgx-abi": "Intel SGX", "r-efi": "UEFI", "r-efi-alloc": "UEFI", "vex-sdk": "VEX V5",
}
# Crates that only help to build, with C code that does not get into the program.
BUILD_ONLY = {"cc": "a probe of the compiler", "vcpkg": "test data"}
# Crates whose packages have no licence text, and the notice that has it. They still have to name that
# licence themselves. The coordinator decides about a new one.
TEXT_IN_NOTICE = dict.fromkeys([
    "block2", "dispatch2", "objc2", "objc2-app-kit", "objc2-core-foundation", "objc2-core-graphics",
    "objc2-encode", "objc2-exception-helper", "objc2-foundation", "objc2-user-notifications",
    "objc2-web-kit",
], "objc2") | dict.fromkeys([
    "webview2-com", "webview2-com-macros", "webview2-com-sys",
], "webview2-com-sys") | {"dunce": "dunce"}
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


def check(expression, texts, more=None):
    allowed = ALLOWED | (more or {})
    if not expression:
        raise Unfit("names no licence")
    if not fits(expression, allowed):
        raise Unfit(f"licence {expression} is not in the allowed list")
    words = [re.sub(r"\s+", " ", text).lower() for text in texts]
    found = {name for name, mark in allowed.items() if any(re.search(mark, text) for text in words)}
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
        if name == named or TEXT_NAME.search(path.name) and path.suffix.lower() not in NOT_TEXT
    ]
    known = [text for _, text in texts]
    if notice := TEXT_IN_NOTICE.get(package["name"]):
        # A text of another licence does not help.
        if any(re.search(mark, re.sub(r"\s+", " ", text).lower()) for _, text in texts for mark in ALLOWED.values()):
            raise Unfit(f"has a licence text of its own now ({texts[0][0]}): take it out of TEXT_IN_NOTICE")
        path = notices / f"{notice}.txt"
        if not path.is_file():
            raise Unfit(f"no notices/{notice}.txt with its licence text")
        # Printed with the notices.
        known = [path.read_text(encoding="utf-8")]
    more = ONLY_HERE.get((package["name"], package.get("version")))
    if more and not (notices / f"{package['name']}.txt").is_file():
        raise Unfit(f"no notices/{package['name']}.txt with the address of its source")
    check(package.get("license"), known, more)
    check_foreign(package, notices)
    return texts


def check_foreign(package, notices):
    folder = Path(package["manifest_path"]).parent
    foreign = sorted(
        path.relative_to(folder).as_posix() for path in folder.rglob("*")
        if path.suffix.lower() in FOREIGN and path.is_file()
        # Cargo builds the examples of a crate only for its authors.
        and path.relative_to(folder).parts[0] != "examples"
    )
    if foreign and not (notices / f"{package['name']}.txt").is_file():
        raise Unfit(f"has code that is not Rust ({foreign[0]}), but no notices/{package['name']}.txt")


def unfit_fonts(sources, notices):
    """Fonts in the program without the text of their licence, the only one that is taken for fonts."""
    problems = []
    for path in sorted(sources.rglob("*.ttf")):
        notice = notices / f"font-{path.stem}.txt"
        text = notice.read_text(encoding="utf-8") if notice.is_file() else ""
        if not re.search(r"copyright .*sil open font license version 1\.1", re.sub(r"\s+", " ", text).lower()):
            problems.append(f"the font {path.name}: no notices/{notice.name} with its copyright and the OFL 1.1")
    return problems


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
    """The crates in the program, and those that only help to build it."""
    known = json.loads(run(root, "cargo", "metadata", "--locked", "--format-version", "1"))
    by_name = {(package["name"], package["version"]): package for package in known["packages"]}
    targets = [word for target in TARGETS for word in ("--target", target)]

    def used(edges):
        tree = run(root, "cargo", "tree", "--locked", "-e", edges, "--prefix", "none", "-f", "{p}", *targets)
        return {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}

    def named(names):
        found = [by_name[name, version.removeprefix("v")] for name, version in sorted(names)]
        return [package for package in found if package["id"] != known["resolve"]["root"]]

    # With macros: what they write into the program may hold parts of them.
    inside = used("normal")
    return named(inside), named(used("normal,build") - inside)


def write(root):
    goal = root / "target" / "licences.txt"
    goal.unlink(missing_ok=True)
    problems, crates, texts = [], [], {}
    notices = root / "notices"
    inside, helpers = packages(root)
    for package in inside:
        title = f"{package['name']} {package['version']}"
        try:
            for name, text in crate_texts(package, notices):
                texts.setdefault(text, []).append(f"{title}: {name}")
            crates.append(f"{title} ({package['license']})")
        except (Unfit, UnicodeDecodeError) as problem:
            problems.append(f"{title}: {problem}")
    for package in helpers:
        try:
            if package["name"] not in BUILD_ONLY:
                check_foreign(package, notices)
        except Unfit as problem:
            problems.append(f"{package['name']} {package['version']}, used to build: {problem}")
    compiler = run(root, "rustc", "--version").strip()
    rust = f"rust-{compiler.split()[1]}"
    if not (notices / f"{rust}.txt").is_file():
        problems.append(f"standard library of {compiler}: no notices/{rust}.txt")
    known = {rust} | {package["name"] for package in inside + helpers}
    known |= {f"font-{path.stem}" for path in (root / "src").rglob("*.ttf")}
    for name in sorted(TEXT_IN_NOTICE.keys() - {package["name"] for package in inside}):
        problems.append(f"{name} in TEXT_IN_NOTICE belongs to nothing in the program")
    for path in sorted(notices.glob("*.txt")):
        if path.stem not in known and not path.stem.startswith("ported-"):
            problems.append(f"notices/{path.name} belongs to nothing in the program")
    problems += unfit_fonts(root / "src", notices)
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
    parts += [clean(path.read_text(encoding="utf-8")) for path in sorted(notices.glob("*.txt"))]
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

        alone = root / "alone"
        alone.mkdir()
        (alone / "LICENSE").write_text("Mozilla Public License Version 2.0", encoding="utf-8")
        mpl = {"name": "option-ext", "version": "0.2.0", "license": "MPL-2.0",
               "manifest_path": str(alone / "Cargo.toml")}
        expect("address of its source", lambda: crate_texts(mpl, notices))
        (notices / "option-ext.txt").write_text("Where it is", encoding="utf-8")
        expect("fits", lambda: crate_texts(mpl, notices))
        expect("not in the allowed list", lambda: crate_texts({**mpl, "version": "0.3.0"}, notices))
        expect("not in the allowed list", lambda: crate_texts({**mpl, "name": "other"}, notices))

        (crate / "src" / "some.ttf").write_text("", encoding="utf-8")
        for text, want in {"Copyright X, MIT": 1, "Copyright X\nSIL OPEN FONT LICENSE Version 1.1": 0}.items():
            (notices / "font-some.txt").write_text(text, encoding="utf-8")
            if len(unfit_fonts(crate / "src", notices)) != want:
                wrong.append(f"a font with the notice {text!r}")

        bare = root / "bare"
        bare.mkdir()
        listed = {"name": "objc2-app-kit", "license": "Zlib OR MIT", "manifest_path": str(bare / "Cargo.toml")}
        expect("no notices/objc2.txt", lambda: crate_texts(listed, notices))
        (notices / "objc2.txt").write_text(mit, encoding="utf-8")
        expect("fits", lambda: crate_texts(listed, notices))
        expect("texts only for: none", lambda: crate_texts({**listed, "name": "objc2-other"}, notices))
        expect("texts only for: MIT", lambda: crate_texts({**listed, "license": "Zlib"}, notices))
        expect("not in the allowed list", lambda: crate_texts({**listed, "license": "GPL-3.0-only"}, notices))
        expect("names no licence", lambda: crate_texts({**listed, "license": None}, notices))
        (bare / "LICENSE").write_text(mit, encoding="utf-8")
        expect("take it out of TEXT_IN_NOTICE", lambda: crate_texts(listed, notices))
    if wrong:
        sys.exit("self-test failed:\n" + "\n".join(wrong))
    print("self-test passed")


if __name__ == "__main__":
    self_test() if "--self-test" in sys.argv[1:] else write(Path(__file__).resolve().parent.parent)
