#!/usr/bin/env python3
"""Tries "Start with the computer" with the finished package, as a user would: through the menu.

    python3 -B tools/startup_check.py

It changes what starts with the computer and closes browsers, so it runs only on GitHub's machines,
after tools/package.py. A restart cannot be tried there: how the system starts the program is
imitated, with the command of the registry on Windows and the opening event of a login item on macOS.
Pictures of the menu go to dist/pictures/.
"""
import ctypes
import json
import os
import platform
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path
from urllib.parse import unquote

from package import copy_from_image

ROOT = Path(__file__).resolve().parent.parent
PICTURES = ROOT / "dist" / "pictures"
TITLE = re.compile("Start with the computer|Запускать вместе с компьютером")
QUIT = re.compile("Quit|Завершить")
SECONDS = 40
# Long enough for a window that should not open.
QUIET = 6


def read(*command, check=True):
    done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding="utf-8",
                          errors="replace", timeout=SECONDS)
    if check and done.returncode:
        raise RuntimeError(f"{command[0]} failed: {done.stdout}")
    return done.stdout


def until(what, find):
    end = time.monotonic() + SECONDS
    while time.monotonic() < end:
        if found := find():
            return found
        time.sleep(0.3)
    raise RuntimeError(f"waited in vain: {what}")


def expect(what, got, want):
    if got != want:
        raise RuntimeError(f"{what}: {got!r} instead of {want!r}")
    print(f"ok: {what}: {got}")


class Mac:
    package = "BookWeave-*.dmg"
    data = Path.home() / "Library" / "Application Support" / "BookWeave"
    browsers = ("Safari", "Google Chrome", "firefox", "Microsoft Edge")
    app = Path("/Applications/BookWeave.app")
    other_place = Path.home() / "Applications" / "BookWeave.app"

    def install(self, package):
        copy_from_image(package, self.app.parent)

    def newer(self):
        """Another version, with another signature."""
        info = self.app / "Contents" / "Info.plist"
        values = plistlib.loads(info.read_bytes())
        values["CFBundleVersion"] = "9.9.9"
        info.write_bytes(plistlib.dumps(values))
        read("codesign", "--force", "--sign", "-", self.app)

    def is_up(self, name):
        return subprocess.run(["pgrep", "-x", name], stdout=subprocess.DEVNULL).returncode == 0

    def running(self):
        return self.is_up("BookWeave")

    def browser(self):
        return any(self.is_up(name) for name in self.browsers)

    def close_browser(self):
        for name in self.browsers:
            subprocess.run(["pkill", "-x", name])

    def window(self):
        return self.running() and self.script("return count of windows").strip() not in ("", "0")

    def start_by_user(self):
        read("open", self.app)

    def start_by_system(self):
        """With the event that a login item gets."""
        read("swift", "-e", """
            import AppKit
            func code(_ name: String) -> OSType { name.utf8.reduce(0) { $0 << 8 + OSType($1) } }
            let event = NSAppleEventDescriptor(eventClass: code("aevt"), eventID: code("oapp"),
                targetDescriptor: nil, returnID: -1, transactionID: 0)
            event.setParam(NSAppleEventDescriptor(enumCode: code("lgit")), forKeyword: code("prdt"))
            let how = NSWorkspace.OpenConfiguration()
            how.appleEvent = event
            let path = URL(fileURLWithPath: CommandLine.arguments.last!)
            NSWorkspace.shared.openApplication(at: path, configuration: how) { _, problem in
                exit(problem == nil ? 0 : 1)
            }
            RunLoop.main.run()
            """, self.app)

    def script(self, text):
        return read("osascript", "-e", f'tell application "System Events" to tell process "BookWeave"\n{text}\nend tell')

    # The menus of the application are another menu bar, before that of the icon.
    def open_menu(self):
        """With the mouse: System Events waits for an answer until the menu has closed."""
        place = self.script("""
            set {x, y} to position of menu bar item 1 of menu bar (count of menu bars)
            set {width, height} to size of menu bar item 1 of menu bar (count of menu bars)
            return ((x + width / 2) as integer as text) & " " & ((y + height / 2) as integer as text)""").split()
        read("osascript", "-l", "JavaScript", "-e", """
            ObjC.import('CoreGraphics');
            function run([x, y]) {
                for (const kind of [$.kCGEventMouseMoved, $.kCGEventLeftMouseDown, $.kCGEventLeftMouseUp]) {
                    const event = $.CGEventCreateMouseEvent($(), kind, $.CGPointMake(+x, +y), $.kCGMouseButtonLeft);
                    $.CGEventPost($.kCGHIDEventTap, event);
                    delay(0.1);
                }
            }""", *place)
        time.sleep(1)

    def items(self):
        """Names and ticks of the open menu."""
        said = self.script("""
            set found to ""
            repeat with one in menu items of menu 1 of menu bar item 1 of menu bar (count of menu bars)
                set found to found & (name of one) & tab & (value of attribute "AXMenuItemMarkChar" of one) & linefeed
            end repeat
            return found""")
        return {name: mark not in ("", "missing value") for name, _, mark in
                (line.partition("\t") for line in said.splitlines()) if name}

    def press(self, title):
        name = next(name for name in self.items() if title.match(name))
        self.script(f'click menu item "{name}" of menu 1 of menu bar item 1 of menu bar (count of menu bars)')

    def close_menu(self):
        read("osascript", "-e", 'tell application "System Events" to key code 53')

    def picture(self, goal):
        read("screencapture", "-x", goal)

    def noted(self):
        """What the system has noted about this program, and nothing about others."""
        said = read("sudo", "-n", "sfltool", "dumpbtm", check=False)
        ours = [part for part in re.split(r"\n\s*#\d+:", said) if "io.github.simarglok.bookweave" in part]
        return "\n".join(re.findall(r"^\s*(?:Disposition|URL|Type|Generation):.*", "\n".join(ours), re.M)) or "nothing"


class Windows:
    package = "BookWeave-*.zip"
    data = Path(os.environ.get("LOCALAPPDATA", "")) / "BookWeave"
    browsers = ("msedge.exe", "chrome.exe", "firefox.exe", "iexplore.exe")
    app = Path.home() / "Book Weave" / "BookWeave"
    other_place = Path.home() / "Другая папка" / "BookWeave"
    RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
    APPROVED = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

    def __init__(self):
        from ctypes import wintypes
        self.user = user = ctypes.WinDLL("user32", use_last_error=True)
        word, handle = wintypes.UINT, wintypes.HWND
        user.FindWindowW.argtypes, user.FindWindowW.restype = [wintypes.LPCWSTR] * 2, handle
        user.PostMessageW.argtypes = [handle, word, wintypes.WPARAM, wintypes.LPARAM]
        user.SendMessageW.argtypes, user.SendMessageW.restype = user.PostMessageW.argtypes, ctypes.c_void_p
        user.IsWindowVisible.argtypes = [handle]
        user.GetMenuItemCount.argtypes = [wintypes.HMENU]
        user.GetMenuStringW.argtypes = [wintypes.HMENU, word, wintypes.LPWSTR, ctypes.c_int, word]
        user.GetMenuState.argtypes = [wintypes.HMENU, word, word]
        user.GetMenuItemRect.argtypes = [handle, wintypes.HMENU, word, ctypes.POINTER(wintypes.RECT)]
        self.Rect = wintypes.RECT
        user.SetProcessDPIAware()

    def install(self, package):
        with zipfile.ZipFile(package) as files:
            files.extractall(self.app.parent)

    def newer(self):
        pass

    def is_up(self, name):
        return name in read("tasklist", "/NH", "/FI", f"IMAGENAME eq {name}", check=False)

    def running(self):
        return self.is_up("bookweave.exe")

    def browser(self):
        return any(self.is_up(name) for name in self.browsers)

    def close_browser(self):
        for name in self.browsers:
            subprocess.run(["taskkill", "/F", "/T", "/IM", name], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def window(self):
        # So tao calls it. Messages of BookWeave have the same title.
        window = self.user.FindWindowW("Window Class", "BookWeave")
        return window if window and self.user.IsWindowVisible(window) else None

    def start_by_user(self):
        os.startfile(self.app / "bookweave.exe")

    def start_by_system(self):
        """With the command Windows has noted."""
        subprocess.Popen(self.value(self.RUN)[0])

    def menu(self):
        window = self.user.FindWindowW("#32768", None)
        return window if window and self.user.IsWindowVisible(window) else None

    def open_menu(self):
        icon = until("the icon", lambda: self.user.FindWindowW("tray_icon_app", None))
        # What Windows sends to the icon after a press of the right button.
        self.user.PostMessageW(icon, 6002, 0, 0x0205)
        until("the menu", self.menu)
        time.sleep(0.5)

    def entries(self):
        handle = self.user.SendMessageW(self.menu(), 0x01E1, 0, 0)
        text = ctypes.create_unicode_buffer(200)
        for place in range(self.user.GetMenuItemCount(handle)):
            self.user.GetMenuStringW(handle, place, text, 200, 0x400)
            yield handle, place, text.value, bool(self.user.GetMenuState(handle, place, 0x400) & 0x8)

    def items(self):
        return {name: tick for _, _, name, tick in self.entries() if name}

    def press(self, title):
        handle, place = next(entry[:2] for entry in self.entries() if title.match(entry[2]))
        area = self.Rect()
        if not self.user.GetMenuItemRect(None, handle, place, ctypes.byref(area)):
            raise ctypes.WinError(ctypes.get_last_error())
        self.user.SetCursorPos((area.left + area.right) // 2, (area.top + area.bottom) // 2)
        time.sleep(0.3)
        self.user.mouse_event(0x2, 0, 0, 0, 0)
        self.user.mouse_event(0x4, 0, 0, 0, 0)

    def close_menu(self):
        # WM_CANCELMODE
        self.user.PostMessageW(self.user.FindWindowW("tray_icon_app", None), 0x1F, 0, 0)

    def picture(self, goal):
        read("powershell", "-NoProfile", "-Command", f"""
            Add-Type -AssemblyName System.Windows.Forms, System.Drawing
            $area = [System.Windows.Forms.SystemInformation]::VirtualScreen
            $picture = New-Object System.Drawing.Bitmap $area.Width, $area.Height
            [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
            $picture.Save('{goal}')""")

    def value(self, key):
        import winreg
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as found:
                return winreg.QueryValueEx(found, "BookWeave")
        except FileNotFoundError:
            return None

    def noted(self):
        return f"{self.value(self.RUN)}, {self.value(self.APPROVED)}"

    def switch(self, first):
        """As the settings and the Task Manager do."""
        import winreg
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, self.APPROVED) as key:
            winreg.SetValueEx(key, "BookWeave", 0, winreg.REG_BINARY, bytes([first] + [0] * 11))

    def message(self):
        return self.user.FindWindowW("#32770", "BookWeave")

    def close_message(self):
        # WM_CLOSE
        self.user.PostMessageW(self.message(), 0x10, 0, 0)


def main():
    if os.environ.get("GITHUB_ACTIONS") != "true":
        sys.exit("This changes what starts with the computer, so it runs only on GitHub's machines.")
    system = {"Darwin": Mac, "Windows": Windows}[platform.system()]()
    package = next((ROOT / "dist").glob(system.package))
    PICTURES.mkdir(exist_ok=True)
    system.app.parent.mkdir(exist_ok=True)
    system.install(package)
    state = system.data / "server.json"

    def look(name=None):
        system.open_menu()
        items = system.items()
        if name:
            system.picture(PICTURES / f"{name}.png")
        system.close_menu()
        time.sleep(0.5)
        return next(tick for title, tick in items.items() if TITLE.match(title))

    def press(title):
        system.open_menu()
        system.press(title)
        time.sleep(1.5)

    def stop():
        press(QUIT)
        until("the end of the program", lambda: not system.running())
        state.unlink(missing_ok=True)

    def start(how, window):
        system.close_browser()
        time.sleep(1)
        how()
        until("the server", lambda: state.is_file() and system.running())
        if window:
            until("the window", system.window)
        time.sleep(1 if window else QUIET)
        expect("a window has opened", bool(system.window()), window)
        expect("a browser has opened", system.browser(), False)

    def show(what):
        print(f"--- {what}\n{system.noted()}")

    try:
        start(system.start_by_user, True)
        expect("tick at first", look("off"), False)
        press(TITLE)
        expect("tick after a press", look("on"), True)
        show("on")
        stop()

        start(system.start_by_system, False)
        expect("tick after a start by the system", look(), True)
        system.start_by_user()
        until("the window when the user opens the running program", system.window)
        stop()

        shutil.rmtree(system.app)
        system.install(package)
        system.newer()
        start(system.start_by_user, True)
        expect("tick in the newer version", look(), True)
        stop()

        system.other_place.parent.mkdir(exist_ok=True)
        shutil.move(system.app, system.other_place)
        system.app = system.other_place
        start(system.start_by_user, True)
        expect("tick after the move", look(), True)
        expect("the system knows the new place", system.other_place.parent.name in unquote(system.noted()), True)

        if isinstance(system, Windows):
            stop()
            before, stays = system.noted(), system.app
            system.app = Path(tempfile.mkdtemp()) / "BookWeave"
            shutil.copytree(stays, system.app)
            start(system.start_by_user, True)
            expect("tick in a copy opened inside the ZIP", look(), False)
            press(TITLE)
            until("the message about extracting", system.message)
            system.close_message()
            expect("the entry after that", system.noted(), before)
            stop()
            system.app = stays
            start(system.start_by_user, True)
            system.switch(3)
            expect("tick after the switch in the settings", look(), False)
            before = system.noted()
            press(TITLE)
            until("the message", system.message)
            system.picture(PICTURES / "message.png")
            expect("the choice stays", system.noted(), before)
            system.close_message()
            time.sleep(3)
            system.picture(PICTURES / "settings.png")
            system.switch(2)
            expect("tick after allowing it there", look(), True)
        else:
            # As with the minus in the settings.
            read("osascript", "-e", 'tell application "System Events" to delete login item "BookWeave"')
            expect("tick after taking it away in the settings", look(), False)
            press(TITLE)
            expect("tick after a press", look(), True)
        show("before turning it off")
        press(TITLE)
        expect("tick after turning off", look(), False)
        show("off")
        stop()
    except Exception:
        system.picture(PICTURES / "failure.png")
        show("at the failure")
        raise


if __name__ == "__main__":
    sys.stdout.reconfigure(line_buffering=True, encoding="utf-8")
    main()
