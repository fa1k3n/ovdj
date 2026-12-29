// The browser's half of web.py (#352): does the monkey's steps on the web screen, and says what is on it. A JSON line in, a JSON line out.
import readline from 'node:readline';
import { launch } from '../../clients/ovcp-web/dev/browser.mjs';

const base = process.argv[2];
const browser = await launch();
const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 }, hasTouch: true });
await ctx.route(u => u.host !== new URL(base).host, r => r.abort()); // nothing from anywhere else
// a link to elsewhere (a kit's own address) leaves the page: it does nothing here, also when it comes under a finger that was on its way to something else
await ctx.addInitScript(() => addEventListener('click', e => { const a = e.target.closest?.('a'); if (a && a.host !== location.host) { e.preventDefault(); window.away = a.href; } }, true));
const page = await ctx.newPage();
const faults = [];
page.on('pageerror', e => faults.push({ kind: 'page error', what: String(e.stack || e).slice(0, 900) }));
page.on('console', m => { if (m.type() === 'error' && !/Failed to load resource|WebSocket connection/.test(m.text())) faults.push({ kind: 'console', what: m.text().slice(0, 900) }); });
page.on('dialog', d => d.dismiss().catch(() => {}));
page.on('crash', () => faults.push({ kind: 'page crash', what: 'the page is gone' }));
ctx.on('page', p => { if (p !== page) p.close().catch(() => {}); });
const cdp = await ctx.newCDPSession(page);
await cdp.send('Debugger.enable'); // from the start: a page that is stuck does not let it in
const answers = () => Promise.race([page.evaluate(() => !!document.querySelector('#conn')).catch(() => false), new Promise(r => setTimeout(() => r(false), 5000).unref())]);
/** Where a page that does not answer is: the functions it is in, or that it waits. */
async function where() {
  const at = new Promise(r => cdp.once('Debugger.paused', e => r(e.callFrames.slice(0, 8).map(f => `${f.functionName || '(anonymous)'} ${f.url.split('/').pop()}:${f.location.lineNumber + 1}`).join(' < '))));
  cdp.send('Debugger.pause').catch(() => {});
  const said = await Promise.race([at, new Promise(r => setTimeout(() => r('no script runs'), 3000).unref())]);
  cdp.send('Debugger.resume').catch(() => {});
  return said;
}
const PRESS = 'button,input,select,summary,a,[data-play],[data-key],[data-lane],[tabindex]';

let last = null;
const ops = {
  open: async () => { await page.goto(base); await page.waitForSelector('#conn.ok', { timeout: 15000 }); },
  // the n-th of what can be pressed and is seen (n is of 0 to 1, so that a step can be done again on another page)
  click: async o => {
    const at = await page.evaluate(([sel, n]) => {
      const all = [...document.querySelectorAll(sel)].filter(e => { const r = e.getBoundingClientRect(); return r.width && r.height && getComputedStyle(e).visibility !== 'hidden' && !/spotify|forget/i.test(e.id + e.textContent) && !(e.host && e.host !== location.host); }); // a link to elsewhere (a kit's own address) leaves the page
      const e = all[Math.floor(n * all.length)];
      if (!e) return null;
      e.scrollIntoView({ block: 'nearest' });
      const r = e.getBoundingClientRect();
      return { x: r.x + r.width / 2, y: r.y + r.height / 2, what: (e.id || e.dataset.key || e.textContent.trim()).slice(0, 40) };
    }, [PRESS, o.n]);
    if (!at) return {};
    last = at;
    for (let i = 0; i < (o.times || 1); i++) o.touch ? await page.touchscreen.tap(at.x, at.y) : await page.mouse.click(at.x, at.y);
    return at;
  },
  drag: async o => {
    const { width: w, height: h } = page.viewportSize();
    await page.mouse.move(o.x * w, o.y * h); await page.mouse.down();
    await page.mouse.move(o.X * w, o.Y * h, { steps: 6 });
    if (o.key) await page.keyboard.press(o.key);
    await page.mouse.up();
  },
  key: async o => page.keyboard.press(o.key),
  type: async o => page.evaluate(([n, text]) => {
    const all = [...document.querySelectorAll('input:not([type=range]):not([type=checkbox])')].filter(e => e.offsetParent);
    const e = all[Math.floor(n * all.length)];
    if (!e) return;
    e.focus(); e.value = text;
    e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true }));
  }, [o.n, o.text]),
  resize: async o => page.setViewportSize({ width: o.w, height: o.h }),
  reload: async () => { await page.reload(); },
  offline: async o => { await ctx.setOffline(true); await page.waitForTimeout(o.ms); await ctx.setOffline(false);
    // the browser's own error page is nobody's fault
    if (!await page.evaluate(() => location.protocol.startsWith('http')).catch(() => false)) await page.goto(base);
  },
  look: async () => page.evaluate(() => ({
    up: !!document.querySelector('#conn.ok'), hit: window.hit || 0, nodes: document.querySelectorAll('*').length,
    pads: document.querySelector('#pads')?.offsetParent ? Object.fromEntries([...document.querySelectorAll('[data-play]')].map(e => [e.dataset.play, [e.dataset.st, e.querySelector('b')?.textContent]])) : null,
    // the bar and the transitions (#419): what is armed, whether the bar is there, and what lies over Stop now
    ...(document.querySelector('#now #stopnow') && (() => {
      const r = document.querySelector('#stopnow').getBoundingClientRect(), at = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
      return { quiet: document.querySelector('#now').classList.contains('quiet'), armed: [...document.querySelectorAll('[data-arm].armed')].map(e => e.dataset.arm), undelivered: !!document.querySelector('.undelivered'),
        over: innerWidth < 320 || innerHeight < 240 || at?.closest('#stopnow') ? null : at ? [at, at.parentElement, at.parentElement?.parentElement].map(e => e && (e.id || e.className || e.tagName)).join(' < ') : `outside the window, at ${Math.round(r.x)},${Math.round(r.y)} of ${innerWidth}x${innerHeight}` };
    })()),
  })),
};

console.log(JSON.stringify({ ready: true }));
for await (const l of readline.createInterface({ input: process.stdin })) {
  const o = JSON.parse(l);
  let out = {};
  try {
    out = await Promise.race([ops[o.op](o), new Promise((_, no) => setTimeout(() => no(new Error('no answer from the page in 8 s')), 8000).unref())]) || {};
  } catch (e) { out = { error: String(e).slice(0, 500) }; if (/no answer from the page/.test(e) && await answers()) out = { late: true }; // a tap just as the page loads again: the driver waits, the page does not
    else if (/no answer from the page/.test(e)) out.error += `; ${await where()}; last pressed ${JSON.stringify(last)}`; }
  console.log(JSON.stringify({ ...out, faults: faults.splice(0) }));
}
await browser.close();
