#!/usr/bin/env python3
"""Updates an older BookWeave to the finished package, as a user would: with the button in its window.

    python3 -B tools/update_check.py

The older one is built here from the same sources, with a lower version. A small server of this
script stands in for GitHub: only a program built with the feature `update-test` asks it. First the
checksum is wrong, then it is right. Afterwards the places where BookWeave cannot replace itself are
tried. Between that come the notifications (tools/notice_check.py). It installs, and changes what starts with the computer, so it runs only on GitHub's machines,
after the other checks. Pictures go to dist/pictures/.
"""
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import notice_check
import package
import window_check
from startup_check import PICTURES, QUIT, ROOT, TITLE, expect, read, until

OLDER = "0.0.1-beta.1"
ADDRESS = ("127.0.0.1", 27499)
NEWER = re.compile("New version available|Есть новая версия")
UPDATE = "^(Update to|Обновить до) "
STAGE = ".bookweave-update"


class GitHub(ThreadingHTTPServer):
    """The list, and the two files of one release behind a redirect."""

    def __init__(self, version, file):
        super().__init__(ADDRESS, Answers)
        data = file.read_bytes()
        self.files = {file.name: data, f"{file.name}.sha256": file.with_name(f"{file.name}.sha256").read_bytes()}
        line = f"{hashlib.sha256(data + b'x').hexdigest()}  {file.name}\n"
        self.wrong = {**self.files, f"{file.name}.sha256": line.encode()}
        assets = [{"name": name, "size": len(data)} for name, data in self.files.items()]
        release = {"tag_name": f"v{version}", "draft": False, "prerelease": "-" in version, "assets": assets}
        self.list = json.dumps([release]).encode()
        self.damaged = True
        self.asked = []
        threading.Thread(target=self.serve_forever, daemon=True).start()


class Answers(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        server, name = self.server, self.path.rsplit("/", 1)[1]
        server.asked.append((self.path, {key.lower(): value for key, value in self.headers.items()}))
        files = server.wrong if server.damaged else server.files
        if self.path.startswith("/download/"):
            self.send_response(302)
            self.send_header("Location", f"/stored/{name}?signature=1")
            body = b""
        else:
            body = server.list if self.path == "/list" else files.get(name.split("?")[0])
            self.send_response(200 if body else 404)
        self.send_header("Content-Length", str(len(body or b"")))
        self.end_headers()
        self.wfile.write(body or b"")


def older(folder):
    """The sources of this commit with a lower version, built."""
    for name in read("git", "-C", ROOT, "ls-files").splitlines():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, folder / name)
    for name in ("Cargo.toml", "Cargo.lock"):
        text = (folder / name).read_text(encoding="utf-8")
        text, count = re.subn(r'(?m)^(name = "bookweave"\r?\nversion = ")[^"]+', rf"\g<1>{OLDER}", text)
        expect(f"versions in {name}", count, 1)
        (folder / name).write_text(text, encoding="utf-8")
    return package.built(folder, "--features", "update-test")


class Mac(window_check.Mac):
    def install_older(self, program, goal):
        shutil.rmtree(goal, ignore_errors=True)
        goal.parent.mkdir(parents=True, exist_ok=True)
        package.make_app(OLDER, goal.parent, program)

    def install_finished(self, finished):
        shutil.rmtree(self.app)
        self.install(finished)

    def prepare(self):
        print(read("sw_vers"), read("spctl", "--status", check=False))
        # In Russian, for the pictures.
        self.russian(False)

    def downloaded(self):
        """As after a download that the user has allowed in the settings."""
        mark = f"01c3;{int(time.time()):x};Safari;"
        read("xattr", "-r", "-w", "com.apple.quarantine", mark, self.app)

    def whole(self):
        read("codesign", "--verify", "--deep", "--strict", self.app)
        return sorted(path.name for path in self.app.parent.iterdir() if path.name.startswith(STAGE))

    def closed_places(self, program, folder):
        """The disk image, then a folder in which this user may not write."""
        content = folder / "content"
        self.install_older(program, content / "BookWeave.app")
        image = folder / "older.dmg"
        package.make_image(content, image)
        with package.attached(image) as volume:
            yield "image", volume / "BookWeave.app"
        closed = folder / "closed"
        self.install_older(program, closed / "BookWeave.app")
        closed.chmod(0o555)
        yield "closed", closed / "BookWeave.app"
        closed.chmod(0o755)


class Windows(window_check.Windows):
    def install_older(self, program, goal):
        shutil.rmtree(goal, ignore_errors=True)
        goal.mkdir(parents=True)
        shutil.copyfile(program, goal / "bookweave.exe")
        for name in ("LICENSE.txt", "licences.txt"):
            (goal / name).write_text("older", encoding="utf-8")

    def prepare(self):
        self.dark(False)

    def downloaded(self):
        pass

    def whole(self):
        licence = (self.app / "LICENSE.txt").read_bytes() == (ROOT / "LICENSE").read_bytes()
        expect("the licence is new too", licence, True)
        return sorted(path.name for path in self.app.iterdir() if path.name.startswith(STAGE))

    def closed_places(self, program, folder):
        """A temporary folder, as when it is opened inside the ZIP; then one that may not be changed."""
        goal = Path(tempfile.mkdtemp()) / "BookWeave"
        self.install_older(program, goal)
        yield "temporary", goal
        goal = Path.home() / "Closed" / "BookWeave"
        self.install_older(program, goal)
        user = os.environ["USERNAME"]
        read("icacls", goal, "/deny", f"{user}:(AD,WD)")
        try:
            (goal / "probe").mkdir()
        except PermissionError:
            pass
        else:
            # Git's Bash gives what it starts a right that passes over such a rule.
            raise RuntimeError("the folder is not closed: " + read("icacls", goal) + read("whoami", "/priv"))
        yield "closed", goal
        read("icacls", goal, "/remove:d", user)


def main():
    if os.environ.get("GITHUB_ACTIONS") != "true":
        sys.exit("This installs, and changes what starts with the computer, so it runs only on GitHub's machines.")
    system = {"Darwin": Mac, "Windows": Windows}[platform.system()]()
    finished = next((ROOT / "dist").glob(system.package))
    version = re.search(r'^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    work = Path(tempfile.mkdtemp(dir=ROOT / "target"))
    program = shutil.copy2(older(work / "sources"), work)
    for folder in (system.app, system.other_place, system.data):
        shutil.rmtree(folder, ignore_errors=True)
    system.prepare()
    system.close_browser()
    github = GitHub(version, finished)

    def call(path, method="GET", body=None):
        about = json.loads((system.data / "server.json").read_text(encoding="utf-8"))
        request = urllib.request.Request(about["address"] + path, method=method, data=body,
                                         headers={"Authorization": f"Bearer {about['token']}"})
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with opener.open(request, timeout=20) as answer:
            return json.load(answer)

    def running_version():
        try:
            return call("/api/status")["version"]
        except (OSError, ValueError):
            return None

    def find(pattern):
        return next((one for one in system.controls() if re.search(pattern, one[2])), None)

    def see(pattern):
        return until(f"{pattern} on the page", lambda: find(pattern))

    def press(pattern):
        def found():
            return next((one for one in system.controls()
                         if re.search(pattern, one[2]) and re.search("Button|Hyperlink|Link", one[1])), None)
        until(f"{pattern} pressed", lambda: (one := found()) and system.press_control(one))

    def start(anew=True):
        if not anew:
            system.start_by_user()
            return until("the window", system.window)
        (system.data / "server.json").unlink(missing_ok=True)
        system.start_by_user()
        until("the window", system.window)
        until("the older version", lambda: running_version() == OLDER)

    def menu(title=None, name=None):
        system.open_menu()
        items = system.items()
        if name:
            system.picture(PICTURES / f"{name}.png")
        if title:
            system.press(title)
            time.sleep(1.5)
        else:
            system.close_menu()
            time.sleep(0.5)
        return items

    def quit_program():
        menu(QUIT)
        until("the end of the program", lambda: not system.running())

    def tick():
        return next(tick for title, tick in menu().items() if TITLE.match(title))

    def update_to_the_new_one():
        press(UPDATE)
        until("the new version", lambda: running_version() == version)
        until("its window", system.window)
        until("the end of the old files", lambda: system.whole() == [])
        expect("the version that runs", running_version(), version)

    try:
        system.install_older(program, system.app)
        start()
        see(UPDATE)
        call("/api/files", "POST", window_check.work(9000003, "Lamp of the harbour").encode())
        menu(TITLE)
        system.picture_of_window(PICTURES / "update-button.png")
        items = menu(name="update-menu")
        expect("the menu says so", any(NEWER.match(name) for name in items), True)
        expect("starts with the computer", tick(), True)
        expect("asked before the press", [path for path, _ in github.asked], ["/list"])

        notices = notice_check.try_older(system, call, start, quit_program, see)

        press(UPDATE)
        see("not the published one|отличается от опубликованного")
        system.picture_of_window(PICTURES / "update-wrong-sum.png")
        expect("the version after a wrong checksum", running_version(), OLDER)
        expect("left beside the program", [p for p in system.app.parent.rglob(STAGE)], [])
        press("^(Close|Закрыть)$")
        github.damaged = False
        update_to_the_new_one()
        time.sleep(2)
        system.picture_of_window(PICTURES / "update-done.png")
        see("Lamp of the harbour")
        print("ok: the works are there")
        expect("starts with the computer after the update", tick(), True)
        print(system.noted())
        for path, headers in github.asked:
            expect(f"headers for {path}", headers, {
                "host": "{}:{}".format(*ADDRESS), "user-agent": f"BookWeave/{OLDER}", "accept": "*/*",
                "accept-encoding": "gzip"})
        menu(TITLE)
        expect("turned off again", tick(), False)
        quit_program()
        system.start_by_user()
        until("the new version after a start by the user", lambda: running_version() == version)
        notice_check.try_newer(system, notices, call, quit_program,
                               lambda: system.install_older(program, system.app), lambda: system.install_finished(finished))
        quit_program()

        system.install_older(program, system.app)
        system.downloaded()
        start()
        see(UPDATE)
        update_to_the_new_one()
        print("ok: also one that carries the mark of a download")
        quit_program()

        usual = system.app
        for name, place in system.closed_places(program, work / "places"):
            system.app = place
            start()
            press(UPDATE)
            see("cannot update itself|cannot replace itself|cannot change the folder|обновить себя не может|не может заменить себя|не может изменить папку")
            system.picture_of_window(PICTURES / f"update-{name}.png")
            expect("the version stays", running_version(), OLDER)
            expect("a browser before the press", system.browser(), False)
            press("^(Open the download page|Открыть страницу загрузки)")
            until("the browser with the page", system.browser)
            time.sleep(2)
            system.close_browser()
            press("^(Close|Закрыть)$")
            quit_program()
            print(f"ok: {name}")
        system.app = usual
    except Exception:
        system.picture(PICTURES / "update-failure.png")
        for one in system.controls()[:80]:
            print(one)
        print(github.asked)
        print("version:", running_version())
        raise
    finally:
        # Only there for the trial.
        shutil.rmtree(work / "sources", ignore_errors=True)


if __name__ == "__main__":
    sys.stdout.reconfigure(line_buffering=True, encoding="utf-8")
    main()
