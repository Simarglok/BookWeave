#!/usr/bin/env python3
"""Checks of the repository that need no compiler.

- a relative link in a Markdown file leads to a file that exists, and its #anchor to a heading;
- a source file has at most 1000 lines.

    python3 -B tools/repo_check.py
    python3 -B tools/repo_check.py --self-test
"""
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from urllib.parse import unquote

MAX_LINES = 1000
SOURCES = {".rs", ".py", ".js", ".mjs", ".ts", ".css", ".html"}
LINK = re.compile(r"\]\(\s*<?([^)\s>]+)>?(?:\s+\"[^\"]*\")?\s*\)")
FENCE = re.compile(r"^\s*(`{3,}|~{3,})\s*(\S?)")


def text_lines(path):
    """The lines of a page without code blocks and inline code."""
    fenced = ""
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        fence = FENCE.match(line)
        if fence and not fenced:
            fenced = fence.group(1)
        elif fence and fence.group(1).startswith(fenced) and not fence.group(2):
            fenced = ""
        elif not fenced:
            yield number, line


def anchors(path):
    """The anchors GitHub makes from the headings of a page."""
    found, seen = set(), {}
    for _, line in text_lines(path):
        heading = re.match(r"#{1,6}\s+(.*?)\s*#*$", line)
        if not heading:
            continue
        title = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading.group(1))
        slug = re.sub(r"[^\w\- ]", "", title.lower()).replace(" ", "-")
        count = seen.get(slug, 0)
        seen[slug] = count + 1
        found.add(f"{slug}-{count}" if count else slug)
    return found


def check(root, files):
    problems = []
    for name in files:
        path = root / name
        if not path.is_file():
            continue
        if path.suffix in SOURCES:
            count = len(path.read_text(encoding="utf-8").splitlines())
            if count > MAX_LINES:
                problems.append(f"{name}: {count} lines, at most {MAX_LINES}")
        if path.suffix != ".md":
            continue
        for number, line in text_lines(path):
            for link in LINK.findall(re.sub(r"`[^`]*`", "", line)):
                if re.match(r"[a-z][a-z0-9+.-]*:", link, re.I):
                    continue
                target, _, anchor = unquote(link).partition("#")
                goal = path.parent / target if target else path
                if not goal.exists():
                    problems.append(f"{name}:{number}: no file {link}")
                elif anchor and goal.suffix == ".md" and anchor not in anchors(goal):
                    problems.append(f"{name}:{number}: no heading {link}")
    return problems


def self_test():
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        (root / "a.md").write_text(
            "# Один & two\n[ok](b.md#same-1) [ok](#один--two) [web](https://x.y/z)\n"
            "`[code](no.md)`\n````\n```\n[code](no.md)\n````\n[bad](no.md)\n[bad](b.md#no)\n",
            encoding="utf-8",
        )
        (root / "b.md").write_text("## Same\n## Same\n", encoding="utf-8")
        (root / "ok.rs").write_text("//\n" * MAX_LINES, encoding="utf-8")
        (root / "long.js").write_text("//\n" * (MAX_LINES + 1), encoding="utf-8")
        got = check(root, ["a.md", "b.md", "ok.rs", "long.js"])
        want = ["a.md:8: no file no.md", "a.md:9: no heading b.md#no", "long.js: 1001 lines, at most 1000"]
        if got != want:
            sys.exit(f"self-test failed: {got}")
    print("self-test passed")


def main():
    if "--self-test" in sys.argv[1:]:
        return self_test()
    root = Path(__file__).resolve().parent.parent
    listed = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=root, check=True, capture_output=True, text=True,
    ).stdout
    files = sorted(set(filter(None, listed.split("\0"))))
    problems = check(root, files)
    print("\n".join(problems) or f"{len(files)} files, no problems")
    sys.exit(bool(problems))


if __name__ == "__main__":
    main()
