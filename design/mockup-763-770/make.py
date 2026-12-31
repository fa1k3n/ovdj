# Writes index.html and index-light.html: the look is that of #764's picture (style.html). Names are made up.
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
</style>""")
dlg = lambda cap, inner: f'<div><div class="cap" style="width:425px;min-height:38px">{cap}</div><div class="dlg">{inner}</div></div>'
foot = lambda a, b, off="": f'<div class="foot"><span class="b">{a}</span><span class="b go {off}">{b}</span></div>'
where = '<p style="margin-top:8px"><b>Where is the PIN?</b> On OV DJ Engine’s own display, or on a device that is in: <b>Pair another device</b>.</p>'
def dialogs():
    return dlg("1. A new laptop. The dialog of today, with one line more", f'<h1>Pair with ovdj.local</h1><p>OV DJ Engine does not know this computer yet.</p><div class="f pin on">000000</div>{where}<div class="lnk">Use the password instead</div><p>With a PIN it is let in for 6 hours.</p>{foot("Cancel", "Pair", "no")}') \
      + dlg("2. With the password, from anywhere on the network", f'<h1>Pair with ovdj.local</h1><p>With the Engine password this computer stays paired.</p><div class="lab">Engine password</div><div class="f on" style="margin-top:8px"><span>•••••••••••</span><small>Show</small></div><p>It is the one that was chosen for OV DJ Engine, and not the Wi-Fi’s.</p><div class="lnk">Use a PIN instead</div>{foot("Cancel", "Pair")}') \
      + dlg("3. After five wrong ones. The PIN works still", f'<h1>Pair with ovdj.local</h1><p>With the Engine password this computer stays paired.</p><div class="lab">Engine password</div><div class="f off" style="margin-top:8px"><span></span><small>Show</small></div><p class="warn">Too many wrong passwords. Try again in 5 minutes.</p><div class="lnk">Use a PIN instead</div>{foot("Cancel", "Pair", "no")}') \
      + dlg("4. The guide of the first start, in OV DJ Desktop: under the Wi-Fi’s name and password", f'<h1>Set up OV DJ Engine</h1><p>…</p><div class="two2"><div><div class="lab">Name</div><div class="f">OV DJ</div></div><div><div class="lab">Password</div><div class="f"><span>puck-4-night</span><small>Hide</small></div></div></div><div class="lab">Engine password</div><div class="f" style="height:42px;margin:6px 0 8px;font-size:15px"><span style="color:var(--mute)">At least 8 characters</span><small>Hide</small></div><p>For your other computers with OV DJ Desktop: they pair with it, without a PIN. Leave it empty to do it later in Setup › OV DJ Engine.</p>{foot("Skip", "Save")}')
D = [("Bench laptop", "This computer", True, "Kept", "Paired by password", 1, ""), ("DJ’s iPad", "Connected", True, "Kept", "Paired by PIN", 1, "un"),
     ("iPhone", "Connected", True, "4 h 10 min left", "Paired by QR code, from Bench laptop", 1, "keep"), ("iPhone 2", "Connected", True, "Until it disconnects", "Its 6 hours are over", 1, "keep"),
     ("Scoreboard tablet", "Last here 20 min ago", False, "1 h 5 min left", "Paired by PIN, to look only", 0, "keep")]
COG = '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"><circle cx="12" cy="12" r="3.2"/><path d="M10.3 2.8h3.4l.5 2.6 1.9.8 2.2-1.5 2.4 2.4-1.5 2.2.8 1.9 2.6.5v3.4l-2.6.5-.8 1.9 1.5 2.2-2.4 2.4-2.2-1.5-1.9.8-.5 2.6h-3.4l-.5-2.6-1.9-.8-2.2 1.5-2.4-2.4 1.5-2.2-.8-1.9-2.6-.5v-3.4l2.6-.5.8-1.9-1.5-2.2 2.4-2.4 2.2 1.5 1.9-.8z" transform="translate(1.1 .55) scale(.91)"/></svg>'
def cog(k, name):
    """The cog of a device; iPhone's menu is open."""
    keep = {"keep": "Keep this device", "un": "Do not keep"}.get(k)
    menu = f'<div class="menu"><div>{keep}</div><div>Forget…</div></div>' if name == "iPhone" else ""
    return f'<div class="cog {"on" if menu else ""}">{COG}{menu}</div>'
def desk():
    tabs = "".join(f'<span class="{"on" if t == "OV DJ Engine" else ""}">{t}</span>' for t in ["OV DJ Engine", "Network", "Sound", "Game", "Venues", "Controllers", "Spotify", "Look"])
    nav = "".join(f'<div class="{"on" if t == "Setup" else ""}">{t}</div>' for t in ["In-game", "Set list", "Media", "Mixer", "Setup"])
    rows = "".join(f'<div class="dev"><div><b><i class="dot {"" if on else "o"}"></i>{n}</b><small>{s}</small></div><div><b>{l}</b><small>{h}</small></div><div></div>{cog(k, n)}</div>'.replace("<div></div>", "") for n, s, on, l, h, _, k in D)
    rows = rows.replace('class="dev"', 'class="dev" style="grid-template-columns:1fr 1.45fr auto"')
    return f'''<div><div class="cap">5. OV DJ Desktop, Setup › OV DJ Engine: the devices, and the password</div><div class="desk" style="height:570px;width:1080px"><div class="nav">{nav}</div><div class="pg" style="width:950px"><div class="tabs">{tabs}</div>
<div class="card" style="margin-top:0"><div class="top"><b>Paired devices</b><span class="b">Pair another device</span></div><div style="margin-top:8px">{rows}</div></div>
<div class="card" style="margin-top:14px"><div class="top"><div><b>Engine password</b><p style="font-size:14px;color:var(--mute);margin-top:3px">Set. Computers with OV DJ Desktop pair with it. Those that are paired stay so when it is changed.</p></div><div class="act"><span class="b">Change…</span><span class="b">Remove</span></div></div></div></div></div></div>'''
def web():
    rows = "".join(f'<div class="pdev"><div><b><i class="dot {"" if on else "o"}"></i>{n}</b><small>{l}</small><small>{h}</small></div>{cog(k, n)}</div>' for n, s, on, l, h, _, k in D)
    return f'''<div><div class="cap">6. OV DJ Web, ⋯ › Paired devices</div><div class="phone" style="height:570px"><div class="top"><h1>Paired devices</h1><span class="x">✕</span></div>{rows}<p class="hint" style="margin-top:14px">A device let in by a PIN or a QR code is forgotten after 6 hours, but never while it is in use.</p></div></div>'''
def ask():
    return f'''<div style="width:214px"><div class="cap">Forget… asks first</div><div class="card" style="margin:0"><b>Forget iPhone?</b><p style="font-size:14px;color:var(--mute);margin:8px 0 12px">It is out at once. To come back it needs a PIN or a QR code.</p><div class="act" style="width:auto;flex-direction:column"><span class="b" style="text-align:center">Cancel</span><span class="b" style="text-align:center">Forget</span></div></div></div>'''
for l in ("", "light"):
    body = f'<div class="look {l}"><h2>#763 and #770: the Engine password, and devices that are in for 6 hours. Only where OV DJ Engine is a box</h2><div class="row" style="gap:14px">{dialogs()}</div><div style="height:26px"></div><div class="row">{desk()}{web()}{ask()}</div></div>'
    (here / f"index{'-' + l if l else ''}.html").write_text(f'<!doctype html><meta charset="utf-8"><title>#763, #770</title>\n{css}\n{body}\n')
