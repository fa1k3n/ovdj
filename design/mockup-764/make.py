# Writes index.html: the look is that of ../mockup-641. Needs segno (the QR codes are real ones, of made-up names). display.png is drawn by ovdj-panel's own code.
import pathlib, re, segno
here = pathlib.Path(__file__).parent
css = re.search(r"<style>.*?</style>", (here / "../mockup-641/index.html").read_text(), re.S)[0]
css = css.replace("</style>", """
.qr{background:#fff;border-radius:10px;padding:0;display:block;margin:0 auto}
.two{display:flex;gap:8px;margin:14px 0 16px}.two span{flex:1;text-align:center;border:1.5px solid var(--line);border-radius:9px;min-height:44px;display:flex;align-items:center;justify-content:center;font-weight:600;color:var(--mute)}.two .on{background:var(--navon);color:var(--text);border-color:var(--acc)}
.mid{text-align:center}.phone p{margin-top:12px}.top{display:flex;justify-content:space-between;align-items:center}.x{width:44px;height:44px;border:1.5px solid var(--line);border-radius:9px;display:flex;align-items:center;justify-content:center;font-size:18px}
.pin{font-size:32px;font-weight:700;letter-spacing:3px;margin:6px 0}.tick{display:flex;gap:10px;align-items:center;min-height:44px;font-size:15px}.tick i{width:20px;height:20px;border:1.5px solid var(--line);border-radius:5px;background:var(--field)}
.in{border:1.5px solid #4ad07a;border-radius:11px;padding:14px;margin-top:14px}.look.light .in{border-color:#4f5f00}
.cols{display:flex;gap:44px;margin-top:14px}.cols>div{width:226px}.cols h3{font-size:15px;margin-bottom:10px}.cols p{font-size:14px;color:var(--mute);margin-top:10px}
.phone{height:640px}.disp{width:768px;height:192px;image-rendering:pixelated;border-radius:6px;border:1.5px solid var(--line);filter:sepia(.55)}
.card.said{margin:0;width:390px}
</style>""")
def qr(text, px):
    q = segno.make(text, error="m", micro=False)
    n = len(q.matrix); k = px / (n + 8)
    d = "".join(f"M{x+4} {y+4}h1v1h-1z" for y, r in enumerate(q.matrix) for x, b in enumerate(r) if b)
    return f'<svg class="qr" width="{px}" height="{px}" viewBox="0 0 {n+8} {n+8}" shape-rendering="crispEdges"><path d="{d}" fill="#000"/></svg>'
WIFI, PAIR = "WIFI:T:WPA;S:OV DJ;P:kwmfr-tbqzd-hnxya;;", "http://ovdj.local/#pair=K7QM2XWD9RTB4HNC"
head = '<div class="top"><h1>Pair another device</h1><span class="x">✕</span></div>'
two = lambda n: '<div class="two">' + "".join(f'<span class="{"on" if i == n else ""}">{t}</span>' for i, t in enumerate(["1 Wi-Fi", "2 Pair", "PIN"])) + "</div>"
phone = lambda cap, inner: f'<div><div class="cap">{cap}</div><div class="phone">{inner}</div></div>'
tick = '<div class="tick"><i></i><span>View only</span></div>'
def web():
    return phone("OV DJ Web, ⋯ › Pair another device. First the Wi-Fi", f'''{head}{two(0)}{qr(WIFI, 290)}<p class="mid"><b>Point the new phone’s camera here</b></p><p class="mid hint">It joins the Wi-Fi OV DJ. If it says that there is no internet, stay on it.</p><div class="foot"><span></span><span class="b go">Next</span></div>''') \
      + phone("Then the code that lets it in", f'''{head}{two(1)}{qr(PAIR, 290)}<p class="mid"><b>Point the new phone’s camera here</b></p><p class="mid hint">Good for 5 min, and for one device. Made by Bench laptop.</p>{tick}''') \
      + phone("When it is in, this device says so", f'''{head}{two(1)}<div class="in"><b>iPhone is in</b><p class="hint">It may do everything that this device may.</p></div><div class="foot"><span class="b">Close</span><span class="b go">Let in one more</span></div>''') \
      + phone("The new phone, a second after its camera", '''<div style="margin-top:4px"><h1>OV DJ</h1><p>In-game, as on every device.</p></div><div class="in"><b>Paired as iPhone</b><p class="hint">Bench laptop let this device in.</p></div>''')
def desk():
    tabs = "".join(f'<span class="{"on" if t == "OV DJ Engine" else ""}">{t}</span>' for t in ["OV DJ Engine", "Network", "Sound", "Game", "Venues", "Controllers", "Spotify", "Look"])
    nav = "".join(f'<div class="{"on" if t == "Setup" else ""}">{t}</div>' for t in ["In-game", "Set list", "Media", "Mixer", "Setup"])
    return f'''<div><div class="cap">OV DJ Desktop, Setup › OV DJ Engine › Pair another device: all three at once</div><div class="desk" style="height:560px"><div class="nav">{nav}</div><div class="pg"><div class="tabs">{tabs}</div>
<div class="card" style="margin-top:0"><b>Paired computers</b><div style="display:flex;gap:10px;margin-top:12px"><span class="b">Hide the codes</span><span class="b">Forget this computer</span></div>
<div class="cols"><div><h3>1. Join the Wi-Fi</h3>{qr(WIFI, 226)}<p>With the phone’s camera. The Wi-Fi is OV DJ.</p></div><div><h3>2. Let it in</h3>{qr(PAIR, 226)}<p>Good for 5 min, and for one device. Made by Bench laptop.</p>{tick}</div><div><h3>Or type this PIN on it</h3><div class="pin">482 913</div><p>For a computer, or a phone without a camera.</p></div></div></div></div></div></div>'''
def look(l):
    return f'''<div class="look {l}"><h2>#764: QR codes on a paired device, where OV DJ Engine is a box</h2><div class="row">{web()}</div>
<div style="height:26px"></div><div class="row">{desk()}<div style="width:660px"><div class="cap">The box’s display while no device is connected (enlarged; the code itself is 17 mm wide)</div><img class="disp" style="width:660px;height:165px" src="display.png">
<div class="cap" style="margin-top:22px">On a venue’s network</div><div class="card" style="margin:0"><p>There is no code for the Wi-Fi: Engine never gives away the venue’s password. The code that lets a phone in is still there.</p></div></div></div></div>'''
for name in ("", "light"):
    (here / f"index{'-' + name if name else ''}.html").write_text(f'<!doctype html><meta charset="utf-8"><title>#764</title>\n{css}\n{look(name)}\n')
