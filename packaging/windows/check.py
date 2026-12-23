"""Installs Puckspin with its installer, starts it against a server and looks at it, and removes it again (#143).

    python check.py INSTALLER OUT [SERVER_COMMAND...]

Installs for this user, silently. OUT gets a picture of each view. The settings and the presets must outlive the program.
With no SERVER_COMMAND it is the fake server of the web screen (node).
"""
import json
import os
import pathlib
import socket
import subprocess
import sys
import time

RCP, AUTO = 15270, 15299
installer, out = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
root = pathlib.Path(__file__).resolve().parents[2]
server = sys.argv[3:] or ["node", str(root / "clients/rcp-web/dev/fake.mjs"), "--port", "15271", "--tcp", str(RCP)]
app = pathlib.Path(os.environ["LOCALAPPDATA"]) / "Programs/Puckspin"
settings = pathlib.Path(os.environ["APPDATA"]) / "puckspin/desktop.ini"
start_menu = pathlib.Path(os.environ["APPDATA"]) / "Microsoft/Windows/Start Menu/Programs/Puckspin.lnk"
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
for f in (app / "puckspin.exe", app / "vcruntime140.dll", app / "LICENSE.txt", start_menu):
    assert f.exists(), f
print("ok it installs, without an administrator")

# as on a user's computer: nothing of the build on the way to the libraries
clean = {k: v for k, v in os.environ.items() if not k.upper().startswith("QT")}
clean["PATH"] = os.pathsep.join(os.path.join(os.environ["SystemRoot"], d) for d in ("System32", ""))
srv = subprocess.Popen(server)
log = open(out / "puckspin.log", "w")
desk = None
try:
    until("the server", lambda: socket.create_connection(("127.0.0.1", RCP), 1))
    began = time.time()
    desk = subprocess.Popen([app / "puckspin.exe", "--automation", str(AUTO), "--rcp", f"127.0.0.1:{RCP}"], env=clean, stdout=log, stderr=log)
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
    for view in ("in-game", "planning", "tracks", "gametype", "settings"):
        ask("click", name=f"rcp-nav-{view}")
        time.sleep(1)
        ask("shot", path=str(out / f"{view}.png"))
        assert (out / f"{view}.png").stat().st_size > 20_000, f"an empty picture: {view}"
    print("ok its views draw")
    ask("click", name="rcp-nav-gametype")
    time.sleep(1)
    ask("click", name="gt-load")  # makes the presets the first time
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
    print((out / "puckspin.log").read_text(errors="replace"))

assert (pathlib.Path.home() / "Documents/Puckspin").exists(), "the presets"
settings.parent.mkdir(exist_ok=True)
settings.touch()
silent(installer, "/CURRENTUSER")  # an update over it
silent(app / "unins000.exe")
until("the program gone", lambda: not (app / "puckspin.exe").exists())
assert not start_menu.exists()
assert settings.exists() and (pathlib.Path.home() / "Documents/Puckspin").exists(), "the user's own files are gone"
print("ok it is updated and removed, and the settings and presets stay")
