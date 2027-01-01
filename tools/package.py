#!/usr/bin/env python3
"""Builds the package for the system it runs on, and checks the finished file:

- on a Mac with Apple silicon the disk image dist/BookWeave-VERSION-macos-arm64.dmg with
  BookWeave.app and a link to the Applications folder;
- on Windows x64 dist/BookWeave-VERSION-windows-x64.zip with a folder BookWeave.

Beside it lies its SHA-256. Nothing is installed or published. The program is taken out of the
finished file and started with a data folder of its own, which is deleted afterwards.

    python3 -B tools/package.py

The bundle for the Mac follows scripts/mac.py of BookSplice at commit 6f810c7.
"""
import ctypes
import hashlib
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
import traceback
import urllib.request
import zipfile
from contextlib import contextmanager
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# macOS knows the application by this name. It never changes, and betas have the same.
BUNDLE = "io.github.simarglok.bookweave"
# The oldest macOS for the compiler's target aarch64-apple-darwin.
OLDEST_MACOS = "11.0"
# What bookweave.exe may ask for: libraries that belong to Windows. Those of Visual C++ do not.
WINDOWS_LIBRARIES = {
    "advapi32.dll", "bcrypt.dll", "bcryptprimitives.dll", "combase.dll", "comctl32.dll", "crypt32.dll", "dwmapi.dll",
    "gdi32.dll", "imm32.dll", "kernel32.dll", "msimg32.dll", "ntdll.dll", "ole32.dll", "oleaut32.dll",
    "secur32.dll", "shell32.dll", "shlwapi.dll", "user32.dll", "userenv.dll", "uxtheme.dll", "ws2_32.dll",
}
# What the published program asks for newer versions, and what only the program of
# tools/update_check.py asks (src/update/web.rs).
RELEASES = b"https://api.github.com/repos/Simarglok/BookWeave/releases"
STAND_IN = b"127.0.0.1:27499"
ADDRESS = re.compile(r"(http://127\.0\.0\.1:\d+)/\?token=([0-9a-f]+)")
SECONDS = 60
# hdiutil sometimes fails with "Resource busy" while another program looks at the new volume.
TRIES = 4


def run(*command, **more):
    subprocess.run(command, cwd=ROOT, check=True, **more)


def read(*command):
    return subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def expect(what, got, want):
    if got != want:
        sys.exit(f"{what}: {got!r} instead of {want!r}")
    print(f"{what}: {got}")


def hdiutil(*command, before_again=None):
    """Tries a few times, with longer and longer pauses. The last failure counts.

    What `before_again` does may settle the matter: then it returns True."""
    for attempt in range(1, TRIES + 1):
        done = subprocess.run(["hdiutil", *command], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                              encoding="utf-8", errors="replace")
        if not done.returncode:
            return
        print(f"hdiutil {command[0]}, attempt {attempt} of {TRIES}: exit code {done.returncode}, {done.stdout.strip()}")
        if attempt < TRIES:
            time.sleep(5 * attempt)
            if before_again and before_again():
                return
    raise RuntimeError(f"hdiutil {command[0]} failed {TRIES} times")


def disk_of(image):
    """The disk this image is attached as, also after half an attachment."""
    for one in plistlib.loads(read("hdiutil", "info", "-plist").encode())["images"]:
        path = Path(one.get("image-path", ""))
        if path.is_file() and path.samefile(image):
            # The shortest name is the whole disk.
            return min((part["dev-entry"] for part in one.get("system-entities", [])), key=len, default=None)
    return None


def detach(image):
    """Detaches this image if it is attached, and no other."""
    def gone():
        return disk_of(image) is None

    if not (disk := disk_of(image)):
        return
    try:
        hdiutil("detach", disk, before_again=gone)
    except RuntimeError:
        if not gone():
            # Nothing is lost: the image is read-only. Better than leaving it there.
            hdiutil("detach", disk, "-force", before_again=gone)


@contextmanager
def attached(image):
    """The folder with the content of the image: in a place of its own and unseen by the Finder."""
    with tempfile.TemporaryDirectory() as place:
        try:
            hdiutil("attach", image, "-readonly", "-nobrowse", "-noautoopen", "-mountpoint", place,
                    before_again=lambda: detach(image))
            yield Path(place)
        finally:
            detach(image)


def copy_from_image(image, goal):
    """What the user does with the mouse: the application goes into the folder `goal`."""
    with attached(image) as volume:
        run("ditto", volume / "BookWeave.app", goal / "BookWeave.app")


def built(source=ROOT, *options):
    """The program, with the licences of this build beside it in target/."""
    if source == ROOT:
        run(sys.executable, "-B", "tools/licences.py")
    settings = {"CARGO_TARGET_DIR": str(ROOT / "target")}
    if os.name != "nt":
        settings["MACOSX_DEPLOYMENT_TARGET"] = OLDEST_MACOS
    subprocess.run(["cargo", "build", "--release", "--locked", *options], cwd=source, check=True,
                   env={**os.environ, **settings})
    return ROOT / "target" / "release" / ("bookweave.exe" if os.name == "nt" else "bookweave")


def add_licences(folder):
    shutil.copyfile(ROOT / "LICENSE", folder / "LICENSE.txt")
    shutil.copyfile(ROOT / "target" / "licences.txt", folder / "licences.txt")


def check_licences(folder):
    for name, source in {"LICENSE.txt": ROOT / "LICENSE", "licences.txt": ROOT / "target" / "licences.txt"}.items():
        if (folder / name).read_bytes() != source.read_bytes():
            sys.exit(f"{name} in the package is not the one of this build")


def make_app(version, folder, built_program, bundle=BUNDLE):
    app = folder / "BookWeave.app"
    resources = app / "Contents" / "Resources"
    program = app / "Contents" / "MacOS" / "BookWeave"
    resources.mkdir(parents=True)
    program.parent.mkdir()
    shutil.copyfile(built_program, program)
    program.chmod(0o755)
    shutil.copyfile(ROOT / "icons" / "BookWeave.icns", resources / "BookWeave.icns")
    add_licences(resources)
    (app / "Contents" / "Info.plist").write_bytes(plistlib.dumps({
        "CFBundleIdentifier": bundle,
        "CFBundleName": "BookWeave",
        "CFBundleDisplayName": "BookWeave",
        "CFBundleExecutable": "BookWeave",
        "CFBundleIconFile": "BookWeave",
        "CFBundlePackageType": "APPL",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleShortVersionString": version,
        # The form Apple has for betas: 0.1.0b1 comes before 0.1.0.
        "CFBundleVersion": version.replace("-beta.", "b"),
        "CFBundleDevelopmentRegion": "en",
        "CFBundleLocalizations": ["en", "ru"],
        "LSMinimumSystemVersion": OLDEST_MACOS,
        # Started with the computer it shows only the icon in the menu bar. With its window it
        # puts itself into the Dock.
        "LSUIElement": True,
        # The page comes from this computer without encryption. Nothing else may.
        "NSAppTransportSecurity": {"NSAllowsLocalNetworking": True},
        "NSHighResolutionCapable": True,
    }))
    # Signed by nobody: Apple silicon starts no program without at least this.
    run("codesign", "--force", "--sign", "-", app)


def make_image(content, goal):
    (content / "Applications").symlink_to("/Applications")
    # `hdiutil` cannot read some of its own images: "corrupt image", with the same content each time (#88).
    # Another level of compression helps.
    for level in (9, 1):
        hdiutil("create", "-volname", "BookWeave", "-srcfolder", content, "-fs", "HFS+", "-format", "UDZO",
                "-imagekey", f"zlib-level={level}", "-ov", goal)
        if not subprocess.run(["hdiutil", "verify", "-quiet", goal]).returncode:
            return
        print(f"hdiutil cannot read its own image, made with level {level}")
    raise RuntimeError("no readable disk image")


def make_mac(version, folder, goal):
    content = folder / "content"
    make_app(version, content, built())
    make_image(content, goal)


def check_mac(version, package, folder):
    run("hdiutil", "verify", "-quiet", package)
    # UDZO is compressed and cannot be written to.
    expect("format of the image", plistlib.loads(read("hdiutil", "imageinfo", "-plist", package).encode())["Format"], "UDZO")
    with attached(package) as volume:
        about = plistlib.loads(read("diskutil", "info", "-plist", volume).encode())
        expect("name of the volume", about["VolumeName"], "BookWeave")
        expect("files in the image", sorted(path.name for path in volume.iterdir()), ["Applications", "BookWeave.app"])
        expect("the link leads to", os.readlink(volume / "Applications"), "/Applications")
    copy_from_image(package, folder)
    app = folder / "BookWeave.app"
    run("codesign", "--verify", "--deep", "--strict", app)
    shown = subprocess.run(["codesign", "-dvv", app], check=True, stderr=subprocess.PIPE, encoding="utf-8").stderr
    expect("signature", re.findall(r"^(?:Signature|Authority|TeamIdentifier)=.*", shown, re.M),
           ["Signature=adhoc", "TeamIdentifier=not set"])
    info = plistlib.loads((app / "Contents" / "Info.plist").read_bytes())
    expect("version of the application", info["CFBundleShortVersionString"], version)
    icon = app / "Contents" / "Resources" / f"{info['CFBundleIconFile']}.icns"
    if icon.read_bytes() != (ROOT / "icons" / "BookWeave.icns").read_bytes():
        sys.exit("the application has another icon")
    check_licences(icon.parent)
    program = app / "Contents" / "MacOS" / info["CFBundleExecutable"]
    expect("processor", read("lipo", "-archs", program).strip(), "arm64")
    expect("oldest macOS", re.findall(r"^\s*minos (\S+)", read("otool", "-l", program), re.M), [OLDEST_MACOS])
    libraries = [line.split()[0] for line in read("otool", "-L", program).splitlines()[1:]]
    expect("libraries that macOS does not have",
           [name for name in libraries if not name.startswith(("/usr/lib/", "/System/Library/"))], [])
    return program


def make_windows(version, folder, goal):
    program = built()
    add_licences(folder)
    with zipfile.ZipFile(goal, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as package:
        package.write(program, "BookWeave/bookweave.exe")
        for name in ("LICENSE.txt", "licences.txt"):
            package.write(folder / name, f"BookWeave/{name}")


def check_windows(version, package, folder):
    with zipfile.ZipFile(package) as files:
        files.extractall(folder)
    folder /= "BookWeave"
    program = folder / "bookweave.exe"
    expect("files in the ZIP", sorted(path.name for path in folder.iterdir()),
           ["LICENSE.txt", "bookweave.exe", "licences.txt"])
    check_licences(folder)
    details = json.loads(read(
        "powershell", "-NoProfile", "-Command",
        f"(Get-Item -LiteralPath '{program}').VersionInfo | "
        "Select-Object ProductName, FileDescription, ProductVersion, FileVersion, CompanyName | ConvertTo-Json",
    ))
    expect("details of the file", {name: value or "" for name, value in details.items()}, {
        "ProductName": "BookWeave", "FileDescription": "BookWeave",
        "ProductVersion": version, "FileVersion": version, "CompanyName": "",
    })
    # The last picture of the icon is the biggest one, 256 x 256.
    icon = (ROOT / "icons" / "BookWeave.ico").read_bytes()
    if icon[icon.rindex(b"\x89PNG"):] not in program.read_bytes():
        sys.exit("bookweave.exe does not have its icon")
    tools = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio" / "Installer" / "vswhere.exe"
    found = read(tools, "-latest", "-products", "*", "-find", r"VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe")
    asked = read(found.splitlines()[-1], "/nologo", "/dependents", program)
    libraries = sorted({name.lower() for name in re.findall(r"^\s+(\S+\.dll)\s*$", asked, re.M | re.I)})
    print("libraries it asks for:", ", ".join(libraries))
    if not libraries:
        sys.exit("dumpbin names no libraries")
    expect("libraries that may be missing in Windows", [
        name for name in libraries if name not in WINDOWS_LIBRARIES and not name.startswith("api-ms-win-core-")
    ], [])
    return program


def until(find, process=None):
    """Waits until `find` has something, at most a minute."""
    end = time.monotonic() + SECONDS
    while time.monotonic() < end:
        # Asked first: what a program has said before its end counts.
        over = process and process.poll() is not None
        if found := find():
            return found
        if over:
            break
        time.sleep(0.2)
    raise RuntimeError(f"no answer from the program, exit code {process and process.poll()}")


def ask_state(address, version):
    base, token = address.groups()
    request = urllib.request.Request(f"{base}/api/status", headers={"Authorization": f"Bearer {token}"})
    # Without a proxy the user may have.
    with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request, timeout=SECONDS) as answer:
        state = json.load(answer)
    if (state["name"], state["version"]) != ("BookWeave", version):
        raise RuntimeError(f"wrong state: {state}")


def masked(said):
    """The token opens everything, so no log shows it."""
    return re.sub(r"token=[0-9a-f]+", "token=...", said).strip()


def environment(data):
    return {**os.environ, "BOOKWEAVE_DATA": str(data), "LC_ALL": "en_US.UTF-8"}


def check_start(version, program, folder):
    """Starts the program without the icon and the browser, never with the data of the user."""
    data, output = folder / "data", folder / "output.txt"
    data.mkdir()
    said = subprocess.run([program, "--version"], check=True, stdout=subprocess.PIPE, timeout=SECONDS, encoding="utf-8")
    expect("--version", said.stdout.strip(), f"BookWeave {version}")
    with output.open("wb") as file:
        process = subprocess.Popen([program, "--no-icon"], env=environment(data), stdout=file, stderr=file)
    try:
        address = until(lambda: ADDRESS.search(output.read_text(encoding="utf-8")), process)
        if not (data / "server.json").is_file():
            sys.exit("the program does not use the data folder it was given")
        ask_state(address, version)
        print(f"the server answers at {address[1]}, version {version}")
    except RuntimeError as problem:
        sys.exit(f"{problem}\nIt said: {masked(output.read_text(encoding='utf-8'))}")
    finally:
        process.kill()
        process.wait()


def check_terminal(version, program, folder):
    """The same in a terminal of Windows: bookweave.exe has none of its own and has to find it."""
    result = folder / "terminal.txt"
    subprocess.run(
        [sys.executable, "-B", __file__, "--in-terminal", version, program, folder / "data-terminal", result],
        creationflags=subprocess.CREATE_NEW_CONSOLE, timeout=4 * SECONDS,
    )
    expect("in a terminal", result.read_text(encoding="utf-8") if result.exists() else "", "--version and --no-icon print")


def in_terminal(version, program, data, result):
    """Runs in the new terminal, whose window nobody sees. So the outcome goes to a file."""
    try:
        # As typed: the terminal starts the program and gives it no output.
        subprocess.Popen(["cmd", "/d", "/c", program, "--version"])
        # Without the process: cmd does not wait for a program that has no terminal of its own.
        until(lambda: f"BookWeave {version}" in screen())
        Path(data).mkdir()
        process = subprocess.Popen([program, "--no-icon"], env=environment(data))
        try:
            ask_state(until(lambda: ADDRESS.search(screen()), process), version)
        finally:
            process.kill()
            process.wait()
        said = "--version and --no-icon print"
    except Exception:
        said = traceback.format_exc()
        try:
            said += "On the screen: " + masked(screen())
        except OSError as problem:
            said += f"The screen cannot be read: {problem}"
    Path(result).write_text(said, encoding="utf-8")


def screen():
    """All characters of this terminal, its lines one after the other."""
    from ctypes import wintypes

    class Info(ctypes.Structure):
        _fields_ = [
            ("size", wintypes._COORD), ("cursor", wintypes._COORD), ("colours", wintypes.WORD),
            ("window", wintypes.SMALL_RECT), ("largest", wintypes._COORD),
        ]

    system = ctypes.WinDLL("kernel32", use_last_error=True)
    system.GetConsoleScreenBufferInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(Info)]
    system.ReadConsoleOutputCharacterW.argtypes = [
        wintypes.HANDLE, wintypes.LPWSTR, wintypes.DWORD, wintypes._COORD, ctypes.POINTER(wintypes.DWORD),
    ]
    system.CreateFileW.argtypes = [
        wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID, wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE,
    ]
    system.CreateFileW.restype = wintypes.HANDLE
    system.CloseHandle.argtypes = [wintypes.HANDLE]

    def done(result):
        if not result:
            raise ctypes.WinError(ctypes.get_last_error())

    # To read and write, shared with all, and it has to exist.
    handle = system.CreateFileW("CONOUT$", 0xC0000000, 3, None, 3, 0, None)
    done(handle != wintypes.HANDLE(-1).value)
    try:
        info, count = Info(), wintypes.DWORD()
        done(system.GetConsoleScreenBufferInfo(handle, ctypes.byref(info)))
        size = info.size.X * (info.cursor.Y + 1)
        text = ctypes.create_unicode_buffer(size + 1)
        done(system.ReadConsoleOutputCharacterW(handle, text, size, wintypes._COORD(0, 0), ctypes.byref(count)))
        return text[:count.value]
    finally:
        system.CloseHandle(handle)


def main():
    machine = (platform.system(), platform.machine())
    kinds = {
        ("Darwin", "arm64"): ("macos-arm64.dmg", make_mac, check_mac),
        ("Windows", "AMD64"): ("windows-x64.zip", make_windows, check_windows),
    }
    if machine not in kinds:
        sys.exit("Packages are made on a Mac with Apple silicon and on Windows x64, not on " + " ".join(machine))
    name, make, check = kinds[machine]
    version = re.search(r'^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M)[1]
    changed = " with changes that are not in it" if read("git", "status", "--porcelain").strip() else ""
    print(f"BookWeave {version}, commit {read('git', 'rev-parse', 'HEAD').strip()}{changed}", flush=True)

    goal = ROOT / "dist" / f"BookWeave-{version}-{name}"
    goal.parent.mkdir(exist_ok=True)
    digest = goal.with_name(goal.name + ".sha256")
    for old in (goal, digest):
        old.unlink(missing_ok=True)
    # Under another name until all checks have passed.
    draft = goal.with_name("unchecked" + goal.suffix)
    draft.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        parts, unpacked, start = (Path(folder) / part for part in ("parts", "unpacked", "start"))
        for part in (parts, unpacked, start):
            part.mkdir()
        make(version, parts, draft)
        program = check(version, draft, unpacked)
        content = program.read_bytes()
        expect("it asks GitHub for newer versions, and nobody else", (RELEASES in content, STAND_IN in content), (True, False))
        check_start(version, program, start)
        if os.name == "nt":
            check_terminal(version, program, start)
    draft.rename(goal)
    data = goal.read_bytes()
    line = f"{hashlib.sha256(data).hexdigest()}  {goal.name}\n"
    digest.write_bytes(line.encode())
    print(f"{line}{len(data)} bytes in {goal.relative_to(ROOT).as_posix()}")


if __name__ == "__main__":
    # The lines of the programs it starts stand in between.
    sys.stdout.reconfigure(line_buffering=True)
    in_terminal(*sys.argv[2:]) if sys.argv[1:2] == ["--in-terminal"] else main()
