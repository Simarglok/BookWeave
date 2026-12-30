#!/usr/bin/env python3
"""Temporary, for issue 57: what Calibre does with an invented library.

calibre.py BIN BOOKS WORK [BIN_OF_AN_OLDER_CALIBRE]
Runs on GitHub's machines only: Calibre's lock is one for the whole user account.
"""
import hashlib, json, os, pathlib, shutil, signal, socket, sqlite3, struct, subprocess, sys, time
import traceback, urllib.request, zipfile, zlib

if os.environ.get("GITHUB_ACTIONS") != "true":
    sys.exit("Only on GitHub's machines")
WIN = os.name == "nt"
EXE = ".exe" if WIN else ""
BIN, BOOKS, WORK = map(pathlib.Path, sys.argv[1:4])
OLD = pathlib.Path(sys.argv[4]) if len(sys.argv) > 4 else None
BOOKS, WORK = BOOKS.resolve(), WORK.resolve()
WORK.mkdir(parents=True, exist_ok=True)
ENV = dict(os.environ, CALIBRE_CONFIG_DIRECTORY=str(WORK / "config"),
           CALIBRE_CACHE_DIRECTORY=str(WORK / "cache"), CALIBRE_OVERRIDE_LANG="en", PYTHONIOENCODING="utf-8")
(WORK / "config").mkdir(exist_ok=True)


def say(*a):
    print(*a, flush=True)


def head(name):
    say(f"\n===== {name}")


def run(program, *args, bin=None, env=None, timeout=180, quiet=False, stdin=None, show=1500):
    cmd = [str((bin or BIN) / (program + EXE)), *map(str, args)]
    start = time.time()
    try:
        r = subprocess.run(cmd, env=env or ENV, capture_output=True, timeout=timeout, input=stdin)
    except subprocess.TimeoutExpired as e:
        say(f"$ {program} {' '.join(map(str, args))}\n  TIMEOUT {timeout}s {e.stdout!r} {e.stderr!r}")
        return None
    out, err = (x.decode("utf-8", "replace").strip() for x in (r.stdout, r.stderr))
    if not quiet:
        say(f"$ {program} {' '.join(map(str, args))}\n  exit {r.returncode}, {time.time() - start:.1f}s")
        for name, text in ("out", out), ("err", err):
            if text:
                say(f"  {name}: " + text[-show:].replace("\n", "\n       "))
    r.out, r.err = out, err
    return r


def db(lib, *args, **kw):
    return run("calibredb", args[0], "--with-library", lib, *args[1:], **kw)


def py(code, *args, **kw):
    """Runs Python inside Calibre, to prepare what only its window can do."""
    file = WORK / "code.py"
    file.write_text(code, encoding="utf-8")
    return run("calibre-debug", "-e", file, "--", *args, **kw)


def sha(data):
    if isinstance(data, (str, pathlib.Path)):
        data = pathlib.Path(data).read_bytes()
    return hashlib.sha256(data).hexdigest()[:16]


def partial_md5(data):
    m = hashlib.md5()
    for i in range(-1, 11):
        at = 0 if i == -1 else 1024 << (2 * i)
        block = data[at:at + 1024]
        if not block:
            break
        m.update(block)
    return m.hexdigest()[:16]


def files(lib):
    return {str(p.relative_to(lib)).replace("\\", "/"): p for p in sorted(pathlib.Path(lib).rglob("*")) if p.is_file()}


def epubs(lib):
    return {k: v for k, v in files(lib).items() if k.endswith(".epub")}


def tables(lib):
    con = sqlite3.connect(f"file:{(pathlib.Path(lib) / 'metadata.db').as_posix()}?mode=ro", uri=True)
    con.create_collation("PYNOCASE", lambda a, b: (a.lower() > b.lower()) - (a.lower() < b.lower()))
    con.create_collation("icucollate", lambda a, b: (a > b) - (a < b))
    names = [n for (n,) in con.execute("SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name")]
    ans = {"user_version": con.execute("PRAGMA user_version").fetchall(),
           "application_id": con.execute("PRAGMA application_id").fetchall(),
           "journal_mode": con.execute("PRAGMA journal_mode").fetchall()}
    for n in names:
        if "fts" in n or n.startswith("sqlite_"):
            continue
        try:
            columns = [c[1] for c in con.execute(f"PRAGMA table_info('{n}')")]
            ans[n] = [dict(zip(columns, r)) for r in con.execute(f"SELECT * FROM '{n}'")]
        except sqlite3.Error as e:
            ans[n] = str(e)
    con.close()
    return ans


def compare(before, after):
    for n in sorted(set(before) | set(after)):
        a, b = before.get(n), after.get(n)
        if a == b:
            continue
        if not isinstance(a, list) or not isinstance(b, list) or len(a) != len(b) or not all(isinstance(x, dict) for x in a + b):
            say(f"  changed {n}: {str(a)[:300]} -> {str(b)[:300]}")
            continue
        for x, y in zip(a, b):
            for k in sorted(set(x) | set(y)):
                if x.get(k) != y.get(k):
                    say(f"  changed {n}.{k}: {str(x.get(k))[:120]!r} -> {str(y.get(k))[:120]!r}")
    say(f"  unchanged tables: {sum(1 for n in before if before[n] == after.get(n))} of {len(set(before) | set(after))}")


def wait_port(port, seconds=60):
    end = time.time() + seconds
    while time.time() < end:
        with socket.socket() as s:
            s.settimeout(1)
            if s.connect_ex(("127.0.0.1", port)) == 0:
                return True
        time.sleep(0.3)
    return False


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class Server:
    def __init__(self, *libs, options=()):
        self.port = free_port()
        cmd = [str(BIN / ("calibre-server" + EXE)), "--port", str(self.port), "--listen-on", "127.0.0.1",
               "--disable-use-bonjour", *options, *map(str, libs)]
        self.log = open(WORK / f"server-{self.port}.log", "wb")
        self.p = subprocess.Popen(cmd, env=ENV, stdout=self.log, stderr=subprocess.STDOUT)
        self.url = f"http://127.0.0.1:{self.port}"
        say(f"server {' '.join(options)}: up={wait_port(self.port)}")

    def __enter__(self):
        return self

    def __exit__(self, *a):
        self.p.terminate()
        try:
            self.p.wait(20)
        except subprocess.TimeoutExpired:
            self.p.kill()
            self.p.wait()
        self.log.close()
        if a[0]:
            say((WORK / f"server-{self.port}.log").read_text("utf-8", "replace")[-1500:])


def fetch(url, user=None):
    opener = urllib.request.build_opener()
    if user:
        m = urllib.request.HTTPPasswordMgrWithDefaultRealm()
        m.add_password(None, url, *user)
        opener = urllib.request.build_opener(urllib.request.HTTPDigestAuthHandler(m))
    with opener.open(url, timeout=60) as r:
        return r.read()


def zip_differences(a, b):
    import io
    x, y = (zipfile.ZipFile(io.BytesIO(d)) for d in (a, b))
    n, m = ({i.filename: i for i in z.infolist()} for z in (x, y))
    ans = [f"only first: {k}" for k in n.keys() - m.keys()] + [f"only second: {k}" for k in m.keys() - n.keys()]
    for k in n.keys() & m.keys():
        if x.read(k) != y.read(k):
            ans.append(f"content: {k}")
        elif n[k].date_time != m[k].date_time:
            ans.append(f"time only: {k}")
    return sorted(ans)


def make_cover():
    w, h = 120, 180
    raw = b"".join(b"\0" + bytes([90, 60, 160]) * w for _ in range(h))
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


LIB = WORK / "Library One"
TWO = WORK / "Other" / "Library One"


def trial_missing():
    head("M: a library folder that is not there")
    gone = WORK / "gone" / "Library"
    db(gone, "list", "--for-machine")
    say("  created:", list(files(WORK / "gone")))
    empty = WORK / "empty folder"
    empty.mkdir()
    db(empty, "search", "title:x")
    say("  created:", list(files(empty)))
    say("  config folder:", list(files(WORK / "config")))


def trial_record():
    head("R1: first adding")
    db(LIB, "list", "--for-machine")
    db(LIB, "add", "--duplicates", "--identifier", "bookweave:ao3-1", BOOKS / "a3.epub")
    say("  files:", list(files(LIB)))
    say("  same bytes:", [sha(p) == sha(BOOKS / "a3.epub") for p in epubs(LIB).values()])
    db(LIB, "list", "--for-machine", "--fields", "all", show=4000)
    head("R2: adding the same again, without --duplicates, with it, merged; a strange title")
    db(LIB, "add", BOOKS / "a4.epub")
    db(LIB, "add", "--automerge", "ignore", BOOKS / "a4.epub")
    db(LIB, "add", "--duplicates", "--identifier", "ao3:2:3", BOOKS / "b1.epub")
    db(LIB, "list", "--for-machine", "--fields", "title,identifiers,uuid,formats")
    head("R3: searches")
    db(LIB, "search", "identifiers:=bookweave:=ao3-1")
    db(LIB, "search", "identifiers:=bookweave:=ao3-9")
    uuid = tables(LIB)["books"][0]["uuid"]
    db(LIB, "search", f"uuid:={uuid}")
    head("R4: no such record; not an EPUB; file missing")
    db(LIB, "add_format", "999", BOOKS / "a4.epub")
    text = WORK / "text.epub"
    text.write_text("this is no book")
    db(LIB, "add_format", "2", text)
    db(LIB, "add_format", "2", WORK / "missing.epub")
    say("  book 2 same bytes as b1:", [sha(p) == sha(BOOKS / "b1.epub") for k, p in epubs(LIB).items() if "(2)" in k])
    db(LIB, "add_format", "2", BOOKS / "b1.epub", quiet=True)


def trial_replace():
    head("P1: the user changes everything, then the EPUB is replaced")
    cover = WORK / "cover.png"
    cover.write_bytes(make_cover())
    db(LIB, "add_custom_column", "mine", "My column", "text", quiet=True)
    db(LIB, "set_metadata", "1", "--field", "title:My own title", "--field", "authors:Somebody Else", "--field", "tags:one,two",
       "--field", "rating:4", "--field", "series:My series", "--field", "series_index:7", "--field", "comments:<p>Mine</p>",
       "--field", f"cover:{cover}", "--field", "publisher:Me", quiet=True)
    db(LIB, "set_custom", "mine", "1", "my value", quiet=True)
    (WORK / "book.txt").write_text("another format")
    db(LIB, "add_format", "1", WORK / "book.txt", quiet=True)
    py("""
import sys
from calibre.db.legacy import LibraryDatabase
db = LibraryDatabase(sys.argv[-1]); api = db.new_api
api.set_last_read_position(1, 'EPUB', user='reader', device='browser', cfi='/6/4/2:10', epoch=1800000000.0, pos_frac=0.5)
api.merge_annotations_for_book(1, 'EPUB', [
 {'type': 'highlight', 'uuid': 'u1', 'timestamp': '2026-12-30T10:00:00+00:00', 'highlighted_text': 'invented', 'notes': 'my note',
  'spine_index': 2, 'spine_name': 'x.xhtml', 'start_cfi': '/2/4/2/1:0', 'end_cfi': '/2/4/2/1:5'},
 {'type': 'last-read', 'pos_type': 'epubcfi', 'pos': 'epubcfi(/6/2/4/2/1:0)', 'timestamp': '2026-12-30T10:00:00+00:00'}])
db.close()
""", LIB)
    before, had = tables(LIB), {k: sha(p) for k, p in files(LIB).items() if not k.startswith("metadata")}
    say("  files:", list(had))
    say("  rows:", {n: len(v) for n, v in before.items() if isinstance(v, list) and v})
    time.sleep(1.1)
    db(LIB, "add_format", "1", BOOKS / "a4.epub")
    after = tables(LIB)
    compare(before, after)
    now = {k: sha(p) for k, p in files(LIB).items() if not k.startswith("metadata")}
    say("  files changed:", [k for k in set(had) | set(now) if had.get(k) != now.get(k)])
    say("  in the library = what was sent:", now[[k for k in now if "(1)" in k and k.endswith(".epub")][0]] == sha(BOOKS / "a4.epub"))
    head("P2: --dont-replace; the same file again")
    db(LIB, "add_format", "--dont-replace", "1", BOOKS / "a5.epub")
    before = tables(LIB)
    db(LIB, "add_format", "1", BOOKS / "a4.epub")
    compare(before, tables(LIB))
    head("P3: export without changes = the file itself?")
    out = WORK / "export"
    quiet = ["--dont-update-metadata", "--dont-save-cover", "--dont-write-opf", "--dont-save-extra-files", "--formats", "epub", "--single-dir",
             "--template", "{id}", "--to-dir"]
    db(LIB, "export", *quiet, out, "1")
    say("  ", [(k, sha(p) == sha(BOOKS / "a4.epub")) for k, p in files(out).items()])
    db(LIB, "export", "--formats", "epub", "--single-dir", "--template", "{id}", "--to-dir", WORK / "export2", "1", quiet=True)
    for k, p in epubs(WORK / "export2").items():
        say("   with metadata:", k, zip_differences((BOOKS / "a4.epub").read_bytes(), p.read_bytes()))
    head("P4: embed_metadata changes the file in the library")
    db(LIB, "embed_metadata", "2")
    say("  still the same bytes:", [sha(p) == sha(BOOKS / "b1.epub") for k, p in epubs(LIB).items() if "(2)" in k])


def trial_lock():
    head("L1: another Calibre program holds the lock (calibre-server on this library)")
    TWO.mkdir(parents=True)
    with Server(LIB):
        db(LIB, "list", "--for-machine")
        db(TWO, "list", "--for-machine")
        say("  created in the other folder:", list(files(TWO)))
        db(LIB, "list", env=dict(ENV, CALIBRE_CONFIG_DIRECTORY=str(WORK / "config2"), CALIBRE_OVERRIDE_LANG="ru"))
        say("  read-only SQLite beside it:", tables(LIB)["library_id"], tables(LIB)["journal_mode"])
    db(TWO, "list", "--for-machine")


def trial_server():
    head("S1: Content Server with accounts, two libraries of one name")
    users = WORK / "users.sqlite"
    for name, more in ("writer", []), ("reader", ["--readonly"]):
        run("calibre-server", "--userdb", users, "--manage-users", "--", "add", name, *more, stdin=b"invented-pass", quiet=False)
    secret = WORK / "secret"
    secret.write_text("invented-pass")
    who = lambda name: ["--username", name, "--password", f"<f:{secret}>"]
    with Server(LIB, TWO, options=("--enable-auth", "--userdb", str(users))) as s:
        say("  library-info:", fetch(s.url + "/ajax/library-info", ("reader", "invented-pass")).decode())
        db(s.url + "/#-", "list", *who("reader"))
        one = s.url + "/#Library_One"
        db(one, "list", "--for-machine", "--fields", "uuid,formats,identifiers,last_modified", *who("reader"))
        db(one, "search", "identifiers:=bookweave:=ao3-1", *who("reader"))
        db(one, "add_format", *who("reader"), "1", BOOKS / "a5.epub")
        db(one, "list", "--for-machine")
        db(one, "list", "--for-machine", "--username", "writer", "--password", "wrong")
        db(s.url + "/#Nowhere", "list", *who("writer"))
        db(one, "add_format", *who("writer"), "1", BOOKS / "a5.epub")
        say("  in the library = what was sent:", [sha(p) == sha(BOOKS / "a5.epub") for k, p in epubs(LIB).items() if "(1)" in k])
        out = WORK / "export3"
        db(one, "export", *who("reader"), "--dont-update-metadata", "--dont-save-cover", "--dont-write-opf", "--dont-save-extra-files",
           "--formats", "epub", "--single-dir", "--template", "{id}", "--to-dir", out, "1")
        say("  exported by the read-only user = what was sent:", [(k, sha(p) == sha(BOOKS / "a5.epub")) for k, p in files(out).items()])
        db(one, "add", "--duplicates", "--identifier", "bookweave:ao3-7", *who("writer"), BOOKS / "a3.epub")
        head("S2: an account added while the server runs")
        run("calibre-server", "--userdb", users, "--manage-users", "--", "add", "late", stdin=b"invented-pass")
        db(one, "search", "identifiers:=bookweave:=ao3-7", *who("late"))
        body = json.dumps(["setup", 1, "epub"]).encode()
        rq = urllib.request.Request(one.partition("#")[0] + "cdb/cmd/export/0?library_id=Library_One", body, {"Content-Type": "application/json"})
        m = urllib.request.HTTPPasswordMgrWithDefaultRealm()
        m.add_password(None, s.url, "reader", "invented-pass")
        try:
            r = urllib.request.build_opener(urllib.request.HTTPDigestAuthHandler(m)).open(rq).read()
            say("  uuid of the library told by the server:", tables(LIB)["library_id"][0]["uuid"].encode() in r)
        except Exception as e:
            say("  direct call:", e)
    head("S3: without accounts; then with local writing")
    with Server(LIB) as s:
        db(s.url, "list", "--for-machine")
        db(s.url, "add_format", "1", BOOKS / "a4.epub")
    with Server(LIB, options=("--enable-local-write",)) as s:
        db(s.url, "add_format", "1", BOOKS / "a4.epub")


def trial_downloads():
    head("D: what the Content Server hands out")
    mine = (BOOKS / "a4.epub").read_bytes()
    got = {}
    with Server(LIB) as s:
        feed = fetch(s.url + "/opds/search/%20").decode()
        say("  OPDS link:", [x.split('"')[0] for x in feed.split('href="') if "/get/" in x and "epub" in x][:2])
        url = s.url + "/get/epub/1/Library_One"
        got["first"] = fetch(url)
        time.sleep(3)
        got["second"] = fetch(url)
    time.sleep(3)
    with Server(LIB, options=("--enable-local-write",)) as s:
        url = s.url + "/get/epub/1/Library_One"
        got["after a restart"] = fetch(url)
        db(s.url, "set_metadata", "1", "--field", "rating:2", quiet=True)
        got["after a rating"] = fetch(url)
        db(s.url, "set_metadata", "1", "--field", "title:New title", quiet=True)
        got["after a title"] = fetch(url)
        db(s.url, "add_format", "1", BOOKS / "a4.epub", quiet=True)
        got["after the same file again"] = fetch(url)
        db(s.url, "add_format", "1", BOOKS / "a5.epub", quiet=True)
        got["after a new chapter"] = fetch(url)
        db(s.url, "add_format", "1", BOOKS / "a4.epub", quiet=True)
    for name, data in got.items():
        say(f"  {name}: {len(data)} bytes, sha {sha(data)}, KOReader's {partial_md5(data)}; to our file: {zip_differences(mine, data)}")
    say(f"  our file: {len(mine)} bytes, sha {sha(mine)}, KOReader's {partial_md5(mine)}")
    import io
    a, b = (zipfile.ZipFile(io.BytesIO(got[k])) for k in ("first", "after a restart"))
    say("  first and after a restart:", zip_differences(got["first"], got["after a restart"]))
    opf = a.read("OEBPS/content.opf").decode()
    say("  metadata in the handed-out file:\n" + opf[:opf.find("<manifest")][:3500])


def trial_plugin():
    head("G: a plugin of the user that changes files on import")
    z = WORK / "plugin.zip"
    with zipfile.ZipFile(z, "w") as f:
        f.writestr("__init__.py", """
from calibre.customize import FileTypePlugin
class Change(FileTypePlugin):
    name = 'Change on import'; description = 'x'; supported_platforms = ['windows', 'osx', 'linux']
    author = 'x'; version = (1, 0, 0); file_types = {'epub'}; on_import = True; minimum_calibre_version = (5, 0, 0)
    def run(self, path):
        import shutil, zipfile
        out = self.temporary_file('.epub').name
        shutil.copyfile(path, out)
        with zipfile.ZipFile(out, 'a') as z:
            z.writestr('added.txt', 'x')
        return out
""")
    run("calibre-customize", "--add-plugin", z)
    db(LIB, "add_format", "2", BOOKS / "b1.epub")
    say("  in the library = what was sent:", [sha(p) == sha(BOOKS / "b1.epub") for k, p in epubs(LIB).items() if "(2)" in k])
    run("calibre-customize", "--remove-plugin", "Change on import", quiet=True)
    db(LIB, "add_format", "2", BOOKS / "b1.epub", quiet=True)


def trial_failures():
    head("F1: the database is locked by another program")
    con = sqlite3.connect(LIB / "metadata.db")
    con.execute("BEGIN EXCLUSIVE")
    db(LIB, "add_format", "1", BOOKS / "a5.epub")
    con.rollback()
    con.close()
    head("F2: the book is open in another program")
    path = [p for k, p in epubs(LIB).items() if "(1)" in k][0]
    old = sha(path)
    with open(path, "rb"):
        db(LIB, "add_format", "1", BOOKS / "a5.epub")
    path = [p for k, p in epubs(LIB).items() if "(1)" in k][0]
    say("  old bytes:", sha(path) == old, " new bytes:", sha(path) == sha(BOOKS / "a5.epub"), " files:", [k for k in files(LIB) if "(1)" in k])
    if not WIN:
        head("F3: a library that cannot be written")
        subprocess.run(["chmod", "-R", "a-w", str(LIB)])
        db(LIB, "list", "--for-machine")
        db(LIB, "add_format", "1", BOOKS / "a4.epub")
        subprocess.run(["chmod", "-R", "u+w", str(LIB)])
    head("F4: stopped in the middle of writing")
    big = WORK / "big.epub"
    shutil.copyfile(BOOKS / "a5.epub", big)
    with zipfile.ZipFile(big, "a", zipfile.ZIP_STORED) as z:
        z.writestr("OEBPS/big.bin", os.urandom(700_000_000))
    folder = [p for k, p in epubs(LIB).items() if "(1)" in k][0].parent
    path = next(folder.glob("*.epub"))
    old, size = sha(path), path.stat().st_size
    known = {p.name for p in folder.iterdir()}
    p = subprocess.Popen([str(BIN / ("calibredb" + EXE)), "add_format", "--with-library", str(LIB), "1", str(big)], env=ENV)
    seen = "nothing"
    while p.poll() is None:
        now = {q.name for q in folder.iterdir()} - known
        try:
            changed = path.stat().st_size != size
        except OSError:
            changed = True
        if now or changed:
            seen = f"new names {now}, old one changed {changed}"
            p.kill()
            break
        time.sleep(0.002)
    p.wait()
    say("  stopped after:", seen, "| exit", p.returncode)
    say("  files:", {q.name: q.stat().st_size for q in folder.iterdir()})
    say("  old book whole:", path.exists() and sha(path) == old, "| big one whole:", path.exists() and path.stat().st_size == big.stat().st_size)
    db(LIB, "add_format", "1", BOOKS / "a4.epub")
    say("  after writing again:", {q.name: q.stat().st_size for q in folder.iterdir()}, sha(path) == sha(BOOKS / "a4.epub"))
    big.unlink()


def trial_moves():
    head("V1: a copied and a renamed library")
    first = tables(LIB)
    copy = WORK / "Copy"
    shutil.copytree(LIB, copy)
    db(copy, "list", "--for-machine", "--fields", "uuid")
    say("  same uuid of the library in the copy:", tables(copy)["library_id"] == first["library_id"], first["library_id"])
    head("V2: restore_database, as 'Library maintenance' in the window")
    db(copy, "restore_database", "--really-do-it")
    now = tables(copy)
    say("  same uuid of the library:", now["library_id"] == first["library_id"], now["library_id"])
    keys = lambda t: [(b["id"], b["uuid"]) for b in t["books"]]
    say("  same numbers and uuids of the books:", keys(now) == keys(first), keys(first), keys(now))
    say("  identifiers:", now["identifiers"] == first["identifiers"], now["identifiers"])


def trial_versions():
    if not OLD:
        return
    head("U: a library of an older Calibre, opened by this one and again by the older one")
    lib = WORK / "Old library"
    run("calibredb", "--version", bin=OLD)
    db(lib, "add", "--duplicates", BOOKS / "a3.epub", bin=OLD)
    first = tables(lib)
    say("  user_version:", first["user_version"], "application_id:", first["application_id"])
    db(lib, "list", "--for-machine", "--fields", "uuid,title")
    now = tables(lib)
    say("  user_version:", now["user_version"], "application_id:", now["application_id"], " new tables:", sorted(set(now) - set(first)))
    say("  columns gone from books:", sorted(set(first["books"][0]) - set(now["books"][0])))
    db(lib, "list", "--for-machine", "--fields", "uuid,title", bin=OLD)
    db(lib, "add_format", "1", BOOKS / "a4.epub", bin=OLD)
    db(lib, "add", "--duplicates", BOOKS / "b1.epub", bin=OLD)
    say("  user_version:", tables(lib)["user_version"], [sha(p) == sha(BOOKS / "a4.epub") for k, p in epubs(lib).items() if "(1)" in k])
    before = tables(lib)
    db(lib, "list", quiet=True)
    say("  opening with the same version again changes:")
    compare(before, tables(lib))


def shot(name):
    if not WIN:
        subprocess.run(["screencapture", "-x", str(WORK / f"{name}.png")])


def trial_window():
    head("W1: the window of Calibre is open, Content Server off")
    port = free_port()
    prepare = """
import sys
from calibre.utils.config import dynamic, prefs
dynamic.set('welcome_wizard_was_run', True)
prefs.set('library_path', sys.argv[-2])
from calibre.gui2 import config, gprefs
config['autolaunch_server'] = sys.argv[-1] != '0'
from calibre.srv.opts import change_settings
change_settings(port=int(sys.argv[-1]) or 8080, listen_on='127.0.0.1', use_bonjour=False, local_write=True)
"""
    py(prepare, LIB, 0)
    window = lambda: subprocess.Popen([str(BIN / ("calibre" + EXE))], env=ENV, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def close(p):
        run("calibre", "--shutdown-running-calibre", timeout=60)
        try:
            p.wait(40)
        except subprocess.TimeoutExpired:
            say("  the window did not close, stopped")
            p.kill()
            p.wait()

    def opened():
        end = time.time() + 90
        while time.time() < end:
            stats = WORK / "config" / "gui.json"
            if stats.exists() and "library_usage_stats" in stats.read_text("utf-8"):
                return True
            time.sleep(1)
        return False

    p = window()
    say("  opened:", opened())
    time.sleep(12)
    shot("window")
    db(LIB, "list", "--for-machine")
    db(TWO, "list", "--for-machine")
    db(LIB, "add_format", "1", BOOKS / "a5.epub")
    say("  libraries known to the window:", json.loads((WORK / "config" / "gui.json").read_text("utf-8")).get("library_usage_stats"))
    settings = json.loads((WORK / "config" / "global.py.json").read_text("utf-8"))
    say("  library_path:", settings.get("library_path"))
    say("  read-only SQLite beside the window:", tables(LIB)["library_id"], tables(LIB)["journal_mode"])
    close(p)
    head("W2: the window with its Content Server")
    py(prepare, LIB, port)
    p = window()
    say("  server up:", wait_port(port, 90))
    time.sleep(8)
    url = f"http://127.0.0.1:{port}"
    say("  library-info:", fetch(url + "/ajax/library-info").decode())
    before = tables(LIB)
    db(url + "/#Library_One", "add_format", "1", BOOKS / "a5.epub")
    time.sleep(3)
    compare(before, tables(LIB))
    say("  in the library = what was sent:", [sha(q) == sha(BOOKS / "a5.epub") for k, q in epubs(LIB).items() if "(1)" in k])
    db(url + "/#Library_One", "add", "--duplicates", "--identifier", "bookweave:ao3-55", BOOKS / "a3.epub")
    shot("window-server")
    close(p)
    head("W3: a calibredb is at work when the user starts Calibre")
    with Server(LIB):
        p = window()
        time.sleep(15)
        shot("window-refused")
        say("  the window's process still runs:", p.poll() is None)
        p.kill()
        p.wait()


def trials(*names):
    say(sys.version, sys.platform)
    run("calibredb", "--version")
    for trial in names:
        start = time.time()
        try:
            trial()
        except Exception:
            traceback.print_exc(file=sys.stdout)
        say(f"----- {trial.__name__}: {time.time() - start:.0f}s")


if __name__ == "__main__":
    trials(trial_missing, trial_record, trial_replace, trial_lock, trial_server, trial_downloads, trial_plugin,
           trial_failures, trial_moves, trial_versions, trial_window)
