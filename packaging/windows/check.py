"""Installs OV DJ Desktop and OV DJ Engine with their installer, starts both and looks at them, and removes them again (#143, #144).

    python check.py INSTALLER OUT [SERVER_COMMAND...]

Installs for this user, silently. OUT gets a picture of each view. The settings and the presets must outlive the program.
With no SERVER_COMMAND it is the fake server of the web screen (node).
"""
import ctypes
import json
import os
import pathlib
import re
import socket
import subprocess
import sys
import time
import urllib.request

OVCP, AUTO = 15270, 15299
installer, out = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
root = pathlib.Path(__file__).resolve().parents[2]
server = sys.argv[3:] or ["node", str(root / "clients/ovcp-web/dev/fake.mjs"), "--port", "15271", "--tcp", str(OVCP)]
app = pathlib.Path(os.environ["LOCALAPPDATA"]) / "Programs/OV DJ"
settings = pathlib.Path(os.environ["APPDATA"]) / "ovdj-desktop/desktop.ini"
box = app / "ovdj"
kept = pathlib.Path(os.environ["APPDATA"]) / "ovdj"
autostart = pathlib.Path(os.environ["APPDATA"]) / "Microsoft/Windows/Start Menu/Programs/Startup/OV DJ Engine.lnk"
start_menu = pathlib.Path(os.environ["APPDATA"]) / "Microsoft/Windows/Start Menu/Programs/OV DJ Desktop.lnk"
out.mkdir(parents=True, exist_ok=True)


def until(what, f, seconds=30):
    end = time.time() + seconds
    while time.time() < end:
        try:
            v = f()
            if v:
                return v
        except OSError:
            pass
        time.sleep(0.2)
    raise SystemExit(f"FAILED: {what} within {seconds} s")


def silent(*cmd):
    subprocess.run([*map(str, cmd), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"], check=True, timeout=300)


def pressed_beside_a_file_window(pid, ask):
    """The system's own window to choose a file is open, and the desk still takes a press of the mouse, as Stop now needs (#707)."""
    from ctypes import wintypes
    user = ctypes.windll.user32
    user.SetProcessDPIAware()
    user.WindowFromPoint.restype = user.GetAncestor.restype = wintypes.HWND
    user.GetAncestor.argtypes = [wintypes.HWND, wintypes.UINT]
    user.WindowFromPoint.argtypes = [wintypes.POINT]
    each = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def windows(dialog):
        found = []

        def one(h, _):
            h, p, name = wintypes.HWND(h), wintypes.DWORD(), ctypes.create_unicode_buffer(80)
            user.GetWindowThreadProcessId(h, ctypes.byref(p))
            user.GetClassNameW(h, name, 80)
            if p.value == pid and user.IsWindowVisible(h) and (name.value == "#32770") == dialog:
                r = wintypes.RECT()
                user.GetWindowRect(h, ctypes.byref(r))
                found.append((h, r, name.value))
            return True
        user.EnumWindows(each(one), 0)
        return sorted(found, key=lambda f: (f[1].left - f[1].right) * (f[1].bottom - f[1].top))

    ask("click", name="ovcp-nav-sessions")
    time.sleep(1)
    ask("click", name="gt-browse")
    until("the system's window to choose a file", lambda: windows(True))
    time.sleep(1)
    main = windows(False)[0][0]
    file, over, _ = windows(True)[0]
    print("the file window", (over.left, over.top, over.right, over.bottom))
    assert user.IsWindowEnabled(main), "the desk is closed for presses while a file is chosen"
    # a real press on a button of the desk that the file window does not cover
    assert not ask("find", name="mixer-buses").get("visible"), "the Mixer is open already"
    r = ask("place", name="ovcp-nav-mixer")
    place = wintypes.POINT(int(r["x"] + r["w"] / 2), int(r["y"] + r["h"] / 2))
    user.ClientToScreen(main, ctypes.byref(place))
    assert user.GetAncestor(user.WindowFromPoint(place), 2) == main.value, "something covers the button"
    user.SetCursorPos(place.x, place.y)
    time.sleep(0.2)
    user.mouse_event(2, 0, 0, 0, 0)
    time.sleep(0.1)
    user.mouse_event(4, 0, 0, 0, 0)
    until("the press reaches the desk", lambda: ask("find", name="mixer-buses").get("visible"), 5)
    assert windows(True), "the file window went away"
    x, y = (over.left + over.right) // 2, (over.top + over.bottom) // 2
    assert user.GetAncestor(user.WindowFromPoint(wintypes.POINT(x, y)), 2) == file.value, "the file window is behind the desk"
    user.PostMessageW(file, 0x10, 0, 0)  # WM_CLOSE
    until("the file window closes", lambda: not windows(True))
    print("ok a press beside an open file window reaches the desk, and the file window stays on top")


silent(installer, "/CURRENTUSER")
for f in (app / "ovdj-desktop.exe", app / "vcruntime140.dll", app / "LICENSE.txt", start_menu, box / "ovdj-engine.exe", box / "ovdj-tray.exe", box / "web/index.html", autostart):
    assert f.exists(), f
print("ok it installs, without an administrator")
# a crate that each has on Windows, and a licence's own words (#994)
for f, crate in ((app / "LICENSES-crates.txt", "\ncpal "), (box / "LICENSES-crates.txt", "\ntokio "), (box / "LICENSES-crates-tray.txt", "\nwindows-sys ")):
    text = f.read_text(encoding="utf-8")
    assert crate in text and "Permission is hereby granted" in text, f
assert re.search(r"\n6\.\d+\.\d+\s*$", (app / "qt-LICENSE.txt").read_text(encoding="utf-8")), "Qt's version is not with its licence"
qt = (app / "qt-LICENSE.txt").read_text(encoding="utf-8").split()[-1]
others = (app / "qt-LICENSES-others.txt").read_text(encoding="utf-8")
assert others.startswith(f"Qt {qt}:") and "\nFreetype 2 " in others and "-- FTL.TXT --" in others, "what others have written in Qt is not that of its version"
# each library is Qt's, or one that microsoft-LICENSE.txt names (#1043); in the folders beside them there are only Qt's
unknown = [f.name for f in app.glob("*.dll") if not re.fullmatch(r"Qt6\w+|(concrt|msvcp|vccorlib|vcruntime)140\w*", f.stem)]
assert (app / "microsoft-LICENSE.txt").exists() and not unknown, f"no licence names {unknown}"
print("ok the licences of what is built in are there")

# as on a user's computer: nothing of the build on the way to the libraries
clean = {k: v for k, v in os.environ.items() if not k.upper().startswith("QT")}
clean["PATH"] = os.pathsep.join(os.path.join(os.environ["SystemRoot"], d) for d in ("System32", ""))
srv = subprocess.Popen(server)
log = open(out / "desktop.log", "w")
desk = None
try:
    until("the server", lambda: socket.create_connection(("127.0.0.1", OVCP), 1))
    began = time.time()
    desk = subprocess.Popen([app / "ovdj-desktop.exe", "--automation", str(AUTO), "--ovcp", f"127.0.0.1:{OVCP}"], env=clean, stdout=log, stderr=log)
    conn = until("the desk", lambda: socket.create_connection(("127.0.0.1", AUTO), 1), 60)
    conn.settimeout(30)
    lines = conn.makefile("rw", encoding="utf-8")

    def ask(op, **more):
        lines.write(json.dumps({"op": op, **more}) + "\n")
        lines.flush()
        a = json.loads(lines.readline())
        assert a.get("ok", True), (op, more, a)
        return a

    until("the connection to the server", lambda: ask("state").get("connected"))
    print(f"ok it starts and is connected after {time.time() - began:.1f} s")
    time.sleep(2)
    for view in ("in-game", "planning", "tracks", "mixer", "automation", "sessions", "settings"):
        ask("click", name=f"ovcp-nav-{view}")
        time.sleep(1)
        ask("shot", path=str(out / f"{view}.png"))
        assert (out / f"{view}.png").stat().st_size > 20_000, f"an empty picture: {view}"
    print("ok its views draw")
    pressed_beside_a_file_window(desk.pid, ask)
    ask("click", name="ovcp-nav-sessions")  # its game types: made the first time
    time.sleep(1)
    ask("click", name="gt-file-0-start")
    time.sleep(1)
    ask("shot", path=str(out / "load.png"))
    lines.write('{"op":"quit"}\n')
    lines.flush()
    assert desk.wait(20) == 0, desk.returncode
finally:
    if desk and desk.poll() is None:
        desk.kill()
    srv.kill()
    log.close()
    print((out / "desktop.log").read_text(errors="replace"))

assert (pathlib.Path.home() / "Documents/OV DJ").exists(), "the presets"


class Ovcp:
    """A screen on this computer, over TCP."""

    def __init__(self):
        self.sock = socket.create_connection(("127.0.0.1", 5270), 2)
        self.sock.settimeout(5)
        self.lines = self.sock.makefile("r", encoding="utf-8", newline="\r\n")

    def ask(self, cmd):
        self.sock.sendall((cmd + "\r\n").encode())
        first = self.lines.readline().strip()
        return first, self.lines.readline().strip() if first.startswith("201 ") else ""


def pids():
    out = subprocess.run(["tasklist", "/FI", "IMAGENAME eq ovdj-engine.exe", "/FO", "CSV", "/NH"], capture_output=True, text=True).stdout
    return [int(l.split('","')[1]) for l in out.splitlines() if l.startswith('"ovdj-engine.exe"')]


def tray_window():
    return ctypes.windll.user32.FindWindowW("ovdj-tray", None)


def close_tray():
    began = time.time()
    ctypes.windll.user32.PostMessageW(tray_window(), 0x10, 0, 0)  # WM_CLOSE
    until("the tray program and the server gone", lambda: not tray_window() and not pids(), 10)
    return time.time() - began


try:
    subprocess.Popen([box / "ovdj-tray.exe"], env=clean)
    r = until("the box", Ovcp)
    page = urllib.request.urlopen("http://127.0.0.1:5271/", timeout=5).read().decode()
    assert "names.js" in page
    assert r.ask('LANE ADD 1-10 "Break music"')[0].startswith("20"), "a lane"
    info = json.loads(r.ask("INFO")[1])
    print("the outputs:", [c["outputs"] for c in info["channels"].values()], "; Spotify:", info["streaming"]["spotify"].get("text"))
    print("ok the box starts from its tray program, with its web screen")

    was = pids()
    assert len(was) == 1, was
    subprocess.run(["taskkill", "/F", "/PID", str(was[0])], check=True, capture_output=True)
    r = until("the box again after it was killed", lambda: pids() and pids() != was and Ovcp(), 15)
    assert "Break music" in r.ask("INFO")[1], "the lane is gone"
    took = close_tray()
    assert took < 3.5, f"it had to be killed ({took:.1f} s)"
    assert "Break music" in (kept / "ovcp-state.json").read_text(encoding="utf-8")
    subprocess.Popen([box / "ovdj-tray.exe"], env=clean)
    assert "Break music" in until("the box a third time", Ovcp).ask("INFO")[1]
    print(f"ok it comes back after a crash, stops in {took:.1f} s, and keeps its lanes")
finally:
    if (kept / "ovdj.log").exists():
        print((kept / "ovdj.log").read_text(encoding="utf-8", errors="replace"))
# the box still runs: an update stops it by itself
settings.parent.mkdir(exist_ok=True)
settings.touch()
silent(installer, "/CURRENTUSER")  # an update over it
silent(app / "unins000.exe")
until("the programs gone", lambda: not (app / "ovdj-desktop.exe").exists() and not (box / "ovdj-engine.exe").exists())
assert not pids() and not autostart.exists()
assert not start_menu.exists()
assert (kept / "ovcp-state.json").exists() and settings.exists() and (pathlib.Path.home() / "Documents/OV DJ").exists(), "the user's own files are gone"
print("ok it is updated and removed, and the settings and presets stay")

# What one chooses is what there is, also when it is run again with another choice (#142). All that is wrong is told at the end.
wrong = []
desktop, start_engine = app / "ovdj-desktop.exe", start_menu.with_name("OV DJ Engine.lnk")


def there(when, **want):
    before = len(wrong)
    is_ = {"desktop": desktop.exists(), "its entry": start_menu.exists(), "its libraries": (app / "Qt6Core.dll").exists(),
           "engine": (box / "ovdj-engine.exe").exists(), "engine's entry": start_engine.exists(), "autostart": autostart.exists()}
    want = {"desktop": want["desk"], "its entry": want["desk"], "its libraries": want["desk"],
            "engine": want["engine"], "engine's entry": want["engine"], "autostart": want["auto"]}
    wrong.extend(f"{when}: {k} is {'there' if is_[k] else 'not there'}" for k in want if is_[k] != want[k])
    print(when, "ok" if len(wrong) == before else wrong[before:], flush=True)


def removed(folder):
    """The uninstaller goes on after its program has ended, as a copy of itself, and takes itself away last."""
    until(f"{folder} removed", lambda: not list(folder.glob("unins*")) and not (folder / "ovdj/ovdj-engine.exe").exists(), 60)


def remove(folder):
    silent(next(folder.glob("unins*.exe")))
    removed(folder)


removed(app)
silent(installer, "/CURRENTUSER", "/TYPE=desk")
print("installed:", sorted(p.name for p in app.iterdir()))
there("only the desktop", desk=True, engine=False, auto=False)
silent(installer, "/CURRENTUSER", "/TYPE=box", "/TASKS=autostart")
there("then only the engine", desk=False, engine=True, auto=True)
silent(installer, "/CURRENTUSER", "/TYPE=full", "/TASKS=")
there("then both, not with Windows", desk=True, engine=True, auto=False)
silent(installer, "/CURRENTUSER", "/TYPE=full", "/TASKS=autostart")
subprocess.Popen([box / "ovdj-tray.exe"], env=clean)
until("the engine", Ovcp)
silent(installer, "/CURRENTUSER", "/TYPE=desk")
there("then only the desktop again, while the engine ran", desk=True, engine=False, auto=False)
if pids():
    wrong.append("the engine that was taken away still runs")
remove(app)

# for everybody: this needs an administrator, which GitHub's user is
everybody = pathlib.Path(os.environ["ProgramFiles"]) / "OV DJ"


def rule():
    return subprocess.run(["netsh", "advfirewall", "firewall", "show", "rule", "name=OV DJ", "verbose"], capture_output=True, text=True).stdout


silent(installer, "/ALLUSERS", "/TYPE=full", "/TASKS=firewall")
if not (everybody / "ovdj/ovdj-engine.exe").exists():
    wrong.append("for everybody: it is not in Program Files")
r = {k.strip(): v.strip() for k, _, v in (l.partition(":") for l in rule().splitlines())}
print("the firewall:", r)
if (r.get("Profiles"), r.get("Protocol"), r.get("LocalPort"), r.get("Action")) != ("Private", "TCP", "5270,5271", "Allow"):
    wrong.append(f"the firewall's rule: {r}")
if r.get("Program", "").lower() != str(everybody / "ovdj/ovdj-engine.exe").lower():
    wrong.append(f"the firewall's rule is for {r.get('Program')}")
silent(installer, "/ALLUSERS", "/TYPE=full", "/TASKS=")
if "5270" in rule():
    wrong.append("without the firewall's tick its rule is still there")
silent(installer, "/ALLUSERS", "/TYPE=full", "/TASKS=firewall")
remove(everybody)
until("the firewall's rule gone", lambda: "5270" not in rule())
if wrong:
    raise SystemExit("FAILED:\n  " + "\n  ".join(wrong))
print("ok each choice of the installer gives what it says, also for everybody with the firewall")
