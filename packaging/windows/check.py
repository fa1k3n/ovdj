"""Installs OV DJ Desktop and OV DJ Engine with their installer, starts both and looks at them, and removes them again (#143, #144).

    python check.py INSTALLER OUT [SERVER_COMMAND...]

Installs for this user, silently. OUT gets a picture of each view. The settings and the presets must outlive the program.
With no SERVER_COMMAND it is the fake server of the web screen (node).
"""
import ctypes
import json
import os
import pathlib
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


silent(installer, "/CURRENTUSER")
for f in (app / "ovdj-desktop.exe", app / "vcruntime140.dll", app / "LICENSE.txt", start_menu, box / "ovdj-engine.exe", box / "ovdj-tray.exe", box / "web/index.html", autostart):
    assert f.exists(), f
print("ok it installs, without an administrator")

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
