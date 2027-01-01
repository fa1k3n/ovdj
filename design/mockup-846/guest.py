# Writes guest.html and guest-light.html: the Guest's own screen (#846). Songs and names are made up; the look is that of make.py.
import pathlib, runpy
here = pathlib.Path(__file__).resolve().parent
m = runpy.run_path(str(here / "make.py"))
css = m["css"].replace("</style>", """
.g{width:330px;height:640px;padding:18px 16px}.g h1{font-size:23px}.g p{margin-top:4px;font-size:15px}.now{display:flex;gap:12px;align-items:center;background:var(--panel);border:1.5px solid var(--line);border-radius:13px;padding:12px;margin-bottom:14px}
.art{width:58px;height:58px;border-radius:8px;flex:none}.now small,.it small{display:block;color:var(--mute);font-size:14px}.now b{font-size:17px}.bigb{min-height:60px;border-radius:13px;background:var(--acc);color:var(--on);font-weight:700;font-size:20px;display:flex;align-items:center;justify-content:center}
.bigb.off{opacity:.45}.it{display:flex;justify-content:space-between;gap:10px;align-items:center;border-top:1.5px solid var(--line);padding:10px 0;min-height:56px}.it:first-of-type{border-top:0}.it>b,.it>span{font-size:14px;color:var(--mute);white-space:nowrap}.it .s{color:var(--acc)}
.lane{min-height:74px;border-radius:13px;border:2px solid var(--c);background:color-mix(in srgb,var(--c) 22%,var(--panel));display:flex;flex-direction:column;justify-content:center;padding:0 16px;margin-top:10px}.lane b{font-size:20px}.lane small{color:var(--mute);font-size:14px}
.ok{margin:auto 0;text-align:center}.ok i{display:inline-flex;width:72px;height:72px;border-radius:50%;background:var(--acc);color:var(--on);font-size:40px;align-items:center;justify-content:center;font-style:normal;margin-bottom:14px}
.sec{font-weight:600;color:var(--mute);font-size:15px;margin:14px 0 2px;display:flex;justify-content:space-between}
</style>""")
LANES = [("Afterglow", "#7f9fb0", "Comes at random"), ("Mingle", "#a99cf0", "Comes at random"), ("Groove", "#5fb8e0", "Comes at random"), ("Sing-along", "#e9c24d", "Comes at random"), ("Party", "#e88a5a", "Plays now · comes at random"), ("Peak", "#e0677d", "Comes at random")]
art = lambda a, b: f'<div class="art" style="background:linear-gradient(135deg,{a},{b})"></div>'
NOW = f'<div class="now">{art("#e88a5a", "#7a2f4a")}<div><small>Now playing · Party</small><b>Midnight Tram</b><small>The Norrvik Five</small></div></div>'
def phone(cap, inner):
    return f'<div><div class="cap" style="width:330px">{cap}</div><div class="phone g">{inner}</div></div>'
def it(a, b, c, k=""):
    return f'<div class="it"><div><b style="font-size:16px;color:var(--text)">{a}</b><small>{b}</small></div><span class="{k}">{c}</span></div>'
def top(t):
    return f'<div class="top" style="margin-bottom:8px"><h1>{t}</h1><span class="x">✕</span></div>'
def screens():
    return (phone("A. Scanned for the first time: a name, and nothing else", '<div style="margin:auto 0"><h1>Add a song to the party</h1><p>What shall we call you? It is shown beside your songs.</p><div class="txt" style="margin:18px 0;min-height:52px;font-size:18px">Mika</div><div class="bigb">Start</div></div>')
      + phone("B. The guest’s screen", NOW + '<div class="bigb">Add a song</div><div class="sec"><span>My songs</span><span>1 of 3 left</span></div>' + it("Glass Parade", "Party", "Waiting") + it("Slow Lantern", "Mingle", "Waiting") + it("Kettle Drum Kids", "Party", "Played") + '<div class="sec"><span>Comes next</span></div>' + it("Ferris Wheel", "Added by Alex", "Party"))
      + phone("C. Add a song: first where", top("Where?") + "".join(f'<div class="lane" style="--c:{c}"><b>{n}</b><small>{s}</small></div>' for n, c, s in LANES))
      + phone("D. Then which: a link, or the library", top("Party") + '<div class="txt" style="min-height:52px;color:var(--mute)">Search, or paste a Spotify link</div><p style="font-size:14px;margin-top:8px">In Spotify: Share, then Copy link. Hold a finger in the field to paste.</p><div style="margin-top:10px">' + "".join(it(a, b, "Add", "s") for a, b in [("Glass Parade", "Harbour Lights"), ("Copper Skies", "Harbour Lights"), ("Ten Past Two", "Saga Lind"), ("Winter Coats", "The Norrvik Five"), ("Paper Boats", "Saga Lind")]) + "</div>")
      + phone("E. Done. In a lane that plays in order it says how many songs come before", '<div class="ok"><i>✓</i><h1>Your song is in Party</h1><p>Party is shuffled, so it comes when it comes.</p></div><div class="bigb">OK</div>'))
def more():
    rows = "".join(m["row"]([(m["dot"](on) + n, w), (r, "Role"), (t, h)], m["cog"](), "1.1fr .6fr 1.2fr auto") for n, w, on, r, t, h in m["D"][:2])
    g = m["row"]([(m["dot"](1) + "7 guests", "5 connected"), ("Guest", "Role"), ("6 hours each", "The guests’ code, renewed 31 December")], '<span class="b" style="min-height:36px;font-size:14px">Show</span>', "1.1fr .6fr 1.2fr auto")
    lane = '<div class="card" style="margin:0;width:430px"><b>Party, in Set list</b><div style="margin-top:6px">' + "".join(f'<div class="it"><div><b style="font-size:16px;color:var(--text)">{a}</b><small>{b}</small></div><span class="x" style="width:36px;height:36px">{"✕"}</span></div>' for a, b in [("Ferris Wheel", "Juniper Hall · added by Alex"), ("Glass Parade", "Harbour Lights · added by Mika"), ("Copper Skies", "Harbour Lights")]) + "</div></div>"
    return (phone("F. Three songs wait: no more now", NOW + '<div class="bigb off">Add a song</div><p style="text-align:center;margin-top:8px">You have 3 songs waiting. Add another when one has played.</p>')
      + phone("G. Guests are turned off", '<div class="ok"><h1>The party’s song list is closed</h1><p>Ask whoever runs the music.</p></div>')
      + f'<div><div class="cap">H. OV DJ Desktop: the guests are one line among the devices</div><div style="width:820px">{m["card"]("Paired devices", "Pair another device", rows + g)}</div><div class="cap" style="margin-top:16px">I. Who added a song, for an Admin, a DJ, a Volunteer and a Viewer. An Admin or a DJ takes it away with one press</div>{lane}</div>')
for l in ("", "light"):
    body = f'<div class="look {l}"><h2>#846: a guest’s own screen in OV DJ Web. The switch, the code to show and the page to print are in #832</h2><div class="row" style="gap:20px">{screens()}</div><div style="height:22px"></div><div class="row" style="gap:20px">{more()}</div></div>'
    (here / f"guest{'-' + l if l else ''}.html").write_text(f'<!doctype html><meta charset="utf-8"><title>#846, Guest</title>\n{css}\n{body}\n')
