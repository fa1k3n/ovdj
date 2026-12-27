// The mockup of OV DJ Web's bar and transition buttons (#419): the real page against dev/fake.mjs, with what is new laid over it.
//   node design/mockup-419-web/shots.mjs DIR
import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const here = path.dirname(fileURLToPath(import.meta.url)), dev = path.join(here, '../../clients/ovcp-web/dev');
const { launch } = await import(path.join(dev, 'browser.mjs'));
const out = process.argv[2], PORT = 18000 + Math.floor(Math.random() * 2000), BASE = `http://127.0.0.1:${PORT}`;

const css = `
.side .over,.side .stop,.side .stopnow,#pz{display:none!important}
.trs{display:flex;gap:14px;justify-content:center}
.tr0{width:74px;height:74px;border-radius:12px;border:1.5px solid var(--line);background:var(--panel);display:grid;place-items:center;color:var(--text);flex:none}
.tr0 svg{width:36px;height:36px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
.tr0.armed{background:#eef3f4;color:#0c2a2c;border-color:#eef3f4;box-shadow:0 0 0 5px rgba(238,243,244,.22)}
body.light .tr0.armed{background:#073642;color:#fdf6e3;border-color:#073642;box-shadow:0 0 0 5px rgba(7,54,66,.2)}
.bar9{flex:none;position:relative;display:flex;align-items:center;gap:12px;height:68px;padding:0 20px;background:var(--bar);border-top:1px solid var(--line)}
.bar9 .run{position:absolute;left:0;top:-2px;height:3px;width:31%;background:var(--home)}
.bar9 .cover{width:46px;height:46px;border-radius:8px;flex:none}
.bar9 .w{flex:1;min-width:0;display:flex;align-items:baseline;gap:12px}
.bar9 .w b{font-size:20px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.bar9 .w i{font-style:normal;font-weight:600;color:var(--violet);white-space:nowrap}
.bar9 .left{font-size:19px;font-weight:700;font-variant-numeric:tabular-nums;white-space:nowrap}
.bar9 button{height:50px;border-radius:25px;padding:0 20px;font-weight:700;font-size:16px;background:#33545d;color:#eef3f4;display:flex;align-items:center;gap:9px;white-space:nowrap}
body.light .bar9 button{background:#cfdcd9;color:#073642}
.bar9 button svg{width:16px;height:16px;fill:currentColor}
.bar9 button.now,body.light .bar9 button.now{background:#8a2420;border:2px solid var(--danger);color:#fff}
.goes{position:absolute;right:10px;top:10px;width:36px;height:28px;border-radius:7px;border:1.5px solid var(--text);display:grid;place-items:center;background:var(--bg);z-index:2}
.goes svg{width:20px;height:20px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round}
body.heard .drawer{bottom:68px!important;height:auto!important}
@media (max-width:1023px){
  .bar9 .w i{display:none}
  .side{grid-template-columns:minmax(0,1fr) auto!important;align-items:center}
  .side .ann{grid-column:1!important;grid-row:1!important}.side .trs{grid-column:2;grid-row:1}
}
@media (max-width:599px){
  .goes{right:58px;top:12px}
  body:not(.over9) .bar9 .cover,body:not(.over9) .bar9 .w,body:not(.over9) .bar9 .left{display:none}
  .trs{gap:8px}.tr0{width:56px;height:56px}.tr0 svg{width:28px;height:28px}
  .bar9{height:auto;flex-wrap:wrap;gap:6px 8px;padding:8px 10px}
  .bar9 .cover{width:34px;height:34px}.bar9 .w{flex:1 1 55%;gap:8px}.bar9 .w b{font-size:16px}.bar9 .w i{font-size:13px}.bar9 .left{font-size:16px}
  body.heard .drawer{bottom:var(--b9)!important}
  .bar9 button{flex:1;justify-content:center;height:48px;padding:0 6px;font-size:14.5px;gap:7px}
}`;
const lay = ({ css, heard, over }) => {
  const add = (tag, cls, html) => { const e = document.createElement(tag); e.className = cls; e.innerHTML = html; return e; };
  const X = 'M3 7c9 0 9 10 18 10M3 17c9 0 9-10 18-10', icon = d => `<svg viewBox="0 0 24 24"><path d="${d}"/></svg>`;
  document.head.append(add('style', '', css));
  document.getElementById('ann').after(add('div', 'trs', [['Cut', 'M3 17h9V7h9', ''], ['Crossfade, 4 s', X, 'armed'], ['On the beat, 8 beats', 'M2.5 12h4l2.5-6 4 12 2.800-8 1.400 2h4.300', '']]
    .map(([t, d, c]) => `<button class="tr0 ${c}" title="${t}" aria-label="${t}">${icon(d)}</button>`).join('')));
  if (!heard) return;
  document.body.classList.add('heard');
  document.body.classList.toggle('over9', over);
  const c = document.getElementById('npcover').getAttribute('style') || '';
  const bar = add('div', 'bar9', `<div class="run"></div><div class="cover" style='${c.replaceAll("'", '')}'></div><div class="w"><b>${document.getElementById('nptitle').textContent}</b><i>Break music</i></div><span class="left">0:41 left</span>
    <button>${icon('M6 4h4v16H6zM14 4h4v16h-4z')}Pause</button><button>${icon('M5 5h14v14H5z')}Stop music</button><button class="now">${icon('M5 7l2-2 5 5 5-5 2 2-5 5 5 5-2 2-5-5-5 5-2-2 5-5z')}Stop now</button>`);
  document.getElementById('stage').append(bar);
  document.body.style.setProperty('--b9', bar.offsetHeight + (innerWidth < 600 ? document.getElementById('nav').offsetHeight : 0) + 'px');
  const pad = document.querySelector('[data-play="1-60"]');
  (pad.closest('.pad') || pad).append(add('span', 'goes', icon(X)));
};
const fake = spawn(process.execPath, [path.join(dev, 'fake.mjs'), '--port', String(PORT)], { stdio: ['ignore', 'pipe', 'inherit'] });
await new Promise(r => fake.stdout.once('data', r));
const browser = await launch();
const sleep = ms => new Promise(r => setTimeout(r, ms));
try {
  const sizes = { tablet: [1280, 800], portrait: [800, 1280], phone: [390, 844] };
  let n = 1;
  for (const [size, page_, heard, light] of [['tablet', 'game', true], ['tablet', 'game', false], ['tablet', 'songs', true], ['portrait', 'game', true], ['phone', 'game', true], ['phone', 'game', false], ['phone', 'songs', true], ['tablet', 'game', true, true], ['phone', 'game', true, true]]) {
    const [width, height] = sizes[size];
    const ctx = await browser.newContext({ viewport: { width, height }, deviceScaleFactor: size === 'phone' ? 2 : 1, hasTouch: true });
    const page = await ctx.newPage();
    await page.goto(BASE + '/');
    await page.waitForSelector('#conn.ok');
    await fetch(BASE + (heard ? '/fake/play?lane=1-20&clip=pause/organ-loop&at=19000&now=1' : '/fake/stop')).catch(() => {});
    if (!heard) await page.evaluate(() => document.getElementById('stop').click());
    if (heard) await page.waitForFunction(() => document.getElementById('nptitle').textContent !== 'Nothing playing');
    await sleep(heard ? 700 : 1800);
    if (page_ !== 'game') await page.click('#nav-' + page_);
    await page.evaluate(light => document.body.classList.toggle('light', !!light), light);
    await page.evaluate(lay, { css, heard, over: page_ !== 'game' });
    await sleep(400);
    await page.screenshot({ path: path.join(out, `419w-0${n++}-${size}-${page_}${heard ? '' : '-quiet'}${light ? '-light' : ''}.png`) });
    await ctx.close();
  }
} finally { await browser.close(); fake.kill(); }
