#!/usr/bin/env python3
"""Tries the window of the finished package, as a user would: through its controls.

    python3 -B tools/window_check.py

It adds an invented work with the chooser of the system and by dropping a file, saves a book, opens a
link, closes the window and opens it again. It takes the mouse and the keyboard, fills the folder for
downloads and closes browsers, so it runs only on GitHub's machines, after tools/package.py and
tools/startup_check.py. Pictures of the window go to dist/pictures/.
"""
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path

import startup_check
from startup_check import PICTURES, QUIT, ROOT, expect, read, until

LIST = re.compile("My books|Мои книги")
HELP_TITLE = re.compile("^(Help|Помощь)$")


def work(number, title):
    """A download as AO3 builds it, with an invented work."""
    words = " ".join(f"word{number}-{n}" for n in range(80))
    return f"""<!DOCTYPE html><html><head><title>x</title></head><body>
<div id="preface"><h2 class="toc-heading">Preface</h2>
<p class="message"><b>{title}</b><br />Posted originally on the <a href="https://archiveofourown.org/">Archive of Our Own</a> at <a href="https://archiveofourown.org/works/{number}">https://archiveofourown.org/works/{number}</a>.</p>
<div class="meta"><dl class="tags"><dt>Language:</dt><dd>Русский</dd><dt>Stats:</dt>
<dd>Published: 2026-01-31 Updated: 2026-12-20 Words: 1 Chapters: 1/?</dd></dl>
<h1>{title}</h1><div class="byline">by <a rel="author" href="https://archiveofourown.org/users/a/pseuds/a">ink_otter</a></div></div></div>
<div id="chapters" class="userstuff"><div class="meta group"><h2 class="heading">1. Pier</h2></div>
<div class="userstuff"><p>{words}</p></div></div>
<div id="afterword"><h2 class="toc-heading">Afterword</h2></div></body></html>"""


class Mac(startup_check.Mac):
    bundle = "io.github.simarglok.bookweave"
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
        let words = CommandLine.arguments.dropFirst()
        let pid = pid_t(words.first!)!
        let app = AXUIElementCreateApplication(pid)
        var found: [AXUIElement] = []
        for window in get(app, "AXWindows") as? [AXUIElement] ?? [] { all(window, &found) }
        for (number, one) in found.enumerated() {
            let names = ["AXTitle", "AXDescription", "AXValue"].map { get(one, $0) as? String ?? "" }
            let name = (names.first { !$0.isEmpty } ?? "").replacingOccurrences(of: "\\n", with: " ")
            if words.count > 3 {
                // The page may have changed since the numbers were given: only with the right name.
                let all = Array(words)
                if "\\(number)" == all[2], name == all[3] {
                    AXUIElementPerformAction(one, "AXPress" as CFString)
                    print("pressed")
                }
                continue
            }
            if words.count > 2 {
                // The middle of the picture with this name.
                guard get(one, "AXRole") as? String == "AXImage", names.contains(words.last!)
                    || get(one, "AXFilename") as? String == words.last!,
                    let at = get(one, "AXPosition"), let size = get(one, "AXSize") else { continue }
                var corner = CGPoint.zero, extent = CGSize.zero
                AXValueGetValue(at as! AXValue, .cgPoint, &corner)
                AXValueGetValue(size as! AXValue, .cgSize, &extent)
                print(Int(corner.x + extent.width / 2), Int(corner.y + extent.height / 2))
                continue
            }
            print(number, get(one, "AXRole") as? String ?? "", name, separator: "\\t")
        }
        """

    def __init__(self):
        source = Path(tempfile.mkdtemp()) / "controls.swift"
        source.write_text(self.TOOL)
        self.tool = source.with_suffix("")
        subprocess.run(["swiftc", source, "-o", self.tool], check=True)

    def ask(self, *what):
        pid = subprocess.run(["pgrep", "-x", "BookWeave"], stdout=subprocess.PIPE, encoding="utf-8").stdout.split()
        return read(self.tool, *pid[:1], *what, check=False)

    def controls(self):
        """Number, kind and name of everything in the windows."""
        return [line.split("\t") for line in self.ask().splitlines() if line.count("\t") == 2]

    def press_control(self, one):
        """False when the page has changed since this control was found."""
        return "pressed" in self.ask("press", one[0], one[2])

    def keys(self, text):
        read("osascript", "-e", f'tell application "System Events" to {text}')

    def choose(self, path):
        until("the chooser", lambda: int(self.script("return count of windows")) > 1)
        time.sleep(1)
        self.keys('keystroke "g" using {command down, shift down}')
        time.sleep(2)
        self.keys(f'keystroke "{path}"')
        time.sleep(2)
        self.keys("key code 36")
        time.sleep(2)
        self.keys("key code 36")

    def drop(self, path):
        """Out of the Finder."""
        self.script("set position of window 1 to {380, 60}\nset size of window 1 to {620, 640}")
        read("osascript", "-e", f"""
            tell application "Finder"
                activate
                set there to POSIX file "{path.parent}" as alias
                set w to make new Finder window to there
                set current view of w to icon view
                set bounds of w to {{20, 60, 360, 400}}
                delay 2
            end tell""")
        self.picture(PICTURES / "before-drop.png")
        place = read(self.tool, read("pgrep", "-x", "Finder").split()[0], "place", path.name)
        print("the file in the Finder:", place)
        x, y = place.split()[:2]
        read("osascript", "-l", "JavaScript", "-e", """
            ObjC.import('CoreGraphics');
            function run([x, y, a, b]) {
                const at = (kind, x, y) => {
                    const event = $.CGEventCreateMouseEvent($(), kind, $.CGPointMake(x, y), $.kCGMouseButtonLeft);
                    $.CGEventPost($.kCGHIDEventTap, event);
                    delay(0.05);
                };
                [x, y, a, b] = [x, y, a, b].map(Number);
                at($.kCGEventMouseMoved, x, y);
                at($.kCGEventLeftMouseDown, x, y);
                delay(0.4);
                for (let i = 1; i <= 30; i++)
                    at($.kCGEventLeftMouseDragged, x + (a - x) * i / 30, y + (b - y) * i / 30);
                delay(1);
                at($.kCGEventLeftMouseUp, a, b);
            }""", x, y, "690", "450")

    def close_window(self):
        self.script("set frontmost to true")
        time.sleep(1)
        self.keys('keystroke "w" using command down')

    def message(self):
        """A message of the program stands in a window of the system."""
        return "true" in read("osascript", "-e", 'tell application "System Events" to return '
                              '(exists process "UserNotificationCenter") and '
                              '(count of windows of process "UserNotificationCenter") > 0', check=False)

    def close_message(self):
        read("osascript", "-e", 'tell application "System Events" to tell process "UserNotificationCenter" to '
             'click button 1 of window 1')

    def in_dock(self):
        return "false" in read("osascript", "-e", 'tell application "System Events" to return '
                               'background only of process "BookWeave"')

    def page_processes(self):
        """Those that show pages. macOS starts them for each program that asks; none ran before."""
        return len(read("pgrep", "-f", "com.apple.WebKit.WebContent", check=False).split())

    def russian(self, dark):
        read("defaults", "write", self.bundle, "AppleLanguages", "-array", "ru")
        self.dark(dark)

    def dark(self, on):
        read("osascript", "-e", 'tell application "System Events" to tell appearance preferences to '
             f"set dark mode to {str(on).lower()}")

    def picture_of_window(self, goal):
        self.script("set frontmost to true\nset position of window 1 to {60, 60}\nset size of window 1 to {900, 660}")
        time.sleep(1.5)
        read("screencapture", "-x", "-R", "40,40,940,700", goal)


class Windows(startup_check.Windows):
    FIND = """
        Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
        [Console]::OutputEncoding = [Text.Encoding]::UTF8
        $window = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]%d)
        $all = $window.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition)
        """

    def powershell(self, script):
        return read("powershell", "-NoProfile", "-Command", script)

    def controls(self):
        """A place, a kind and a name of everything in the window."""
        if not (window := self.window()):
            return []
        said = self.powershell(self.FIND % window + """
            foreach ($one in $all) {
                $about = $one.Current
                $area = $about.BoundingRectangle
                $id = ($one.GetRuntimeId() -join '.')
                "$id`t$($about.ControlType.ProgrammaticName)`t$($about.Name -replace '\\s+', ' ')"
            }""")
        return [line.split("\t") for line in said.splitlines() if line.count("\t") == 2]

    def act(self, number, what):
        self.powershell(self.FIND % self.window() + f"""
            foreach ($one in $all) {{ if (($one.GetRuntimeId() -join '.') -eq '{number}') {{ {what}; break }} }}""")

    def press_control(self, one):
        """Here the number belongs to the control for as long as it is there."""
        self.act(one[0], """
            $way = $null
            if ($one.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$way)) { $way.Invoke() }
            elseif ($one.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$way)) { $way.Expand() }
            else { throw 'it cannot be pressed' }""")
        return True

    def keys(self, text):
        self.powershell("Add-Type -AssemblyName System.Windows.Forms; "
                        f"[System.Windows.Forms.SendKeys]::SendWait('{text}')")

    def choose(self, path):
        # The title is that of the system: "Open".
        until("the chooser", lambda: self.user.FindWindowW("#32770", "Open"))
        time.sleep(1)
        self.keys(str(path))
        time.sleep(1)
        self.keys("{ENTER}")

    def drop(self, path):
        """Out of the File Explorer."""
        subprocess.run(["explorer.exe", path.parent])
        name = path.parent.name
        explorer = until("the File Explorer", lambda: self.user.FindWindowW("CabinetWClass", None))
        time.sleep(3)
        self.user.MoveWindow(explorer, 0, 0, 480, 700, True)
        self.user.MoveWindow(self.window(), 490, 0, 530, 700, True)
        time.sleep(2)
        self.picture(PICTURES / "before-drop.png")
        said = self.powershell(self.FIND % explorer + f"""
            foreach ($one in $all) {{
                if ($one.Current.Name -like '{path.stem}*' -and $one.Current.ControlType.ProgrammaticName -match 'ListItem') {{
                    $area = $one.Current.BoundingRectangle
                    "$([int]($area.X + 40)) $([int]($area.Y + $area.Height / 2))"; break
                }}
            }}""").split()
        if len(said) != 2:
            raise RuntimeError(f"{path.name} is not to be seen in {name}")
        x, y = map(int, said)
        self.user.SetCursorPos(x, y)
        time.sleep(0.3)
        self.user.mouse_event(0x2, 0, 0, 0, 0)
        time.sleep(0.4)
        for i in range(1, 31):
            self.user.SetCursorPos(x + (750 - x) * i // 30, y + (450 - y) * i // 30)
            self.user.mouse_event(0x1, 1, 0, 0, 0)
            time.sleep(0.05)
        time.sleep(1)
        self.user.mouse_event(0x4, 0, 0, 0, 0)
        time.sleep(1)
        self.user.PostMessageW(explorer, 0x10, 0, 0)

    def close_window(self):
        # What the cross of the window sends: WM_SYSCOMMAND, SC_CLOSE.
        self.user.PostMessageW(self.window(), 0x112, 0xF060, 0)

    def in_dock(self):
        return bool(self.window())

    def page_processes(self):
        said = self.powershell("@(Get-CimInstance Win32_Process -Filter \"Name = 'msedgewebview2.exe'\" | "
                               "Where-Object CommandLine -like '*BookWeave*').Count")
        return int(said)

    def russian(self, dark):
        self.dark(dark)

    def dark(self, on):
        import winreg
        key = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, key) as key:
            for name in ("AppsUseLightTheme", "SystemUsesLightTheme"):
                winreg.SetValueEx(key, name, 0, winreg.REG_DWORD, int(not on))

    def picture_of_window(self, goal):
        self.user.MoveWindow(self.window(), 40, 20, 920, 700, True)
        self.user.SetForegroundWindow(self.window())
        time.sleep(1.5)
        self.picture(goal)


def main():
    if os.environ.get("GITHUB_ACTIONS") != "true":
        sys.exit("This takes the mouse and closes browsers, so it runs only on GitHub's machines.")
    system = {"Darwin": Mac, "Windows": Windows}[platform.system()]()
    package = next((ROOT / "dist").glob(system.package))
    PICTURES.mkdir(exist_ok=True)
    for folder in (system.app, system.other_place, system.data):
        shutil.rmtree(folder, ignore_errors=True)
    system.app.parent.mkdir(exist_ok=True)
    system.install(package)
    files = Path(tempfile.mkdtemp(prefix="works")).resolve()
    downloads = Path.home() / "Downloads"

    def find(pattern, kind=""):
        pattern = re.compile(pattern) if isinstance(pattern, str) else pattern
        return next((one for one in system.controls() if kind in one[1] and pattern.search(one[2])), None)

    def see(pattern, kind=""):
        return until(f"{pattern} on the page", lambda: find(pattern, kind))

    def press(pattern, kind=""):
        until(f"{pattern} pressed", lambda: system.press_control(see(pattern, kind)))

    def quit_program():
        system.open_menu()
        system.press(QUIT)
        until("the end of the program", lambda: not system.running())

    def open_window():
        system.start_by_user()
        until("the window", system.window)
        see(LIST)

    try:
        system.close_browser()
        open_window()
        print("ok: the window shows the page")
        expect("in the Dock or the task bar", system.in_dock(), True)
        system.picture(PICTURES / "window.png")

        chosen, dropped = files / "chosen.html", files / "dropped.html"
        chosen.write_text(work(9000001, "Dr. Lamp: the tide"), encoding="utf-8")
        press("Add a file|Добавить файл", "Button")
        system.choose(chosen)
        see("Dr. Lamp: the tide", "")
        print("ok: a file from the chooser")
        chosen.unlink()
        dropped.write_text(work(9000002, "Quiet water"), encoding="utf-8")
        system.drop(dropped)
        see("Quiet water")
        print("ok: a dropped file")

        press("(Download EPUB|Скачать EPUB).*Lamp", "Button")
        book = downloads / "Dr. Lamp the tide - ink_otter.epub"
        until("the book in the folder for downloads", book.is_file)
        expect("a whole EPUB", zipfile.ZipFile(book).testzip(), None)
        press("Show the file|Показать файл", "Button")
        time.sleep(3)
        system.picture(PICTURES / "file-shown.png")

        press("^(Help|Помощь)$", "")
        press("Open all answers|Открыть все ответы", "Button")
        expect("a browser before the link", system.browser(), False)
        press("releases page of BookWeave|Страница выпусков BookWeave|BookWeave.*releases")
        until("the browser with the link", system.browser)
        time.sleep(2)
        system.close_browser()
        see(HELP_TITLE)
        print("ok: a link opens in the browser, and the window stays on its page")

        system.close_window()
        until("the window has closed", lambda: not system.window())
        until("the message that the program goes on", system.message)
        system.picture(PICTURES / "closed.png")
        system.close_message()
        expect("the program goes on", system.running(), True)
        expect("in the Dock or the task bar", system.in_dock(), False)
        until("the page has gone from memory", lambda: system.page_processes() == 0)
        open_window()
        see("Quiet water")
        system.close_window()
        until("the window has closed", lambda: not system.window())
        time.sleep(3)
        expect("the message comes only once", bool(system.message()), False)
        quit_program()

        for dark in (False, True):
            system.russian(dark)
            open_window()
            if find("^Settings$", "Button"):
                # Windows itself stays in English here, so the language is chosen on the page.
                press("^Settings$", "Button")
                box = see("^Language", "ComboBox")
                system.act(box[0], "$one.SetFocus()")
                system.keys("{DOWN}")
                press("^Save$", "Button")
                see("Мои книги")
            system.picture_of_window(PICTURES / f"ru-{'dark' if dark else 'light'}.png")
            quit_program()

        if isinstance(system, Windows):
            # Here is no WebView2: so it looks for it in an empty folder.
            os.environ["WEBVIEW2_BROWSER_EXECUTABLE_FOLDER"] = tempfile.mkdtemp()
            system.close_browser()
            system.start_by_user()
            until("the browser in place of the window", system.browser)
            until("the message about WebView2", system.message)
            time.sleep(2)
            system.picture(PICTURES / "no-webview2.png")
            expect("no window without WebView2", bool(system.window()), False)
            system.close_message()
            quit_program()
    except Exception:
        system.picture(PICTURES / "window-failure.png")
        for one in system.controls()[:80]:
            print(one)
        raise


if __name__ == "__main__":
    sys.stdout.reconfigure(line_buffering=True, encoding="utf-8")
    main()
