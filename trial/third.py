#!/usr/bin/env python3
"""Temporary, for issue 57: what the review asked for. Arguments as for calibre.py; WORK is a folder of its own."""
import urllib.parse
from calibre import *  # the script beside this one, not Calibre

TWO = WORK / "Other" / "Second"


def trial_limited():
    head("Y1: an account limited to one library, and one limited to books inside it")
    db(LIB, "add", "--duplicates", BOOKS / "a3.epub")
    db(TWO, "add", "--duplicates", BOOKS / "a3.epub")
    users = WORK / "users.sqlite"
    secret = WORK / "secret"
    secret.write_text("invented-pass")
    manage = lambda *a: run("calibre-server", "--userdb", users, "--manage-users", "--", *a, stdin=b"invented-pass")
    for name in "limited", "inside":
        manage("add", name)
    manage("libraries", "--action", "allow", "limited", "Library One")
    manage("libraries", "--action", "per-library", "inside", "Library One", "title:true")
    for name in "limited", "inside":
        manage("libraries", "--action", "show", name)
    with Server(LIB, TWO, options=("--enable-auth", "--userdb", str(users))) as s:
        for name in "limited", "inside":
            who = ["--username", name, "--password", f"<f:{secret}>"]
            say(f"  {name}:", json.loads(fetch(s.url + "/ajax/library-info", (name, "invented-pass"))))
            for lib, folder in ("Library_One", LIB), ("Second", TWO):
                book = BOOKS / ("a4.epub" if name == "limited" else "a5.epub")
                db(f"{s.url}/#{lib}", "add_format", *who, "1", book)
                say(f"  {lib} has the new file:", [sha(p) == sha(book) for p in epubs(folder).values()])


def trial_renamed():
    head("Y2: a library renamed, then moved")
    uuid = tables(LIB)["library_id"]
    new = WORK / "Renamed"
    LIB.rename(new)
    db(new, "add_format", "1", BOOKS / "a4.epub")
    say("  renamed, same ID:", tables(new)["library_id"] == uuid, "record:", tables(new)["books"][0]["uuid"] == RECORD[0])
    (WORK / "Elsewhere").mkdir()
    shutil.move(new, WORK / "Elsewhere" / "Renamed")
    lib = WORK / "Elsewhere" / "Renamed"
    db(lib, "add_format", "1", BOOKS / "a5.epub")
    say("  moved, same ID:", tables(lib)["library_id"] == uuid, "file:", [sha(p) == sha(BOOKS / "a5.epub") for p in epubs(lib).values()])
    return lib


def trial_details():
    head("Y3: which changes of the record change the download")
    lib = WORK / "Elsewhere" / "Renamed"
    steps = [("nothing", None), ("tag", "tags:Mine"), ("nothing", None), ("comments", "comments:Mine"), ("rating", "rating:4"), ("publisher", "publisher:Mine")]
    last = None
    for name, value in steps:
        if value:
            db(lib, "set_metadata", "1", "--field", value, quiet=True)
        with Server(lib) as s:
            data = fetch(s.url + "/get/epub/1/Renamed")
        say(f"  {name}: the download is", "the first" if last is None else "the same" if sha(data) == last else "another")
        last = sha(data)


def trial_refused_start():
    head("Y4: the user starts Calibre while calibredb works")
    py("""
import sys
from calibre.utils.config import dynamic, prefs
dynamic.set('welcome_wizard_was_run', True)
prefs.set('library_path', sys.argv[-1])
""", WORK / "Elsewhere" / "Renamed")
    lib = WORK / "Elsewhere" / "Renamed"
    start = time.time()
    # A book without a cover keeps calibredb busy for some seconds.
    worker = subprocess.Popen([str(BIN / ("calibredb" + EXE)), "add", "--with-library", str(lib), "--duplicates", str(BOOKS / "c1.epub")],
                              env=ENV, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    time.sleep(0.7)
    p = subprocess.Popen([str(BIN / ("calibre" + EXE))], env=ENV, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    out = worker.communicate(timeout=120)[0].decode("utf-8", "replace").strip()
    say(f"  calibredb: exit {worker.returncode}, {time.time() - start:.1f}s, {out[-200:]}")
    time.sleep(12)
    shot("window-refused-by-calibredb")
    r = db(lib, "list", "--for-machine", "--fields", "title", quiet=True)
    say("  12 seconds later calibredb gets the lock:", r.returncode == 0, "- the window's process runs:", p.poll() is None)
    p.kill()
    p.wait()


RECORD = []


def remember():
    RECORD.append(tables(LIB)["books"][0]["uuid"])


trials(trial_limited)
