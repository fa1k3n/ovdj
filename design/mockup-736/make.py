# Writes index.html: the look is that of ../mockup-641.
import pathlib, re
here = pathlib.Path(__file__).parent
css = re.search(r"<style>.*?</style>", (here / "../mockup-641/index.html").read_text(), re.S)[0]
css = css.replace("</style>", """
.lst{background:var(--panel2);border:1.5px solid var(--acc);border-radius:9px;padding:5px;margin-top:6px}.lst div{padding:9px 11px;border-radius:7px}.lst .cur{background:var(--navon);font-weight:700}
.sel{border:2px solid var(--acc)}.desk .srow .txt{width:280px}
.oled{width:512px;height:128px;overflow:hidden;background:#050505;color:#ffe9b0;border-radius:6px;border:1.5px solid var(--line);padding:16px 22px}.oled b{font-size:42px;line-height:1.1;display:block}.oled span{font-size:20px;opacity:.75}
.ask{border:1.5px solid var(--acc);border-radius:11px;padding:14px;margin-top:14px}.ask .foot{margin-top:12px}
.phone{height:560px}table{border-collapse:collapse}td{padding:7px 22px 7px 0;vertical-align:top;border-bottom:1px solid var(--line)}td:first-child{font-weight:700;white-space:nowrap}
</style>""")
SAYS = {"Headphones": "Low, for earbuds and headphones in OV DJ Engine itself.",
    "Mic input": "For a mixer with microphone inputs only. Turn its phantom power (48 V) off, or use a DI box.",
    "Line": "For most small mixers and amplifiers.",
    "Full": "As loud as it goes, for a professional mixer."}
sel = lambda at, open_=False: f'<div class="txt{" sel" if open_ else ""}"><span>{at}</span><span>▾</span></div>'
lst = lambda at: '<div class="lst">' + "".join(f'<div class="{"cur" if n == at else ""}">{n}</div>' for n in SAYS) + "</div>"
def phone(cap, at, more=""):
    return f'''<div><div class="cap">{cap}</div><div class="phone"><h1>Sound</h1><p>What OV DJ Engine is plugged into.</p><div class="card">
<label>Output level</label>{sel(at)}<div class="hint">{SAYS[at]}</div>{more}</div></div></div>'''
ask = '<div class="ask"><b>Louder: take the earbuds off first</b><p>From Headphones to Line.</p><div class="foot"><span class="b">Cancel</span><span class="b go">Change to Line</span></div></div>'
def desk():
    tabs = "".join(f'<span class="{"on" if t == "Sound" else ""}">{t}</span>' for t in "Server Network Sound Game Venues Controllers Spotify Look Admin".split())
    nav = "".join(f'<div class="{"on" if t == "Setup" else ""}">{t}</div>' for t in ["In-game", "Set list", "Media", "Mixer", "Setup"])
    return f'''<div><div class="cap">OV DJ Desktop: first on Setup › Sound, the list open</div><div class="desk" style="height:470px"><div class="nav">{nav}</div><div class="pg"><div class="tabs">{tabs}</div>
<div class="card" style="margin-top:0;padding:4px 20px"><div class="srow" style="align-items:flex-start"><div><b>Output level</b><p>What OV DJ Engine is plugged into. {SAYS["Line"]}</p></div><div>{sel("Line", True)}{lst("Line")}</div></div></div>
<div class="card" style="opacity:.55"><b>Equally loud songs</b><p>Loud songs are lowered and quiet ones raised … (as today)</p></div></div></div></div>'''
def look(l):
    return f'''<div class="look {l}"><h2>#736: Output level, only where OV DJ Engine is a box</h2><div class="row">
{phone("OV DJ Web: a new page, Setup › Sound", "Line")}{phone("The choice says what to mind", "Mic input")}{phone("Up from Headphones: asks once", "Headphones", ask)}
<div><div class="cap">The text of each choice</div><div class="card" style="margin:0;width:430px"><table>{"".join(f"<tr><td>{n}</td><td>{t}</td></tr>" for n, t in SAYS.items())}</table></div></div></div>
<div style="height:26px"></div><div class="row">{desk()}<div><div class="cap">The box’s display, 4 seconds after a change</div><div class="oled"><b>Line</b><span>Output level</span></div></div></div></div>'''
(here / "index.html").write_text(f'<!doctype html><meta charset="utf-8"><title>#736</title>\n{css}\n{look("")}{look("light")}\n')
