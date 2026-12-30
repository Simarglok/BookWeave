#!/usr/bin/env python3
"""Temporary, for issue 57: what the first run left open. Arguments as for calibre.py."""
import urllib.parse
from calibre import *  # the script beside this one, not Calibre

EXPORT = ["--dont-update-metadata", "--dont-save-cover", "--dont-write-opf", "--dont-save-extra-files",
          "--formats", "epub", "--single-dir", "--template", "{id}", "--to-dir"]
TWO = WORK / "Other" / "Библиотека # 2 & Co"
TRASH = """
import sys
from calibre.db.legacy import LibraryDatabase
db = LibraryDatabase(sys.argv[-2]).new_api
print('in the trash:', [(e.book_id, e.title) for e in db.list_trash_entries()[0]])
if sys.argv[-1] == 'back':
    db.move_book_from_trash(1)
else:
    db.set_last_read_position(1, 'EPUB', user='local', device='x', cfi='epubcfi(/4/2)', pos_frac=0.5)
db.close()
"""


def trial_search():
    head("X1: the identifier with a colon, as BookWeave's EPUB brings it")
    db(LIB, "add", "--duplicates", BOOKS / "a3.epub")
    db(LIB, "add", "--duplicates", BOOKS / "b1.epub")
    db(LIB, "list", "--for-machine", "--fields", "title,identifiers,uuid,pubdate")
    for q in ('identifiers:"=bookweave:=ao3:1"', "identifiers:=bookweave:=ao3:2", 'identifiers:"=bookweave:=ao3:11"', 'identifiers:"=bookweave:=ao3:"'):
        db(LIB, "search", q)


def trial_trash():
    head("X2: a record deleted and brought back; a record added after a deletion")
    before = tables(LIB)
    py(TRASH, LIB, "position")
    say("  position:", tables(LIB)["last_read_positions"])
    db(LIB, "remove", "1")
    say("  records:", [(b["id"], b["uuid"]) for b in tables(LIB)["books"]], "positions:", len(tables(LIB)["last_read_positions"]))
    say("  files:", list(files(LIB)))
    db(LIB, "add_format", "1", BOOKS / "a4.epub", show=300)
    py(TRASH, LIB, "back")
    compare(before, tables(LIB))
    db(LIB, "remove", "2", "--permanent")
    db(LIB, "add", "--duplicates", BOOKS / "b1.epub")
    say("  records:", [(b["id"], b["uuid"]) for b in tables(LIB)["books"]])


def trial_cover():
    head("X5: a book without a cover, as BookWeave builds them today")
    db(LIB, "add", "--duplicates", BOOKS / "c1.epub")
    say("  files:", {k: p.stat().st_size for k, p in files(LIB).items() if "Kniga" in k or "Книга" in k})
    say("  has_cover:", [(b["id"], b["has_cover"], b["path"]) for b in tables(LIB)["books"]])
    for k, p in files(LIB).items():
        if k.endswith("cover.jpg") and ("Kniga" in k or "Книга" in k):
            shutil.copy(p, WORK / "cover-made-by-calibre.jpg.png")


def trial_viewer():
    head("X3: the viewer keeps its bookmarks in the EPUB")
    file = next(p for k, p in epubs(LIB).items() if "(1)" in k and "trash" not in k)
    py("""
import sys
from calibre.gui2.viewer.config import vprefs
from calibre.gui2.viewer.annotations import save_annots_to_epub
from calibre.gui2.viewer import config
print('stored settings:', dict(vprefs), 'defaults:', {k: v for k, v in vprefs.defaults.items()})
save_annots_to_epub(sys.argv[-1], b'[]')
""", file)
    say("  against what BookWeave wrote:", zip_differences(file.read_bytes(), (BOOKS / "a3.epub").read_bytes()))


def trial_reader_window():
    head("X4: the window, its server with accounts, two libraries, writing only later")
    port = free_port()
    db(TWO, "add", "--duplicates", BOOKS / "a3.epub")
    py("""
import sys
from calibre.utils.config import dynamic, prefs
dynamic.set('welcome_wizard_was_run', True)
prefs.set('library_path', sys.argv[-3])
from calibre.gui2 import config, gprefs
gprefs.set('library_usage_stats', {sys.argv[-3].replace('\\\\', '/'): 5, sys.argv[-2].replace('\\\\', '/'): 3})
config['autolaunch_server'] = True
from calibre.srv.opts import change_settings
change_settings(port=int(sys.argv[-1]), listen_on='127.0.0.1', use_bonjour=False, auth=True)
""", LIB, TWO, port)
    secret = WORK / "secret"
    secret.write_text("invented-pass")
    who = lambda name: ["--username", name, "--password", f"<f:{secret}>"]
    run("calibre-server", "--manage-users", "--", "add", "reader", "--readonly", stdin=b"invented-pass")
    p = subprocess.Popen([str(BIN / ("calibre" + EXE))], env=ENV, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    say("  server up:", wait_port(port, 90))
    time.sleep(10)
    url = f"http://127.0.0.1:{port}"
    me = ("reader", "invented-pass")
    info = json.loads(fetch(url + "/ajax/library-info", me))
    say("  library-info:", info)
    say("  known to the window:", json.loads((WORK / "config" / "gui.json").read_text("utf-8")).get("library_usage_stats"))
    other = next((k for k in info["library_map"] if k != info["default_library"]), "none")
    for lib in info["default_library"], other:
        db(f"{url}/#{lib}", "list", "--for-machine", "--fields", "uuid,formats", *who("reader"))
        out = WORK / f"out-{lib}"
        db(f"{url}/#{lib}", "export", *who("reader"), *EXPORT, out, "1")
        say("  exported = the file in the library:", [sha(q) in {sha(r) for r in list(epubs(LIB).values()) + list(epubs(TWO).values())} for q in files(out).values()])
        db(f"{url}/#{lib}", "add_format", *who("reader"), "1", BOOKS / "a5.epub")
        a, b = (fetch(f"{url}/get/epub/1/{urllib.parse.quote(lib)}", me) for _ in range(2))
        say("  two downloads the same:", a == b, "the library file:", sha(a) in {sha(r) for r in epubs(LIB).values()})
    run("calibre-server", "--manage-users", "--", "add", "bookweave", stdin=b"invented-pass")
    for lib, folder in (info["default_library"], LIB), (other, TWO):
        before = tables(folder)
        db(f"{url}/#{lib}", "add_format", *who("bookweave"), "1", BOOKS / "a5.epub")
        time.sleep(2)
        compare(before, tables(folder))
        say("  in the library = what was sent:", [sha(q) == sha(BOOKS / "a5.epub") for k, q in epubs(folder).items() if "(1)" in k and "trash" not in k])
    shot("second-window")
    run("calibre", "--shutdown-running-calibre", timeout=60)
    try:
        p.wait(40)
    except subprocess.TimeoutExpired:
        p.kill()
        p.wait()


trials(trial_search, trial_trash, trial_cover, trial_viewer, trial_reader_window)
