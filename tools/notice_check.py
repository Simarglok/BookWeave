"""The notifications about new chapters, for tools/update_check.py: real ones, on GitHub's machines.

Nothing asks a site. The older program, which that script builds for itself, can be told of a new
chapter (feature `update-test`), and the works that it follows are not due for a check. The finished
package cannot be told: there the permission is looked at, and what it makes of news the older one
has left: on Windows a notification, which is pressed, on macOS the dot. Pictures go to dist/pictures/notice-*.png.
"""
import ctypes
import json
import os
import re
import sqlite3
import subprocess
import tempfile
import time
from pathlib import Path

import window_check
from startup_check import PICTURES, expect, read, until

WORKS = {9000100 + n: title for n, title in enumerate((
    "Anchor", "Beacon", "Соль на маяке", "Current", "Driftwood", "Ebb", "Foghorn", "Тихая вода"))}
FIRST, SECOND = 9000107, 9000102


class Mac:
    """Through the process that shows notifications."""
    TOOL = """
        import AppKit
        func get(_ e: AXUIElement, _ name: String) -> AnyObject? {
            var value: AnyObject?
            return AXUIElementCopyAttributeValue(e, name as CFString, &value) == .success ? value : nil
        }
        func all(_ e: AXUIElement, _ found: inout [AXUIElement]) {
            found.append(e)
            for child in get(e, "AXChildren") as? [AXUIElement] ?? [] { all(child, &found) }
        }
        // PID: what is shown. PID TEXT: the middle of this text and the window around it.
        // PID TEXT ACTION: does it to the one with this text.
        let words = CommandLine.arguments
        let app = AXUIElementCreateApplication(pid_t(words[1])!)
        var found: [AXUIElement] = []
        for window in get(app, "AXWindows") as? [AXUIElement] ?? [] { all(window, &found) }
        func area(_ e: AXUIElement) -> CGRect? {
            guard let at = get(e, "AXPosition"), let size = get(e, "AXSize") else { return nil }
            var corner = CGPoint.zero, extent = CGSize.zero
            AXValueGetValue(at as! AXValue, .cgPoint, &corner)
            AXValueGetValue(size as! AXValue, .cgSize, &extent)
            return CGRect(origin: corner, size: extent)
        }
        if words.count == 3 {
            // A hint at the icon is a window too.
            for around in get(app, "AXWindows") as? [AXUIElement] ?? [] {
                var inside: [AXUIElement] = []
                all(around, &inside)
                guard let one = inside.first(where: { get($0, "AXValue") as? String == words[2] }),
                    let text = area(one), let window = area(around) else { continue }
                print([text.midX, text.midY, window.minX, window.minY, window.maxX, window.maxY].map { "\\(Int($0))" }.joined(separator: " "))
                break
            }
            exit(0)
        }
        for one in found where (get(one, "AXSubrole") as? String ?? "").hasPrefix("AXNotificationCenter") {
            let text = (get(one, "AXDescription") as? String ?? "").replacingOccurrences(of: "\\n", with: " / ")
            if words.count == 2 { print(text); continue }
            guard text.contains(words[2]) else { continue }
            var names: CFArray?
            AXUIElementCopyActionNames(one, &names)
            for name in names as? [String] ?? [] {
                var about: CFString?
                AXUIElementCopyActionDescription(one, name as CFString, &about)
                if name == words[3] || about as String? == words[3] {
                    AXUIElementPerformAction(one, name as CFString)
                    print("done")
                    exit(0)
                }
            }
        }
        """

    def __init__(self, system):
        self.system = system
        source = Path(tempfile.mkdtemp()) / "notices.swift"
        source.write_text(self.TOOL)
        self.tool = source.with_suffix("")
        subprocess.run(["swiftc", source, "-o", self.tool], check=True)
        # GitHub has switched off what shows them.
        agent = f"gui/{os.getuid()}/com.apple.notificationcenterui.agent"
        read("launchctl", "enable", agent)
        read("launchctl", "bootstrap", f"gui/{os.getuid()}",
             "/System/Library/LaunchAgents/com.apple.notificationcenterui.plist", check=False)
        read("launchctl", "kickstart", agent, check=False)
        self.process = until("the notification centre",
                             lambda: read("pgrep", "-x", "NotificationCenter", check=False).split())[0]

    def shown(self):
        return [text for text in read(self.tool, self.process).splitlines()
                if "BookWeave" in text and not text.startswith("Login Item")]

    def act(self, text, action):
        expect(f"{action} on {text!r}", read(self.tool, self.process, text, action).strip(), "done")

    def press(self, text):
        self.act(text, "AXPress")

    def allow(self, settings):
        expect("before the question", settings()["system"], "unasked")
        self.system.close_message()
        until("the question of macOS", self.shown)
        time.sleep(1)
        self.system.picture(PICTURES / "notice-question.png")
        self.act("BookWeave", "Allow")

    def place(self, text):
        return read(self.tool, read("pgrep", "-x", "BookWeave").split()[0], text)

    def nothing_left(self):
        pass


class Windows:
    KEY = r"Software\Classes\AppUserModelId\Simarglok.BookWeave"

    def __init__(self, system):
        self.system = system
        system.user.GetForegroundWindow.restype = ctypes.c_void_p
        # "Do not disturb" is on at GitHub. Its button has the focus when the centre opens, but
        # does not always take the key.
        def disturbs():
            centre = self.centre()
            on = "Do not disturb is on" in self.texts(centre)
            if on:
                self.key(0x20)
                time.sleep(1)
            self.key(0x1B)
            time.sleep(1)
            return not on

        until("the end of Do not disturb", disturbs)

    def key(self, *keys):
        for key in keys:
            self.system.user.keybd_event(key, 0, 0, 0)
        for key in reversed(keys):
            self.system.user.keybd_event(key, 0, 2, 0)

    def centre(self):
        """It takes the focus."""
        self.key(0x5B, 0x4E)
        time.sleep(2)
        return self.system.user.GetForegroundWindow()

    def banner(self):
        return self.system.user.FindWindowW("Windows.UI.Core.CoreWindow", "New notification")

    def texts(self, window):
        if not window:
            return []
        return read("powershell", "-NoProfile", "-Command", self.system.FIND % window + """
            foreach ($one in $all) { $one.Current.Name -replace '\\s+', ' ' }""", check=False).splitlines()

    def shown(self, window=None):
        texts = self.texts(window or self.banner())
        return [" / ".join(texts)] if "BookWeave" in " ".join(texts) else []

    def press(self, text, window=None):
        window = window or self.banner()
        place = self.system.powershell(self.system.FIND % window + f"""
            foreach ($one in $all) {{ if ($one.Current.Name -like '*{text}*') {{ $found = $one }} }}
            $area = $found.Current.BoundingRectangle
            "$([int]($area.X + $area.Width / 2)) $([int]($area.Y + $area.Height / 2))" """).split()
        print("the notification:", place)
        self.system.user.SetCursorPos(*map(int, place))
        time.sleep(0.3)
        self.system.user.mouse_event(0x2, 0, 0, 0, 0)
        self.system.user.mouse_event(0x4, 0, 0, 0, 0)
        # Windows keeps a banner for as long as the mouse is on it.
        time.sleep(0.5)
        self.system.user.SetCursorPos(300, 300)

    def place(self, text):
        return self.system.powershell(self.system.FIND % self.system.window() + f"""
            foreach ($one in $all) {{ if ($one.Current.Name -eq '{text}') {{ $found = $one; break }} }}
            if ($found) {{
                $a = $found.Current.BoundingRectangle; $w = $window.Current.BoundingRectangle
                "$([int]($a.X + $a.Width / 2)) $([int]($a.Y + $a.Height / 2)) $([int]$w.Left) $([int]$w.Top) $([int]$w.Right) $([int]$w.Bottom)"
            }}""")

    def allow(self, settings):
        """Windows asks nobody."""
        expect("the system", settings()["system"], "allowed")
        self.system.close_message()

    def registered(self):
        import winreg
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, self.KEY) as key:
                return winreg.QueryValueEx(key, "IconUri")[0]
        except FileNotFoundError:
            return None

    def nothing_left(self):
        until("the entry of Windows has gone", lambda: not self.registered())
        until("the picture for it has gone", lambda: not (self.system.data / "notification.png").exists())


def follow(folder):
    """The works are followed, and none is due for a check: no request goes to a site."""
    with sqlite3.connect(folder / "bookweave.db") as db:
        later = int(time.time() * 1000) + 20 * 3_600_000
        for number in WORKS:
            db.execute("""INSERT OR REPLACE INTO follows (site, id, followed, wanted_at, lang, retry_at, tries, next_check,
                damaged_details, damaged_chapters, problem_detail) VALUES ('ao3', ?, 1, 0, 'ru', 0, 0, ?, 0, '', '')""",
                       (str(number), later))
    db.close()


def in_sight(notices, text):
    x, y, left, top, right, bottom = map(int, notices.place(text).split() or [0] * 6)
    return left < x < right and top < y < bottom


def try_older(system, call, start, quit_program, see):
    """With the program that can be told of news. It runs, and its window is open."""
    notices = {"Mac": Mac, "Windows": Windows}[type(system).__name__](system)

    def settings():
        return call("/api/settings")["notifications"]

    def news(number):
        call(f"/api/news/ao3/{number}", "POST")

    def announced(number, about=""):
        """Sends news of "Тихая вода" and waits for the banner. Windows does not always show one on GitHub's machines,
        though it has the notification: then the reader looks, and there are news once more.
        They may come in another language: the page has told its own by then."""
        def right(text):
            return "Тихая вода" in text and re.search(about, text)

        for attempt in range(1, 4):
            news(number)
            end = time.monotonic() + 15
            while time.monotonic() < end:
                if said := [text for text in notices.shown() if right(text)]:
                    return print("ok: a notification:", said)
                time.sleep(0.3)
            if not isinstance(notices, Windows):
                break
            centre = notices.centre()
            system.picture(PICTURES / f"notice-no-banner-{attempt}.png")
            expect("without a banner, but in the centre", bool(right(" ".join(notices.texts(centre)))), True)
            notices.key(0x1B)
            print(f"no banner, attempt {attempt} of 3")
            start(anew=False)
            close_window()
        raise RuntimeError("no banner")

    def close_window():
        system.close_window()
        until("the window has closed", lambda: not system.window())

    for number, title in WORKS.items():
        call("/api/files", "POST", window_check.work(number, title).encode())
    quit_program()
    follow(system.data)
    start()
    call("/api/settings?language=ru", "POST")
    see("Тихая вода")
    expect("the last work of the list in sight", in_sight(notices, "Тихая вода"), False)

    close_window()
    until("the message about the permission", system.message)
    time.sleep(1)
    system.picture(PICTURES / "notice-why.png")
    notices.allow(settings)
    until("the permission", lambda: settings()["system"] == "allowed")

    announced(FIRST, "Вышла новая глава|A new chapter is out")
    time.sleep(1)
    system.picture(PICTURES / "notice-one.png")
    expect("no window by itself", bool(system.window()), False)
    notices.press("Тихая вода")
    until("the window after the press", system.window)
    see("Тихая вода")
    until("the work in sight", lambda: in_sight(notices, "Тихая вода"))
    system.picture(PICTURES / "notice-pressed.png")
    until("the notification has gone", lambda: not notices.shown())

    # The window is in front.
    news(SECOND)
    time.sleep(4)
    expect("notifications beside the open window", notices.shown(), [])

    close_window()
    announced(FIRST)
    news(SECOND)
    if isinstance(notices, Windows):
        # In the banner that is still there. macOS moves it to its notification centre.
        until("both works in it", lambda: any(re.search("(в|in) 2 (работах|works)", text) for text in notices.shown()))
        print("ok: the banner tells of both works")
    else:
        time.sleep(3)
    system.picture(PICTURES / "notice-two.png")
    expect("the list that is kept", [work["id"] for work in json.loads(
        (system.data / "unread.json").read_text(encoding="utf-8"))["works"]], [str(FIRST), str(SECOND)])

    began = time.monotonic()
    start(anew=False)
    until("nothing is shown beside the window", lambda: not notices.shown())
    print(f"ok: gone after {time.monotonic() - began:.1f} s")
    close_window()
    announced(FIRST)
    expect("switched off", call("/api/settings?notifications=no", "POST")["notifications"]["on"], False)
    notices.nothing_left()
    began = time.monotonic()
    until("nothing is shown any more", lambda: not notices.shown())
    print(f"ok: gone after {time.monotonic() - began:.1f} s")
    news(FIRST)
    time.sleep(3)
    expect("notifications after that", notices.shown(), [])
    system.picture(PICTURES / "notice-only-the-dot.png")
    call("/api/settings?notifications=yes", "POST")
    start(anew=False)
    expect("the list after the window was open", (system.data / "unread.json").exists(), False)
    return notices


def try_newer(system, notices, call, quit_program, older, finished):
    """With the finished package, which has just replaced the older program."""
    expect("the permission after the update", call("/api/settings")["notifications"], {"on": True, "system": "allowed"})
    quit_program()
    if isinstance(notices, Windows):
        works = [{"site": "ao3", "id": str(FIRST), "title": WORKS[FIRST], "new": 2}]
        (system.data / "unread.json").write_text(json.dumps({"works": works}), encoding="utf-8")
        subprocess.Popen([system.app / "bookweave.exe", "--at-login"])
        until("the server", lambda: call_or_none(call))
        until("the entry of Windows", notices.registered)
        time.sleep(3)
        expect("a banner for old news", notices.shown(), [])
        centre = notices.centre()
        system.picture(PICTURES / "notice-finished.png")
        expect("put back in the centre", bool(notices.shown(centre)), True)
        notices.press("Тихая вода", centre)
    else:
        # The older one leaves a notification and ends. A press starts it.
        older()
        read("open", "-g", system.app)
        until("the older one", lambda: call_or_none(call))

        def leave_one():
            # The server answers before the window is there, and a key pressed too early is lost.
            until("the window before it is closed", system.window)
            system.close_window()
            until("the window has closed", lambda: not system.window())
            call(f"/api/news/ao3/{FIRST}", "POST")
            until("its notification", notices.shown)
            quit_program()

        leave_one()
        notices.press("Тихая вода")
        until("the window after a press without the program", system.window)
        until("the work in sight", lambda: in_sight(notices, "Тихая вода"))
        print("ok: a press starts the program")
        # macOS takes the notification away with the application. The finished one still has the dot.
        leave_one()
        finished()
        system.start_by_system()
        until("the finished program", lambda: call_or_none(call))
        time.sleep(3)
        system.picture(PICTURES / "notice-finished.png")
        expect("the news are kept", (system.data / "unread.json").exists(), True)
        system.start_by_user()
    until("the window of the finished program", system.window)
    if isinstance(notices, Windows):
        until("the work in sight", lambda: in_sight(notices, "Тихая вода"))
        print("ok: the finished program hears of a press")
    system.picture(PICTURES / "notice-finished-pressed.png")
    until("the list is empty", lambda: not (system.data / "unread.json").exists())


def call_or_none(call):
    try:
        return call("/api/status")
    except (OSError, ValueError):
        return None
