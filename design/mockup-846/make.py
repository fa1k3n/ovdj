# Writes index.html and index-light.html: the look is that of #763's picture (style.html). Names are made up.
import pathlib
here = pathlib.Path(__file__).parent
css = (here / "style.html").read_text().replace("</style>", """
.dlg{width:425px;background:var(--behind);border:1.5px solid var(--line);border-radius:14px;padding:24px}.dlg h1{font-size:23px;margin-bottom:4px}.dlg p{font-size:14.5px;color:var(--mute);margin:0}
.dlg .f{height:56px;border:1.5px solid var(--line);border-radius:9px;background:var(--panel2);display:flex;align-items:center;margin:14px 0 10px;padding:0 14px;font-size:17px;justify-content:space-between}
.dlg .f.on{outline:2px solid var(--acc);outline-offset:3px}.dlg .f.pin{justify-content:center;font-size:32px;font-weight:700;letter-spacing:14px;color:var(--mute)}.dlg .f small{color:var(--mute);font-size:14px}
.dlg .f.off{opacity:.45}.lnk{color:var(--acc);font-weight:600;min-height:44px;display:flex;align-items:center;font-size:15px}.warn{color:#e9c24d!important;font-weight:600}.look.light .warn{color:#7a5a00!important}
.dlg b{color:var(--text)}.dlg .foot{position:static;display:flex;justify-content:space-between;margin-top:14px}.b.no{opacity:.5}
.dlg .two2{display:flex;gap:14px}.dlg .two2>div{flex:1}.dlg .two2 .f{height:42px;font-size:15px;margin:6px 0 8px}.lab{font-weight:600;font-size:15px;margin-top:10px}
.dev{display:grid;grid-template-columns:1.35fr 1.3fr 1fr auto;gap:14px;align-items:center;border-top:1.5px solid var(--line);padding:9px 0;min-height:56px}.dev:first-of-type{border-top:0}.dev small{display:block;color:var(--mute);font-size:13.5px;font-weight:500}
.dev .b{padding:7px 13px;min-height:36px;font-size:14px}.act{display:flex;gap:8px;justify-content:flex-end;width:252px}.dot{display:inline-block;width:9px;height:9px;border-radius:5px;background:#4ad07a;margin-right:7px}.dot.o{background:transparent;border:1.5px solid var(--mute)}
.pdev{border:1.5px solid var(--line);border-radius:11px;padding:12px 14px;margin-top:10px}.pdev small{display:block;color:var(--mute);font-size:14px;margin-top:2px}.pdev .act{width:auto;margin-top:10px;justify-content:flex-start}.pdev .b{min-height:44px;font-size:15px}
.cog{position:relative;width:36px;height:36px;border:1.5px solid var(--line);border-radius:9px;background:var(--panel2);display:flex;align-items:center;justify-content:center}.cog.on{border-color:var(--acc);color:var(--acc)}
.menu{position:absolute;right:0;top:calc(100% + 6px);z-index:9;width:200px;background:var(--behind);border:1.5px solid var(--line);border-radius:10px;padding:5px;box-shadow:0 8px 24px rgba(0,0,0,.45);color:var(--text);font-weight:600;font-size:15px}.menu div{min-height:34px;padding:0 12px;display:flex;align-items:center;border-radius:7px}.menu div:first-child{background:var(--navon)}
.pdev{display:flex;justify-content:space-between;align-items:center;padding:9px 12px 9px 14px;margin-top:8px}.pdev .cog{width:44px;height:44px}.pdev .menu div{min-height:44px;font-size:16px}
.seg4{display:flex;border:1.5px solid var(--line);border-radius:9px;padding:3px;margin:8px 0 6px}.seg4 span{flex:1;text-align:center;padding:9px 4px;border-radius:6px;font-weight:600;font-size:15px}.seg4 .on{background:var(--acc);color:var(--on)}
.menu hr{border:0;border-top:1.5px solid var(--line);margin:5px 0}.menu .h{min-height:26px;font-size:13px;color:var(--mute);background:none!important}.menu .no{opacity:.45}.menu .t{justify-content:space-between}.menu .t.sel{background:var(--navon)}.menu div:first-child{background:none}
.role{font-weight:600}.disp{width:512px;height:128px;image-rendering:pixelated;border-radius:6px;border:1.5px solid var(--line);filter:sepia(.55);display:block}.dcap{font-size:14px;color:var(--mute);margin:0 0 6px;min-height:36px;display:flex;align-items:flex-end;max-width:512px}
</style>""")
COG = '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><circle cx="12" cy="12" r="3.2"/><path d="M10.3 2.8h3.4l.5 2.6 1.9.8 2.2-1.5 2.4 2.4-1.5 2.2.8 1.9 2.6.5v3.4l-2.6.5-.8 1.9 1.5 2.2-2.4 2.4-2.2-1.5-1.9.8-.5 2.6h-3.4l-.5-2.6-1.9-.8-2.2 1.5-2.4-2.4 1.5-2.2-.8-1.9-2.6-.5v-3.4l2.6-.5.8-1.9-1.5-2.2 2.4-2.4 2.2 1.5 1.9-.8z" transform="translate(1.1 .55) scale(.91)"/></svg>'

NAV = ["In-game", "Set list", "Media", "Mixer", "Setup"]
TABS = ["OV DJ Engine", "Network", "Sound", "Game", "Venues", "Controllers", "Spotify", "Look"]
# name, where, connected, role, time, how
D = [("Bench laptop", "This computer", 1, "Admin", "Stays", "Engine password"), ("DJ booth PC", "In use by Kim", 1, "DJ", "Stays", "Password, as Kim"),
     ("DJ’s iPad", "Connected", 1, "DJ", "Stays", "QR code, from Bench laptop"), ("iPhone", "Connected", 1, "Volunteer", "4 h 10 min left", "QR code, from Bench laptop"),
     ("Café screen", "Last here 20 min ago", 0, "Viewer", "Kept", "PIN")]
ROLES = ["Admin", "DJ", "Volunteer", "Viewer"]

def menu(items):
    return '<div class="menu">' + "".join("<hr>" if i is None else f'<div class="{c}">{i}</div>' for i, c in items) + "</div>"

def device_menu():
    return menu([("Role", "h")] + [(f"<span>{r}</span><span>{'✓' if r == 'Volunteer' else ''}</span>", "t sel" if r == "Volunteer" else "t") for r in ROLES] + [(None, ""), ("Keep this device", ""), ("Forget…", "")])

def cog(inner=""):
    return f'<div class="cog {"on" if inner else ""}">{COG}{inner}</div>'

def dot(on):
    return f'<i class="dot {"" if on else "o"}"></i>'

def card(title, button, rows, text=""):
    return f'<div class="card" style="margin-top:0"><div class="top"><b>{title}</b><span class="b">{button}</span></div>{text}<div style="margin-top:8px">{rows}</div></div>'

def desk(cap, inner, high):
    tabs = "".join(f'<span class="{"on" if t == TABS[0] else ""}">{t}</span>' for t in TABS)
    nav = "".join(f'<div class="{"on" if t == "Setup" else ""}">{t}</div>' for t in NAV)
    return f'<div><div class="cap">{cap}</div><div class="desk" style="height:{high}px;width:1080px"><div class="nav">{nav}</div><div class="pg" style="width:950px"><div class="tabs">{tabs}</div>{inner}</div></div></div>'

def row(cells, last, cols):
    return f'<div class="dev" style="grid-template-columns:{cols}">' + "".join(f"<div><b>{a}</b><small>{b}</small></div>" for a, b in cells) + last + "</div>"

def devices():
    rows = "".join(row([(dot(on) + n, w), (r, "Role"), (t, h)], cog(device_menu() if n == "iPhone" else ""), "1.1fr .6fr 1.2fr auto") for n, w, on, r, t, h in D)
    return desk("1. OV DJ Desktop, Setup › OV DJ Engine, as an Admin sees it: each device has a role, and the cog changes it", card("Paired devices", "Pair another device", rows), 670)

USERS = [("Admin", "You", "Admin", "1 computer", "Bench laptop"), ("Kim", "Here now", "DJ", "1 computer", "DJ booth PC"), ("Robin", "Last here 29 December", "DJ", "No computer", "")]
def users():
    rows = "".join(row([(dot(i < 2) + n, w), (r, "Role"), (c, h)], cog(menu([("Role", "h")] + [(f"<span>{x}</span><span>{'✓' if x == 'DJ' else ''}</span>", "t sel" if x == "DJ" else "t") for x in ROLES] + [(None, ""), ("New password…", ""), ("Log out", ""), ("Remove…", "")]) if n == "Kim" else ""), "1.1fr .6fr 1.2fr auto") for i, (n, w, r, c, h) in enumerate(USERS))
    return desk("3. OV DJ Desktop, the same page, further down: the users. The first Admin’s password is the Engine password", card("Users of OV DJ Desktop", "Add a user", rows, '<p style="font-size:14px;margin-top:3px">A computer with OV DJ Desktop logs in with a name and a password.</p>'), 585)

QR = '<svg width="150" height="150" viewBox="0 0 25 25" shape-rendering="crispEdges" style="background:#fff;border-radius:8px;padding:8px">' + "".join(f'<rect x="{x}" y="{y}" width="1" height="1" fill="#0a171c"/>' for x in range(25) for y in range(25)
      if (lambda a, b: (max(abs(a - 3), abs(b - 3)) in (0, 1, 3)))(x if x < 12 else 24 - x, y if y < 12 else 24 - y) and not (x > 16 and y > 16) or (x * 7 + y * 11 + x * y) % 5 < 2 and not ((x < 8 or x > 16) and y < 8 or x < 8 and y > 16)) + "</svg>"
def seg(on, names=ROLES[1:]):
    return '<div class="seg4">' + "".join(f'<span class="{"on" if n == on else ""}">{n}</span>' for n in names) + "</div>"
def dlg(cap, inner):
    return f'<div><div class="cap" style="width:425px">{cap}</div><div class="dlg">{inner}</div></div>'
def foot(a, b):
    return f'<div class="foot"><span class="b">{a}</span><span class="b go">{b}</span></div>'
def let_in():
    return dlg("2. Pair another device: the role is chosen first, and the code and the PIN carry it", f'<h1>Pair another device</h1><div class="lab">It may</div>{seg("Volunteer")}<p>Play shortcuts, change the score and the clock, and speak. Let in for 6 hours.</p>'
      f'<div style="display:flex;gap:20px;margin-top:16px;align-items:center">{QR}<div><p>A phone: scan this.</p><p style="margin-top:12px">Another computer: the PIN</p><div class="pin">048 213</div><p>4 min left</p></div></div><div class="foot"><span></span><span class="b">Close</span></div>')
def add():
    return dlg("4. Add a user", f'<h1>Add a user</h1><div class="lab">Name</div><div class="f on" style="height:42px;margin:8px 0">Alex</div><div class="lab">Password</div><div class="f" style="height:42px;margin:8px 0"><span style="color:var(--mute)">At least 8 characters</span><small>Hide</small></div><div class="lab">It may</div>{seg("DJ", ROLES)}<p>Everything in a game, and Planning, Media and game types. Not the network, updates or devices.</p>{foot("Cancel", "Add")}')
def login():
    return dlg("5. Another laptop logs in. Without a name it is the first Admin", f'<h1>Pair with ovdj.local</h1><div class="lab">User</div><div class="f" style="height:42px;margin:8px 0">Kim</div><div class="lab">Password</div><div class="f on" style="height:42px;margin:8px 0"><span>•••••••••••</span><small>Show</small></div><div class="lnk">Use a PIN instead</div>{foot("Cancel", "Pair")}')

def web():
    rows = "".join(f'<div class="pdev"><div><b>{dot(on)}{n}</b><small>{r} · {t}</small><small>{h}</small></div>{cog(device_menu() if n == "iPhone" else "")}</div>' for n, w, on, r, t, h in D)
    return f'<div><div class="cap">6. OV DJ Web, ⋯ › Paired devices, for an Admin</div><div class="phone" style="height:750px"><div class="top"><h1>Paired devices</h1><span class="x">✕</span></div>{rows}</div></div>'

def panel():
    caps = ["Held for 5 s from when the display lights", "Held for 20 s", "Let go after 5 s: it asks. The rows take turns", "… and the other two rows", "The button is held for the yes", "Done. The first device that pairs is the Admin"]
    def one(i, sv):
        return f'<div><div class="dcap">{caps[i]}</div><img class="disp" src="panel-{"sv" if sv else "en"}-{i}.png"></div>'
    return '<div class="cap">7. The box’s display, drawn by its own program: the two resets</div>' + "".join(f'<div class="row" style="margin-bottom:12px;gap:20px">{"".join(one(i, sv) for i in trio)}</div>' for sv, trio in ((0, (0, 1, 2)), (0, (3, 4, 5)), (1, (0, 1, 2)), (1, (3, 4, 5))))

for l in ("", "light"):
    body = f'<div class="look {l}"><h2>#846: a role for each device and each user, and a reset in two steps</h2><div class="row">{devices()}{let_in()}</div><div style="height:22px"></div><div class="row">{users()}{add()}</div><div style="height:22px"></div><div class="row">{login()}{web()}</div><div style="height:22px"></div>{panel()}</div>'
    (here / f"index{'-' + l if l else ''}.html").write_text(f'<!doctype html><meta charset="utf-8"><title>#846</title>\n{css}\n{body}\n')
