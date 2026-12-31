// The mockups of #765 (Mixer in OV DJ Web) and #768 (the paired devices), drawn in the real page over the fake server.
//   node design/mockup-765/shoot.mjs      writes design/ux/765-*.png and 768-*.png
import { spawn } from 'node:child_process'; import path from 'node:path'; import { fileURLToPath } from 'node:url';
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..'), W = root + '/clients/ovcp-web', OUT = root + '/design/ux';
const { launch } = await import(W + '/dev/browser.mjs'), P = 15796, B = `http://127.0.0.1:${P}`;
const f = spawn(process.execPath, [W + '/dev/fake.mjs', '--port', P], { stdio: 'ignore' }); await new Promise(r => setTimeout(r, 1500));
const b = await launch();
const CSS = `
.mx{position:absolute;inset:0;display:flex;flex-direction:column;gap:12px;padding:16px 20px;background:none;overflow:hidden}
.mx>p{color:var(--mute);font-size:15px}
.strips{flex:1;min-height:0;display:flex;gap:14px;max-height:620px}
.mxs{width:150px;display:flex;flex-direction:column;align-items:center;gap:2px;padding:14px 12px 12px;background:var(--menu);border:1px solid var(--line);border-radius:12px}
.mxs.master{margin-left:14px;background:color-mix(in srgb,var(--acc) 10%,var(--menu))}.mxs.low{border:2px solid var(--danger)}
.mxs b{font-size:17px}.mxs span{font-variant-numeric:tabular-nums}.mxs.low span{color:var(--danger);font-weight:600}
.way{flex:1;width:86px;position:relative;margin:10px 0}.way:before{content:"";position:absolute;left:50%;margin-left:-3px;top:22px;bottom:22px;width:6px;border-radius:3px;background:var(--capsule)}
.way u{position:absolute;left:0;width:12px;height:1px;background:var(--mute);opacity:.6}
.knob{position:absolute;left:6px;right:6px;height:44px;border-radius:8px;background:color-mix(in srgb,var(--acc) 70%,var(--menu))}.low .knob{background:color-mix(in srgb,var(--danger) 70%,var(--menu))}
.knob:after{content:"";position:absolute;left:8px;right:8px;top:21px;height:2px;background:var(--menu)}
.mxs button{width:100%;height:52px;border-radius:9px;border:1px solid var(--line);background:var(--panel2);font-weight:700;text-align:center}.mxs button.on{background:var(--danger);border-color:var(--danger);color:#fff}
.reddot{position:absolute;top:6px;right:18px;width:11px;height:11px;border-radius:6px;background:var(--danger)}
.looksonly .way,.looksonly button{opacity:.45}
@media (max-width:599px){.mx{padding:12px}.strips{gap:8px}.mxs{flex:1;min-width:104px;padding:12px 8px 8px}.mxs.master{margin-left:0}}
.dv .srow{gap:12px;min-height:72px;padding:10px 0}.dv .me{margin-left:8px;padding:1px 9px;border-radius:9px;background:var(--navon);color:var(--acc);font-size:13px;font-weight:600}
.dv .here{color:var(--ok)}.dv .btnx{flex:none;height:44px;min-width:96px;text-align:center}.dv .me{white-space:nowrap}.dv .ask{border-color:var(--danger)}.dv .sure{background:var(--danger);border-color:var(--danger);color:#fff}
.dv .btns{display:flex;gap:12px}@media (max-width:599px){.dv .srow{flex-direction:row!important;flex-wrap:nowrap;align-items:center}.dv .srow .lbl{flex:1 1 0;min-width:0}.dv .srow.askrow{flex-direction:column!important;align-items:stretch}.dv .srow.askrow .lbl{flex:none}.askrow .btns .btnx{flex:1}}`;
const strip = (name, level, muted, master) => `<div class="mxs${master ? ' master' : ''}${muted || !level ? ' low' : ''}"><b>${name}</b><span>${muted ? 'Muted' : level + ' %'}</span>
  <div class="way">${[0, 25, 50, 75, 100].map(y => `<u style="top:calc(22px + (100% - 44px) * ${y / 100})"></u>`).join('')}<div class="knob" style="top:calc((100% - 44px) * ${(100 - level) / 100})"></div></div>
  ${master ? '' : `<button class="${muted ? 'on' : ''}">${muted ? 'Unmute' : 'Mute'}</button>`}</div>`;
const ICON = '<svg width="22" height="22" viewBox="0 0 24 24"><path d="M5 4v6M5 14v6M12 4v2M12 10v10M19 4v9M19 17v3M3 12h4M10 8h4M17 15h4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>';
async function page(w, h, { light, lang = 'en' } = {}) {
  const c = await b.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: w < 600 ? 2 : 1 }); await c.addInitScript(l => localStorage.setItem('rinkdj.lang', l), lang);
  const p = await c.newPage(); await p.goto(B + '/'); await p.waitForSelector('#conn.ok'); await p.addStyleTag({ content: CSS });
  await p.evaluate(i => { const s = document.getElementById('nav-setup'), n = s.cloneNode(true); n.id = 'nav-mixer'; n.classList.remove('on'); const g = n.querySelector('svg'); g.outerHTML = i; [...n.childNodes].filter(x => x.textContent.trim() === 'Setup').forEach(x => x.textContent = 'Mixer'); s.before(n); }, ICON);
  if (light) { await p.click('#nav-setup'); await p.click('[data-page=screen]'); await p.click('[data-skin=light]'); await p.click('#nav-game'); }
  await p.waitForTimeout(500); return p;
}
async function mixer(name, w, h, strips, more = {}) {
  const p = await page(w, h, more), dot = strips.includes(' low"');
  await p.evaluate(([s, dot, here, ro]) => {
    if (dot) document.getElementById('nav-mixer').insertAdjacentHTML('beforeend', '<i class="reddot"></i>');
    if (!here) return;
    document.getElementById('nav-game').classList.remove('on'); document.getElementById('nav-mixer').classList.add('on');
    const st = document.getElementById('stage'); for (const c of st.children) if (!c.matches('.now,#now')) c.style.display = 'none';
    st.insertAdjacentHTML('beforeend', `<div class="mx${ro ? ' looksonly' : ''}" style="bottom:var(--foot)"><p>${ro ? 'This device is view only: it sees the levels and changes nothing.' : 'At 100 % a fader changes nothing. Down, it is quieter.'}</p><div class="strips">${s}</div></div>`);
  }, [strips, dot, more.here !== false, more.ro]);
  await p.waitForTimeout(300); await p.screenshot({ path: `${OUT}/${name}.png` }); await p.context().close();
}
const all = strip('Music', 70) + strip('Effects', 100) + strip('Master', 100, false, true), muted = strip('Music', 70, true) + strip('Effects', 100) + strip('Master', 100, false, true);
await mixer('765-mixer-phone', 390, 844, all); await mixer('765-mixer-phone-muted', 390, 844, muted); await mixer('765-in-game-muted', 390, 844, muted, { here: false });
await mixer('765-mixer-tablet', 1180, 820, muted); await mixer('765-mixer-tablet-light', 1180, 820, all, { light: true });

const row = (name, access, when, { me, ask, lease } = {}) => ask
  ? `<div class="srow askrow"><div class="lbl"><b>Forget ${name}?</b><span>It loses its place at once, and must pair again with a PIN to come back.</span></div><div class="btns"><button class="btnx">Cancel</button><button class="btnx sure">Forget</button></div></div>`
  : `<div class="srow"><div class="lbl"><b>${name}${me ? '<i class="me" style="font-style:normal">This device</i>' : ''}</b><span>${access} · ${when}${lease ? ` · ${lease}` : ''}</span></div><button class="btnx">Forget…</button></div>`;
const here = '<em class="here" style="font-style:normal">here now</em>';
async function devices(name, w, h, rows, more = {}) {
  const p = await page(w, h, more); await p.click('#nav-setup'); await p.click('#subnav [data-page=gametype]'); await p.waitForTimeout(300);
  await p.evaluate(rows => {
    const t = document.querySelector('#subnav [data-page=gametype]').cloneNode(); t.textContent = 'Devices'; t.dataset.page = 'devices';
    const nav = document.getElementById('subnav'); for (const x of nav.children) x.classList.remove('on'); t.classList.add('on'); document.getElementById('enginetab').before(t);
    const s = document.querySelector('.page[data-page=gametype]'); s.innerHTML = `<div class="sp-h">Devices</div><div class="sp-s">The phones, tablets and computers that are let in. Forget one that is lost, or whose owner has left.</div><div class="card setcard dv">${rows}</div>`;
    nav.scrollLeft = 9999;
  }, rows);
  await p.waitForTimeout(300); await p.screenshot({ path: `${OUT}/${name}.png` }); await p.context().close();
}
const list = (x, l) => row('Desk laptop', 'Full access', here, { lease: l && 'kept' }) + row('Phone at the bench', 'Full access', here, { me: true, lease: l && 'kept' }) + row('Old phone', 'Full access', 'last here 12 Dec', { ask: x }) + row('Tablet at the door', 'Looks only', 'last here 20 min ago', { lease: l && '4 h left' });
await devices('768-devices-phone', 390, 844, list()); await devices('768-devices-phone-ask', 390, 844, list(true));
await devices('768-devices-tablet-light', 1180, 820, list(true), { light: true });
await b.close(); f.kill();
