// The screen as an app on a tablet (#148), in a headless Chromium against the fake server: what makes it installable, that
// it fits an iPad on its side, that fingers find the buttons, and what it says when the box is not found.
//
//   node dev/app.mjs [--shots DIR] [--icons]      --icons draws icons/ anew from ovdj.svg
//
// Needs a browser: see dev/browser.mjs.
import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { launch } from './browser.mjs';

const NAMES = createRequire(import.meta.url)('../names.js');
const here = path.dirname(fileURLToPath(import.meta.url)), web = path.dirname(here);
const args = process.argv.slice(2), SHOTS = args.includes('--shots') ? args[args.indexOf('--shots') + 1] : null;
const browser = await launch();

if (args.includes('--icons')) {
  const svg = fs.readFileSync(path.join(web, 'ovdj.svg'), 'utf8');
  const page = await browser.newPage();
  // iOS and Android cut the corners themselves: a full square, and for `maskable` the picture inside the safe circle
  for (const [name, size, scale, square] of [['touch-180', 180, 0.9, true], ['icon-192', 192, 1, false], ['icon-512', 512, 1, false], ['maskable-512', 512, 0.76, true]]) {
    await page.setViewportSize({ width: size, height: size });
    await page.setContent(`<style>*{margin:0}body{width:${size}px;height:${size}px;display:grid;place-items:center;${square ? 'background:#0e1d24' : ''}}svg{width:${size * scale}px;height:${size * scale}px}</style>${svg}`);
    await page.screenshot({ path: path.join(web, 'icons', name + '.png'), omitBackground: !square });
  }
  await browser.close();
  process.exit();
}

const PORT = 18000 + Math.floor(Math.random() * 2000), BASE = `http://127.0.0.1:${PORT}`;
const start = async () => { const f = spawn(process.execPath, [path.join(here, 'fake.mjs'), '--port', String(PORT)], { stdio: ['ignore', 'pipe', 'inherit'] }); await new Promise(r => f.stdout.once('data', r)); return f; };
let fake = await start(), passed = 0;
const check = async (name, f) => { await f(); passed++; console.log('ok', name); };
const open = async (width, height, more = {}) => {
  const ctx = await browser.newContext({ viewport: { width, height }, hasTouch: true, isMobile: true, ...more });
  const page = await ctx.newPage();
  page.on('pageerror', e => { console.error('page error', e); process.exitCode = 1; });
  return page;
};
const shot = async (page, n) => { if (SHOTS) await page.screenshot({ path: path.join(SHOTS, n + '.png') }); };

try {
  await check('RW-30 it can be installed: a manifest with its icons, and what Safari reads', async () => {
    const m = await (await fetch(BASE + '/app.webmanifest')).json();
    assert.equal(m.name, NAMES.web); assert.equal(m.short_name, NAMES.product); assert.equal(m.display, 'standalone');
    for (const i of m.icons) {
      const b = Buffer.from(await (await fetch(`${BASE}/${i.src}`)).arrayBuffer());
      assert.equal(`${b.readUInt32BE(16)}x${b.readUInt32BE(20)}`, i.sizes, i.src);
    }
    assert.ok(m.icons.some(i => i.purpose === 'maskable'));
    const html = await (await fetch(BASE + '/')).text();
    for (const s of ['rel="manifest"', 'apple-touch-icon', 'apple-mobile-web-app-capable', 'viewport-fit=cover']) assert.ok(html.includes(s), s);
  });

  for (const [name, w, h] of [['ipad', 1180, 820], ['ipad-10', 1080, 810], ['ipad-mini', 1133, 744], ['ipad-9.7', 1024, 768], ['laptop-720', 1280, 720],
    ['ipad-up', 820, 1180], ['ipad-mini-up', 744, 1133], ['phone', 390, 844], ['small-phone', 360, 640]]) {
    await check(`RW-31 it fits ${name} (${w} × ${h})`, async () => {
      const page = await open(w, h);
      await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok');
      await fetch(BASE + '/fake/play?lane=1-60&at=14000');
      await page.waitForSelector('.pad.playing');
      const out = await page.evaluate(() => [...document.querySelectorAll('.pad,.ann,.arms button,.now button,.tab,.wb,.nav button,#menubtn,#duck')]
        .filter(e => e.offsetParent && !(innerWidth < 600 && e.closest('.padcol')))   // a phone's shortcuts scroll
        .map(e => [e.id || e.className, e.getBoundingClientRect()])
        .filter(([, r]) => r.left < 0 || r.top < 0 || r.right > innerWidth + 0.5 || r.bottom > innerHeight + 0.5 || r.height < 44 && r.height > 0 && r.width < 200).map(([n, r]) => `${n} ${Math.round(r.left)},${Math.round(r.top)} ${Math.round(r.width)}×${Math.round(r.height)}`));
      await shot(page, name);
      assert.deepEqual(out, []);
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), w);
      const gap = await page.evaluate(() => document.getElementById('dock').getBoundingClientRect().top - Math.min(innerWidth < 600 ? document.getElementById('padcol').getBoundingClientRect().bottom : 1e9, Math.max(...[...document.querySelectorAll('.pad')].map(p => p.getBoundingClientRect().bottom))));
      assert.ok(gap >= 6, `the shortcuts touch the Game sheet: ${gap}`);
      if (w >= 600) assert.deepEqual(await page.evaluate(() => [...document.querySelectorAll('.pad b')].filter(b => b.scrollWidth > b.clientWidth + 1).map(b => b.textContent)), [], 'no name is cut');
      const side = await page.evaluate(() => document.getElementById('dock').getBoundingClientRect().top - Math.max(...[...document.querySelectorAll('#side>*')].filter(e => e.offsetParent).map(e => e.getBoundingClientRect().bottom)));
      assert.ok(side >= 4, `the right column runs under the Game sheet: ${side}`);
      const apart2 = await page.evaluate(() => { const r = [...document.querySelectorAll('#side>*')].filter(e => e.offsetParent).map(e => e.getBoundingClientRect()); return r.every((a, i) => r.every((b, j) => i === j || a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top)); });
      assert.ok(apart2, 'Announce, the transitions and the level are over each other');
      const apart = await page.evaluate(() => { const a = document.getElementById('score').getBoundingClientRect(), b = document.querySelector('.right').getBoundingClientRect(); return b.left - a.right; });
      assert.ok(apart >= 0, `the score runs into the corner: ${apart}`);
      await shot(page, name);
      await page.context().close();
    });
  }

  await check('RW-31 a tap on Fade out lands, at the right edge', async () => {
    const page = await open(1180, 820);
    await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok');
    await fetch(BASE + '/fake/play?lane=1-60');
    await page.waitForSelector('#stop', { state: 'visible' });
    await page.tap('#stop');
    await page.waitForTimeout(300);
    assert.ok(JSON.parse(await (await fetch(BASE + '/fake/log')).text()).ran.some(c => JSON.stringify(c).includes('STOP')));
    await page.context().close();
  });

  for (const [name, w, h] of [['ipad-up', 820, 1180], ['phone', 390, 844]]) {
    await check(`RW-31 Setup, Media, pairing and the Game sheet fit ${name}`, async () => {
      const page = await open(w, h);
      await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok');
      const fits = async what => { await shot(page, `${name}-${what}`); assert.equal(await page.evaluate(() => Math.max(document.documentElement.scrollWidth, ...[...document.querySelectorAll('.srow>*,.drawer,.drawer button,.paircard,.row,.msg')].filter(e => e.offsetParent || e.classList.contains('drawer') && !e.hidden).map(e => Math.floor(e.getBoundingClientRect().right)))) <= w, true, what); };
      await page.tap('#nav-setup');
      for (const p of ['gametype', 'game', 'ovr', 'presets', 'screen']) { await page.tap(`#subnav [data-page=${p}]`); await page.waitForTimeout(80); await fits(p); }
      await page.tap('#nav-game'); await page.tap('[data-size=max]'); await fits('sheet');
      await page.tap('[data-tab=home]'); await page.waitForTimeout(100); await fits('lineup');
      await page.tap('[data-size=collapsed]');
      await page.tap('#nav-songs'); await page.waitForTimeout(150); await fits('media'); await page.tap('#dclose');
      await page.evaluate(() => { document.getElementById('pairview').hidden = false; }); await fits('pair');
      await page.context().close();
    });
  }

  await check('RW-55 on a network that is not a box\'s own the screen goes to the encrypted page, and says so when the browser takes only that', async () => {
    let page = await open(390, 844);
    await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok');
    await fetch(BASE + '/fake/encrypted');
    await page.waitForFunction(() => document.title === 'The encrypted page', null, { timeout: 9000 });
    await fetch(BASE + '/fake/encrypted?back=1');
    await page.context().close();
    // over https the page comes, and OVCP does not: as an iPhone may do it with a certificate of the box's own
    page = await open(390, 844);
    await page.route('https://ovdj.local/**', async r => { const u = new URL(r.request().url()); await r.fulfill({ response: await page.request.get(BASE + u.pathname + u.search) }); });
    await page.goto('https://ovdj.local/');
    await page.waitForFunction(() => /does not let OV DJ Web reach OV DJ Engine/.test(document.getElementById('awaytxt').textContent), null, { timeout: 15000 });
    assert.equal(await page.isVisible('#away'), true);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'it fits a phone');
    await shot(page, 'net-refused');
    await page.context().close();
  });
  await check('RW-33 a kit\'s Wi-Fi: its own name and password, a wrong password for the venue\'s, and the right one', async () => {
    const LOCAL = `http://localhost:${PORT}`;
    let page = await open(390, 844);
    await page.goto(LOCAL + '/'); await page.waitForSelector('#conn.ok');
    await page.tap('#nav-setup');
    assert.equal(await page.isVisible('#nettab'), false, 'only a kit has it');
    assert.equal(await page.isVisible('#soundtab'), false, 'only a kit has it (RW-52)');
    await fetch(BASE + '/fake/kit'); await page.reload(); await page.waitForSelector('#conn.ok');
    const tab = async () => { await page.tap('#nav-setup'); await page.tap('#nettab'); };
    await tab();
    await page.waitForFunction(() => document.getElementById('ownpass').value === 'abcd2345ef');
    assert.equal(await page.inputValue('#ownname'), 'OV DJ');
    assert.equal(await page.getAttribute('#ownpass', 'type'), 'password');
    const now = async () => (await page.waitForFunction(() => document.getElementById('netnow').textContent)) && (await page.textContent('#netnow')) + ' | ' + (await page.textContent('#netat'));
    assert.equal(await now(), 'On its own network, OV DJ | At 10.42.0.1 (ovdj.local)');
    assert.equal(await page.getAttribute('#openat', 'href'), 'http://ovdj.local');
    await page.tap('#ownshow'); assert.equal(await page.getAttribute('#ownpass', 'type'), 'text');
    await shot(page, 'net-own');
    await page.fill('#ownpass', 'short'); await page.tap('#ownsave');
    await page.waitForFunction(() => /8 to 63/.test(document.body.textContent));

    await page.tap('[data-net=venue]'); await page.waitForSelector('[data-wifi="Norrvik Arena"]');
    assert.equal(await page.isDisabled('[data-wifi="Staff"]'), true);
    await page.tap('[data-wifi="Norrvik Arena"]'); await page.fill('#joinpass', 'wrong1234');
    if (SHOTS) await page.waitForTimeout(3500);   // the refusal is off the picture
    await shot(page, 'net-venue');
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'it fits a phone');
    await page.tap('#join');
    await page.waitForSelector('#away', { state: 'visible', timeout: 5000 });
    assert.match(await page.textContent('#awaytxt'), /moves to the Wi-Fi "Norrvik Arena"/);
    await shot(page, 'net-moving');
    await page.waitForSelector('#conn.ok', { timeout: 9000 });
    await page.waitForSelector('#neterr', { state: 'visible' });
    assert.match(await page.textContent('#neterr'), /^Could not join Norrvik Arena, so Engine makes its own network again: check the password\.$/);

    await page.tap('[data-net=venue]'); await page.tap('[data-wifi=""]');
    await page.fill('#joinname', 'Hidden "one"'); await page.fill('#joinpass', 'venue1234'); await page.tap('#join');
    await page.waitForSelector('#away', { state: 'visible', timeout: 5000 });
    await page.waitForSelector('#conn.ok', { timeout: 9000 });
    await page.waitForFunction(() => /same network/.test(document.getElementById('openor').textContent) && document.getElementById('neterr').hidden);
    assert.equal(await now(), 'On Hidden "one" | At 192.168.7.31 (ovdj.local)');
    assert.equal(await page.textContent('#openat'), 'https://ovdj.local');   // encrypted there (#664)
    assert.match(await page.textContent('#openor'), /https:\/\/192\.168\.7\.31/);
    assert.match(await page.getAttribute('#neton', 'class'), /\bok\b/);
    await fetch(BASE + '/fake/kit?venue=Kiosk&joining=1'); await page.reload(); await page.waitForSelector('#conn.ok'); await tab();
    assert.match(await now(), /^Joining Kiosk … \| It may take a minute\. If it cannot, its own network "OV DJ" comes back\.$/);
    await shot(page, 'net-joining');
    await fetch(BASE + '/fake/kit?venue=Kiosk'); await page.reload(); await page.waitForSelector('#conn.ok'); await tab(); await page.waitForSelector('[data-wifi="Norrvik Arena"]');
    assert.equal(await now(), 'On Kiosk | At 192.168.7.31 (ovdj.local)');
    assert.match(await page.evaluate(() => document.querySelector('#nets button').textContent), /^Kiosk✓ Engine is on it/, 'the joined one first');
    await page.evaluate(() => fetch('/fake/output?state=missing&error=nothing%20there')); await page.waitForSelector('#sound:not([hidden])'); await page.waitForTimeout(200);
    assert.ok(await page.evaluate(() => { const top = e => document.querySelector(e).getBoundingClientRect(); return top('#sound').bottom <= top('#setup').top; }), 'the alert hides nothing of the page');
    await shot(page, 'net-joined');
    await page.evaluate(() => fetch('/fake/output?state=ok'));
    const log = await (await fetch(BASE + '/fake/log')).text();
    assert.ok(log.includes('Hidden'), log.slice(-300));
    // a screen that comes back, on this page or loaded anew, never sends its choice again (#657)
    const moves = async () => (await (await fetch(BASE + '/fake/log')).text()).match(/NETWORK (OWN|JOIN)/g).length, before = await moves();
    await fetch(BASE + '/fake/drop?ms=1500'); await page.waitForSelector('#conn:not(.ok)'); await page.waitForSelector('#conn.ok', { timeout: 9000 });
    await page.reload(); await page.waitForSelector('#conn.ok'); await tab(); await page.waitForSelector('[data-wifi="Norrvik Arena"]');
    assert.equal(await moves(), before, 'the network is chosen by a press only');
    await page.context().close();

    // opened by its number, the screen would not be known on the other network: it says so instead
    page = await open(820, 1180);
    await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok'); await tab();
    await page.waitForSelector('[data-wifi="Kiosk"]'); await page.tap('[data-wifi="Kiosk"]');
    assert.equal(await page.isVisible('#join'), false);
    assert.match(await page.textContent('#joinnote'), /ovdj\.local/);
    await shot(page, 'net-number');
    await page.context().close();
  });

  await check('RW-62 RW-64 who is let in, as what and for how long; each is kept or forgotten under its cog, and Forget asks first', async () => {
    const page = await open(390, 844), got = async cmd => page.waitForFunction(async c => (await (await fetch('/fake/log')).json()).received.some(r => r.cmd === c), cmd);
    await fetch(BASE + '/fake/kit'); await fetch(BASE + '/fake/devices');
    await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok');
    await page.tap('#menubtn'); await page.tap('#devices');
    await page.waitForFunction(() => document.querySelectorAll('.dev').length === 4);
    const row = n => page.evaluate(n => [...document.querySelectorAll('.dev')].filter(d => d.querySelector('b').textContent === n).map(d => [...d.querySelectorAll('span')].map(s => s.textContent).join(' | '))[0], n);
    assert.equal(await row('Bench laptop'), 'Admin · Stays | Engine password');
    assert.equal(await row('iPhone'), 'Volunteer · 4 h 10 min left | QR code, from Bench laptop');
    assert.equal(await row('Hall phone'), 'Volunteer · Until it disconnects | Its 6 hours are over');
    assert.equal(await row('Scoreboard tablet'), 'Viewer · 1 h 5 min left | Last here 20 min ago · PIN');
    assert.match(await page.textContent('#devsays'), /never while it is in use/);
    const small = () => page.evaluate(() => [...document.querySelectorAll('#devs button')].filter(e => e.offsetParent && Math.min(e.offsetHeight, e.offsetWidth) < 44).map(e => e.id || e.textContent));
    const cog = async n => { if (await page.$('.devmenu')) await page.keyboard.press('Escape'); await page.tap(`[data-cog="${n}"]`); };   // an open menu lies over the next ones
    const roles = ['Admin', 'DJ', 'Volunteer', 'Viewer'];
    // one that came with the password is kept until it is forgotten
    await cog('Bench laptop');
    assert.deepEqual(await page.$$eval('.devmenu button', l => l.map(b => b.textContent)), [...roles, 'Forget…']);
    await cog('iPhone');
    assert.deepEqual(await page.$$eval('.devmenu button', l => l.map(b => b.textContent)), [...roles, 'Keep this device', 'Forget…']);
    assert.equal(await page.textContent('.devmenu [aria-checked=true]'), 'Volunteer');
    assert.deepEqual(await small(), []);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'it fits a phone');
    await shot(page, 'devices');
    await page.tap('[data-keep]'); await got('KEEP iPhone ON');
    await page.waitForFunction(() => [...document.querySelectorAll('.dev')].some(d => /iPhone.*Kept/.test(d.textContent)));
    // another role counts at once; the last Admin stays one
    await cog('Hall phone'); await page.tap('[data-torole=dj]'); await got('ROLE "Hall phone" DJ');
    await page.waitForFunction(() => [...document.querySelectorAll('.dev')].some(d => /Hall phone.*DJ · Stays/.test(d.textContent)));
    await cog('Bench laptop'); await page.tap('[data-torole=viewer]');
    await page.waitForFunction(() => /^This is the only Admin/.test(document.getElementById('toast').textContent));
    // the last one's menu is not under the edge
    await cog('Scoreboard tablet');
    await page.locator('[data-forget]').scrollIntoViewIfNeeded(); await page.tap('[data-forget]');
    assert.equal(await page.textContent('#devasktitle'), 'Forget Scoreboard tablet?');
    assert.deepEqual(await small(), []); await shot(page, 'device-forget');
    await page.tap('#devno'); assert.equal(await page.$$eval('.dev', l => l.length), 4);
    await cog('Scoreboard tablet'); await page.tap('[data-forget]'); await page.tap('#devyes');
    await page.waitForFunction(() => document.querySelectorAll('.dev').length === 3);
    // over a song Esc is Fade out; with nothing to stop it closes, the menu first
    await cog('iPhone'); await page.keyboard.press('Escape');
    assert.equal(await page.$$eval('.devmenu', l => l.length), 0); assert.equal(await page.isVisible('#devs'), true);
    await page.keyboard.press('Escape'); assert.equal(await page.isVisible('#devs'), false);
    await page.context().close();
  });

  await check('RW-64 each role sees what it may do, and another role counts at once', async () => {
    const page = await open(1180, 820);
    await fetch(BASE + '/fake/kit'); await fetch(BASE + '/fake/level?is=line-10'); await fetch(BASE + '/fake/pairing?on=1&role=volunteer');
    await page.goto(BASE + '/'); await page.waitForSelector('#pairview:not([hidden])');
    await page.fill('#pin', '123456'); await page.fill('#pairname', 'Gate phone'); await page.click('#pairgo');
    await page.waitForSelector('#conn.ok');
    const seen = async () => page.evaluate(() => ['nav-plan', 'nav-songs', 'pz', 'stop', 'stopnow', 'arms', 'pairother', 'devices', 'forget'].filter(i => getComputedStyle(document.getElementById(i)).display !== 'none' && !document.getElementById(i).hidden));
    const tabs = async () => { await page.click('#nav-setup'); await page.waitForSelector('#setup:not([hidden])'); const l = await page.$$eval('#subnav button', l => l.filter(b => b.offsetParent).map(b => b.dataset.page)); await page.click('#nav-game'); await page.waitForSelector('#setup', { state: 'hidden' }); return l; };
    await page.click('#menubtn');
    assert.equal(await page.textContent('#myrole'), 'This device: Volunteer');
    assert.deepEqual(await seen(), ['stop', 'forget']);
    await shot(page, 'role-volunteer');
    await page.click('#menubtn');
    assert.deepEqual(await tabs(), ['screen']);
    const to = async (is, name) => { await fetch(`${BASE}/fake/role?name=Gate%20phone&is=${is}`); await page.waitForFunction(n => document.getElementById('toast').textContent === `This device is ${n} now`, name); await page.click('#menubtn'); };
    await to('dj', 'DJ');
    assert.deepEqual(await seen(), ['nav-plan', 'nav-songs', 'pz', 'stop', 'stopnow', 'arms', 'forget']);
    await page.click('#menubtn');
    assert.deepEqual(await tabs(), ['gametype', 'game', 'ovr', 'presets', 'screen', 'sound', 'engine']);
    await to('admin', 'Admin');
    assert.deepEqual(await seen(), ['nav-plan', 'nav-songs', 'pz', 'stop', 'stopnow', 'arms', 'pairother', 'devices', 'forget']);
    await page.click('#menubtn');
    assert.deepEqual(await tabs(), ['gametype', 'game', 'ovr', 'presets', 'screen', 'sound', 'network', 'engine']);
    await to('viewer', 'Viewer');
    assert.deepEqual(await seen(), ['forget']);
    // #901: it asks, and Cancel forgets nothing
    await page.click('#forget');
    assert.equal(await page.textContent('#devasktitle'), 'Forget this device?'); await shot(page, 'forget-this');
    await page.click('#devno'); assert.equal(await page.isVisible('#devask'), false);
    assert.ok(await page.evaluate(() => localStorage.getItem('rinkdj.pairing')));
    await page.click('#menubtn'); await page.click('#forget'); await page.keyboard.press('Escape'); assert.equal(await page.isVisible('#devask'), false);
    await page.click('#menubtn'); await page.click('#forget'); await page.click('#devyes');
    await page.waitForSelector('#pairview:not([hidden])');
    await fetch(BASE + '/fake/pairing'); await page.context().close();
  });

  await check('RW-64 an Engine from before the roles is never sent a role, which is a wrong PIN there', async () => {
    const page = await open(390, 844), log = async () => (await (await fetch(BASE + '/fake/log')).json()).received.map(r => r.cmd);
    await fetch(BASE + '/fake/old?on=1'); await fetch(BASE + '/fake/kit'); await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok');
    await page.tap('#menubtn'); await page.tap('#pairother'); await page.waitForSelector('#letqr svg'); await page.tap('[data-let=pin]');
    await page.waitForFunction(() => document.getElementById('letpin').textContent === '123456');
    assert.equal(await page.isVisible('#letrole'), false);
    const asked = (await log()).filter(c => c.startsWith('PAIR')).slice(-1)[0];
    assert.equal(asked, 'PAIR');
    await fetch(BASE + '/fake/old'); await page.context().close();
  });

  await check('RW-57 another device is let in with a QR code: the Wi-Fi first, then the link; the phone that reads it is in, and the one that showed it says so', async () => {
    const page = await open(390, 844), log = async () => (await (await fetch(BASE + '/fake/log')).json()).received.map(r => r.cmd);
    await fetch(BASE + '/fake/kit');
    await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok');
    await page.tap('#menubtn'); await page.tap('#pairother');
    await page.waitForSelector('#letqr svg');
    assert.match(await page.textContent('#letsays'), /joins the Wi-Fi OV DJ/);
    const fits = async what => {
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth && document.getElementById('let').scrollHeight <= innerHeight), `${what} fits a phone`);
      const small = await page.evaluate(() => [...document.querySelectorAll('#let button, #let label')].filter(e => e.offsetParent && e.getBoundingClientRect().height < 44).map(e => e.id || e.textContent));
      assert.deepEqual(small, [], what);
    };
    await fits('the Wi-Fi'); await shot(page, 'let-wifi');
    const wifi = await page.innerHTML('#letqr');
    await page.tap('#letnext');
    await page.waitForFunction(() => /Good for 5 min/.test(document.getElementById('letsays').textContent));
    assert.notEqual(await page.innerHTML('#letqr'), wifi);
    await fits('the link'); await shot(page, 'let-pair');
    assert.match(await page.textContent('#letrolesays'), /^Play shortcuts.*6 hours\.$/);
    await page.tap('[data-role=dj]');
    await page.waitForFunction(async () => (await (await fetch('/fake/log')).json()).received.some(r => r.cmd === 'PAIR LINK ROLE DJ'));
    assert.match(await page.textContent('#letrolesays'), /devices\.$/, 'a DJ stays');
    await page.tap('[data-role=volunteer]');
    await page.waitForFunction(async () => (await (await fetch('/fake/log')).json()).received.filter(r => r.cmd === 'PAIR LINK ROLE VOLUNTEER').length === 2);
    await page.waitForSelector('#letqr svg');
    await page.tap('[data-let=pin]');
    await page.waitForFunction(() => document.getElementById('letpin').textContent === '123456');
    assert.ok((await log()).includes('PAIR ROLE VOLUNTEER'));
    await fits('the PIN'); await shot(page, 'let-pin');
    await page.tap('[data-let=pair]'); await page.waitForSelector('#letqr svg');

    // the phone: the camera opens the link
    const phone = await open(390, 844);
    await fetch(BASE + '/fake/pairing?on=1');
    await phone.goto(BASE + '/P/K7QM2XWD9RTB4HNC');
    await phone.waitForSelector('#conn.ok');
    assert.equal(new URL(phone.url()).hash + new URL(phone.url()).pathname, '/', 'the code is not in the address');
    assert.equal(await phone.isVisible('#pairview'), false);
    assert.match(await phone.textContent('#letbytxt'), /^Paired as \w+\./);
    await shot(phone, 'let-phone');
    const name = await phone.evaluate(() => JSON.parse(localStorage.getItem('rinkdj.pairing')).name);
    await page.waitForSelector('#letin:not([hidden])');
    assert.match(await page.textContent('#letin'), new RegExp(`^${name} is in`));
    await fits('it is in'); await shot(page, 'let-in');
    await page.tap('#letnext'); await page.waitForSelector('#letqr svg');
    await page.tap('#letx'); assert.equal(await page.isVisible('#let'), false);

    // read once more, it stays who it is; a phone with a used code is asked for the PIN, and told why
    const pairs = async () => (await log()).filter(c => c.startsWith('PAIR K7')).length, before = await pairs();
    await phone.goto(BASE + '/P/K7QM2XWD9RTB4HNC'); await phone.waitForSelector('#conn.ok');
    assert.equal(await pairs(), before, 'the code is left for somebody else');
    const late = await open(390, 844);
    await late.goto(BASE + '/#pair=K7QM2XWD9RTB4HNX');
    await late.waitForSelector('#pairview:not([hidden])');
    await late.waitForFunction(() => /has been used/.test(document.getElementById('pairerr').textContent));
    await shot(late, 'let-late');

    // the PIN that a paired Admin shows is used up too, and it says by whom
    const pairs2 = (p, name) => p.evaluate(name => new Promise(r => {
      const ws = new WebSocket(location.origin.replace('http', 'ws') + '/ovcp'); let all = '';
      ws.onopen = () => ws.send(`PAIR 123456 "${name}"\r\n`); ws.onmessage = e => { all += e.data; const m = /(\{.*\})\r\n/.exec(all); if (m) { ws.close(); r(m[1]); } };
    }), name);
    await fetch(BASE + '/fake/pairing?on=1&role=admin');
    await late.evaluate(t => localStorage.setItem('rinkdj.pairing', t), await pairs2(late, 'Office'));
    await late.goto(BASE + '/'); await late.reload(); await late.waitForSelector('#conn.ok');
    await late.tap('#menubtn'); await late.tap('#pairother'); await late.tap('[data-let=pin]');
    await late.waitForFunction(() => document.getElementById('letpin').textContent === '123456');
    await pairs2(late, 'Door tablet');
    await late.waitForSelector('#letin:not([hidden])');
    assert.match(await late.textContent('#letin'), /^Door tablet is in/);
    await fetch(BASE + '/fake/pairing');

    // on the venue's network there is no code for the Wi-Fi; and over a song Esc is still Fade out
    await fetch(BASE + '/fake/kit?venue=Kiosk'); await page.reload(); await page.waitForSelector('#conn.ok');
    await page.tap('#menubtn'); await page.tap('#pairother'); await page.waitForSelector('#letqr svg');
    assert.equal(await page.isVisible('[data-let=wifi]'), false);
    assert.match(await page.textContent('#letsays'), /has to be on the Wi-Fi Kiosk first/);
    assert.match(await page.textContent('#letsays'), /It warns the first time/);
    assert.match(await page.textContent('#letname'), /ovdj\.local/);
    await fits('on the venue\'s'); await shot(page, 'let-venue');
    await page.keyboard.press('Escape'); assert.equal(await page.isVisible('#let'), false);
    for (const p of [page, phone, late]) await p.context().close();
  });

  await check('RW-52 a box\'s output level: chosen after what it is plugged into, louder from the headphones or while music plays asks first, and only a box has it', async () => {
    const page = await open(390, 844), sent = async () => [...(await (await fetch(BASE + '/fake/log')).text()).matchAll(/"cmd":"(OUTPUTLEVEL [^"]+)"/g)].map(m => m[1]);
    await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok');
    await page.tap('#nav-setup'); await page.tap('#soundtab'); await page.waitForSelector('#level option', { state: 'attached' });
    const now = () => page.evaluate(() => { const s = document.getElementById('level'); return s.selectedOptions[0].textContent; });
    // chosen, and told by the engine: the text beside it is that of what is on
    const SAYS = { Headphones: 'Low,', 'Mic (−40)': 'For a mixer with mic', 'Line (−10)': 'For most', 'Line (+4)': 'For a prof' };
    const is = t => page.waitForFunction(([x, says]) => { const s = document.getElementById('level'); return s.selectedOptions[0].textContent === x && !s.disabled && document.getElementById('levelask').hidden && document.getElementById('levelsays').textContent.startsWith(says); }, [t, SAYS[t]]);
    assert.deepEqual(await page.$$eval('#level option', o => o.map(x => x.textContent)), ['Headphones', 'Mic (−40)', 'Line (−10)', 'Line (+4)']);
    assert.equal(await now(), 'Line (−10)');
    await shot(page, 'level');
    await page.selectOption('#level', 'mic'); await is('Mic (−40)');
    assert.match(await page.textContent('#levelsays'), /phantom power \(48 V\) off/);
    await shot(page, 'level-mic');
    await page.selectOption('#level', 'headphones'); await is('Headphones');
    assert.deepEqual(await sent(), ['OUTPUTLEVEL MIC', 'OUTPUTLEVEL HEADPHONES'], 'down is done at once');
    // up from the headphones
    await page.selectOption('#level', 'line+4'); await page.waitForSelector('#levelask', { state: 'visible' });
    assert.equal((await sent()).length, 2, 'nothing before the yes');
    assert.equal(await page.textContent('#levelyes'), 'Change to Line (+4)');
    await shot(page, 'level-louder');
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'it fits a phone');
    // the list has what is on until the answer is yes (#912)
    assert.equal(await now(), 'Headphones');
    assert.match(await page.textContent('#levelsays'), /^Low,/);
    assert.match(await page.textContent('#levelask'), /take the earbuds off first/);
    await page.tap('#levelno'); await is('Headphones');
    await page.selectOption('#level', 'line-10'); await page.tap('#levelyes'); await is('Line (−10)');
    assert.equal((await sent()).at(-1), 'OUTPUTLEVEL LINE-10');
    assert.equal(await page.isVisible('#levelask'), false);
    // changed by another; and a card that does not take it
    await fetch(BASE + '/fake/level?is=mic'); await is('Mic (−40)');
    await fetch(BASE + '/fake/level?fails=1'); await page.selectOption('#level', 'line+4');
    await page.waitForFunction(() => /output level was not changed/.test(document.body.textContent)); await is('Mic (−40)');
    // while music plays every step up asks, and a step down never does (#912)
    await fetch(BASE + '/fake/level?fails=0&is=mic'); await is('Mic (−40)');
    await fetch(BASE + '/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1'); await page.waitForSelector('#stopnow', { state: 'visible' });
    const before = (await sent()).length;
    for (const [from, to, name] of [['Mic (−40)', 'line-10', 'Line (−10)'], ['Line (−10)', 'line+4', 'Line (+4)']]) {
      await page.selectOption('#level', to); await page.waitForSelector('#levelask', { state: 'visible' });
      assert.equal(await now(), from, 'the old one until the yes');
      assert.match(await page.textContent('#levelask'), /Music plays, and this is louder/);
      if (to === 'line+4') await shot(page, 'level-louder-playing');
      await page.tap('#levelyes'); await is(name);
    }
    await page.selectOption('#level', 'line-10'); await is('Line (−10)');
    assert.deepEqual((await sent()).slice(before), ['OUTPUTLEVEL LINE-10', 'OUTPUTLEVEL LINE+4', 'OUTPUTLEVEL LINE-10']);
    // somebody else changes it meanwhile: what was asked is not asked any more
    await page.selectOption('#level', 'line+4'); await page.waitForSelector('#levelask', { state: 'visible' });
    await fetch(BASE + '/fake/level?is=mic'); await is('Mic (−40)');
    // nor after a lost connection, when it was changed meanwhile (#1046); unchanged, it still is
    const gone = async level => {
      await page.selectOption('#level', 'line+4'); await page.waitForSelector('#levelask', { state: 'visible' });
      await fetch(BASE + '/fake/drop?ms=1500'); await page.waitForSelector('#conn:not(.ok)', { state: 'attached' });
      if (level) await fetch(BASE + '/fake/level?is=' + level);
      await page.waitForSelector('#conn.ok', { state: 'attached', timeout: 20000 });
    };
    await gone(null); await page.waitForTimeout(500); assert.equal(await page.isVisible('#levelask'), true, 'the same question');
    await page.tap('#levelno'); await is('Mic (−40)');
    await gone('line-10'); await is('Line (−10)');
    await fetch(BASE + '/fake/level?is=mic'); await is('Mic (−40)');
    await fetch(BASE + '/fake/stop?lane=1-60'); await page.waitForSelector('#stopnow', { state: 'hidden' });
    await page.selectOption('#level', 'line-10'); await is('Line (−10)');
    await page.context().close();
  });

  await check('RW-50 a kit\'s first start: the guide comes by itself, and what is chosen is what the kit gets', async () => {
    const LOCAL = `http://localhost:${PORT}`, sent = async () => (await (await fetch(BASE + '/fake/log')).text()).match(/NETWORK (OWN|JOIN).*/g).at(-1);
    await fetch(BASE + '/fake/kit?new=1');
    const page = await open(390, 844);
    await page.goto(LOCAL + '/'); await page.waitForSelector('#guide', { state: 'visible' });
    const title = async t => page.waitForFunction(t => document.getElementById('gtitle').textContent === t, t, { timeout: 9000 });
    await title('Set up OV DJ Engine'); await shot(page, 'guide-1');
    assert.equal(await page.inputValue('#gcountry'), 'SE');
    assert.equal(await page.isVisible('#gback'), false);
    // skipped, it is not asked for again on this screen, and is opened from Setup
    await page.tap('#gskip'); await page.reload(); await page.waitForSelector('#conn.ok'); await page.waitForTimeout(300);
    assert.equal(await page.isVisible('#guide'), false, 'skipped');
    await page.tap('#nav-setup'); await page.tap('#nettab'); assert.equal(await page.inputValue('#country'), 'SE'); await shot(page, 'guide-setup');
    await page.tap('#guideopen'); await title('Set up OV DJ Engine');
    await page.selectOption('#gcountry', 'NO'); await page.tap('#gnext');
    await title('Which Wi-Fi?'); await shot(page, 'guide-2'); await page.tap('#gnext');
    await title('Name and password'); assert.equal(await page.inputValue('#gname'), 'OV DJ');
    await page.fill('#gname', 'Norrvik Music'); await page.fill('#gpass', 'short'); await page.tap('#gnext');
    await page.waitForFunction(() => /8 to 63/.test(document.getElementById('gerr').textContent));
    await page.fill('#gpass', 'password1'); await page.tap('#gnext');
    await page.waitForFunction(() => /^One of the first passwords that are guessed/.test(document.getElementById('gerr').textContent)); await shot(page, 'guide-common');
    await page.fill('#gpass', 'goal-horn-27'); await page.tap('#gback'); await page.tap('#gnext');
    // Back pressed again before the page has been drawn, as on a phone that is stuck: no further than the first step (#718)
    await page.evaluate(() => { for (let i = 0; i < 4; i++) document.getElementById('gback').click(); });
    await page.waitForFunction(() => document.getElementById('gstep').textContent === 'Step 1 of 3');
    await page.tap('#gnext'); await page.tap('#gnext');
    assert.equal(await page.inputValue('#gpass'), 'goal-horn-27', 'kept over Back'); await shot(page, 'guide-3own');
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth && document.getElementById('guide').scrollWidth <= innerWidth), 'it fits a phone');
    await page.tap('#gnext'); await title('Now join the new Wi-Fi');
    assert.deepEqual([await page.textContent('#gnewname'), await page.textContent('#gnewpass')], ['Norrvik Music', 'goal-horn-27']); await shot(page, 'guide-4');
    assert.match(await sent(), /NETWORK OWN "?Norrvik Music"? "?goal-horn-27"? COUNTRY NO/);
    await page.waitForSelector('#guide', { state: 'hidden', timeout: 12000 });
    assert.equal(await page.inputValue('#ownname') !== '', true);

    // the venue's: a wrong password brings it back to where it is written, and the right one ends it
    await page.tap('#guideopen'); await title('Set up OV DJ Engine'); await page.tap('#gnext'); await page.tap('[data-side=venue]'); await page.tap('#gnext');
    await title("The venue's Wi-Fi"); await page.waitForSelector('#gnets [data-wifi="Norrvik Arena"]');
    assert.equal(await page.isDisabled('#gnext'), true, 'nothing is chosen');
    await page.tap('#gnets [data-wifi="Norrvik Arena"]'); await page.fill('#gvpass', 'wrong1234'); await shot(page, 'guide-3venue'); await page.tap('#gnext');
    await title("Now join the venue's Wi-Fi"); await shot(page, 'guide-4venue');
    await title("The venue's Wi-Fi"); assert.match(await page.textContent('#gerr'), /Could not join Norrvik Arena/); await shot(page, 'guide-wrong');
    await page.fill('#gvpass', 'venue1234'); await page.tap('#gnext');
    await title("Now join the venue's Wi-Fi"); await page.waitForSelector('#guide', { state: 'hidden', timeout: 12000 });
    assert.match(await sent(), /NETWORK JOIN "?Norrvik Arena"? "?venue1234"? COUNTRY NO/);
    await page.context().close();

    // not over music, but when it has stopped; on a larger screen it is a card
    await fetch(BASE + '/fake/kit?new=1'); await fetch(BASE + '/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1');
    const big = await open(1024, 768);
    await big.goto(LOCAL + '/'); await big.waitForSelector('.pad.playing'); await big.waitForTimeout(500);
    assert.equal(await big.isVisible('#guide'), false, 'a song plays');
    await big.click('#stop'); await big.waitForSelector('#guide', { state: 'visible' }); await shot(big, 'guide-ipad');
    await big.context().close(); await fetch(BASE + '/fake/kit');
  });

  await check('RW-50 a song that starts while the guide is open can be stopped from there: Stop now, Fade out and Esc (#697)', async () => {
    const ran = async () => (await (await fetch(BASE + '/fake/log')).json()).ran.length, since = async n => (await (await fetch(BASE + '/fake/log')).json()).ran.slice(n).join('\n');
    const song = () => fetch(BASE + '/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1');
    for (const [name, w, h] of [['laptop', 1280, 800], ['phone', 390, 844], ['small-phone', 360, 640], ['phone-side', 844, 390]]) {
      await fetch(BASE + '/fake/kit?new=1');
      const page = await open(w, h);
      await page.goto(`http://localhost:${PORT}/`); await page.waitForSelector('#guide', { state: 'visible' });
      const quiet = () => page.waitForFunction(() => !document.body.classList.contains('heard'), null, { timeout: 9000 });
      for (const [how, stop] of [['Stop now', () => page.click('#stopnow', { timeout: 2000 })], ['Fade out', () => page.click('#stop', { timeout: 2000 })], ['Esc', () => page.keyboard.press('Escape')],
        ['Esc in a field', async () => { await page.focus('#gcountry'); await page.keyboard.press('Escape'); }]]) {
        const n = await ran();
        await song(); await page.waitForSelector('body.heard'); await page.waitForTimeout(100);
        if (how === 'Stop now') await shot(page, 'guide-heard-' + name);
        await stop(); await quiet();
        assert.match(await since(n), /^STOP /m, `${name}: ${how}`);
        assert.equal(await page.isVisible('#guide'), true, `${name}: ${how} leaves the guide open`);
      }
      // with nothing to stop, Esc is Skip
      await page.keyboard.press('Escape'); await page.waitForSelector('#guide', { state: 'hidden' });
      await page.context().close();
    }
    await fetch(BASE + '/fake/kit');
  });

  await check('RW-20 Esc held down is one press over Let in, the devices and the guide: Fade out, and what is open stays (#963)', async () => {
    const page = await open(1280, 800), stops = async () => (await (await fetch(BASE + '/fake/log')).json()).ran.filter(c => c.startsWith('STOP 1-60')).length;
    const menu = id => async () => { await page.waitForSelector('#conn.ok'); await page.click('#menubtn'); await page.click('#' + id); };
    for (const [what, q, show] of [['#let', '', menu('pairother')], ['#devs', '', menu('devices')], ['#guide', '?new=1', async () => {}]]) {
      await fetch(BASE + '/fake/kit' + q);
      await page.goto(`http://localhost:${PORT}/`); await show(); await page.waitForSelector(what, { state: 'visible' });
      const n = await stops();
      await fetch(BASE + '/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1'); await page.waitForSelector('body.heard'); await page.waitForTimeout(100);
      for (let i = 0; i < 40; i++) { await page.keyboard.down('Escape'); await page.waitForTimeout(40); }   // the second and on are repeats, over the fade and after it
      await page.keyboard.up('Escape');
      await page.waitForSelector('body:not(.heard)');
      assert.equal(await stops(), n + 1, `${what}: one Fade out`);
      assert.ok(await page.isVisible(what), `${what} stays`);
      await page.keyboard.press('Escape'); await page.waitForSelector(what, { state: 'hidden' });
    }
    await page.context().close(); await fetch(BASE + '/fake/kit');
  });

  await check('RW-44 a kit\'s update: what OV DJ Engine says of it, and a file sent from here', async () => {
    const page = await open(390, 844);
    await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok'); await page.tap('#nav-setup');
    const say = q => fetch(BASE + '/fake/update?' + q), title = async t => page.waitForFunction(t => document.getElementById('engtitle').textContent === t, t);
    const buttons = () => page.evaluate(() => [...document.querySelectorAll('[data-page=engine] .btnx')].filter(b => !b.hidden).map(b => b.id));
    await page.tap('#enginetab'); await page.waitForSelector('#healthtop b');
    assert.equal(await page.isVisible('#engupdate'), false, 'only a kit has it');
    assert.ok(await page.isVisible('#freesource') && !await page.isVisible('#freebox'), 'the source, and nothing of a box');
    await say('state=none'); await page.waitForSelector('#engupdate', { state: 'visible' });
    await title('OV DJ 1.0'); assert.deepEqual(await buttons(), ['engfiles']);
    await shot(page, 'engine-none');
    // RW-67: where the source of this version is (#991)
    assert.ok(await page.isVisible('#freeunknown') && !await page.isVisible('#freesource') && await page.isVisible('#freeown'), 'it does not guess');
    await say('state=none&source=https://github.com/fa1k3n/ovdj/tree/v1.0.1'); await page.waitForSelector('#freesource:not([hidden])');
    assert.deepEqual(await page.$$eval('#free a', l => l.map(a => [a.href, a.textContent === a.href])), [['https://github.com/fa1k3n/ovdj/tree/v1.0.1', true], ['https://github.com/fa1k3n/ovdj/blob/v1.0.1/packaging/kit/YOUR-OWN.md', true]]);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'the addresses fit a phone');
    await page.locator('#free').scrollIntoViewIfNeeded(); await shot(page, 'engine-free');
    await say('state=waiting&version=1.1&by=stick'); await title('The USB stick has OV DJ 1.1');
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'it fits a phone');
    await page.tap('#englater'); await title('OV DJ 1.1 is ready for OV DJ Engine');
    await shot(page, 'engine-ready');
    await page.tap('#enginstall'); await title('1.1 is on OV DJ Engine, and waits');
    await say('state=restarting&version=1.1'); await title('OV DJ Engine is being updated');
    await say('state=updated&version=1.1&running=1.1'); await title('OV DJ Engine is updated to 1.1');
    await page.tap('#engok'); await title('OV DJ 1.1');
    await say('state=back&version=1.1'); await title('The update to 1.1 did not work');
    await shot(page, 'engine-back');
    for (const [why, t] of [['nightly', 'That is a nightly build'], ['space', 'There is no room for the update on OV DJ Engine'], ['install', 'The update could not be installed']]) {
      await say('state=refused&why=' + why); await title(t);
    }
    await page.tap('#engok');
    const file = (name, text) => page.setInputFiles('#engfile', { name, mimeType: 'application/octet-stream', buffer: Buffer.from(text) });
    await file('a.ovdj-update', 'slow' + 'x'.repeat(100000)); await title('Sending the update to OV DJ Engine');
    assert.deepEqual(await buttons(), ['engstop']);
    await page.tap('#engstop'); await title('OV DJ 1.0');
    await file('b.ovdj-update', 'bad'); await title('That is not an update from OV DJ');
    await page.tap('#engok');
    await file('c.ovdj-update', 'good' + 'x'.repeat(5000)); await title('1.1 is on OV DJ Engine, and waits');
    assert.ok((await (await fetch(BASE + '/fake/log')).text()).includes('sent 5004'));
    await page.context().close();
  });

  await check('RW-53 how OV DJ Engine is, for the last hour and this game', async () => {
    const fake = q => fetch(BASE + '/fake/health?' + q);
    await fake('how=hot');
    for (const [w, h, name] of [[390, 844, 'phone'], [1180, 820, 'tablet']]) {
      const page = await open(w, h);
      const asked = async () => (await (await fetch(BASE + '/fake/log')).json()).received.filter(r => r.cmd === 'SUBSCRIBE HEALTH').length, before = await asked();
      await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok'); await page.tap('#nav-setup');
      assert.equal(await asked(), before, 'not before the page is opened');
      await page.tap('#enginetab');
      await page.waitForFunction(() => document.querySelector('#healthtop b')?.textContent === 'Hot: 72 °C · 2 dropouts in the last minute');
      const value = is => page.textContent(`[data-card="${is}"] .hhead b`);
      assert.deepEqual([await value('temp'), await value('site'), await value('devices')], ['72 °C', (await value('site')), '2']);
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('.hcard')].every(c => c.scrollWidth <= c.clientWidth)), 'it fits');
      assert.ok(await page.evaluate(() => [...document.querySelectorAll('#healthfor button')].every(b => b.getBoundingClientRect().height >= 44)));
      await shot(page, `health-${name}`);
      // a finger on the graph: what it was, and when
      await page.tap('[data-graph="cpu"]', { position: { x: 150, y: 60 } });
      assert.match(await page.textContent('[data-graph="cpu"] .point'), /^\d\d:\d\d · \d+ %$/);
      // ten seconds later
      await fake('point=1');
      await page.waitForFunction(() => document.querySelector('[data-card="temp"] .hhead b').textContent === '81 °C');
      await page.tap('[data-for="game"]');
      await page.waitForFunction(() => document.querySelector('[data-for="game"]').classList.contains('on') && document.querySelector('[data-card="temp"] .hhead b').textContent === '72 °C');
      await page.context().close();
    }
    // chosen again, and the window changes before the page is drawn (#780)
    {
      const page = await open(390, 844);
      await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok'); await page.tap('#nav-setup'); await page.tap('#enginetab');
      await page.waitForSelector('.hgraph svg'); await page.tap('#subnav [data-page="gametype"]'); await page.waitForSelector('#health', { state: 'hidden' });
      const widths = () => [...document.querySelectorAll('.hgraph svg')].map(s => +s.getAttribute('width'));
      const at = await page.evaluate(`(() => { document.getElementById('enginetab').click(); const hidden = !document.getElementById('health').clientWidth; dispatchEvent(new Event('resize')); return { hidden, widths: (${widths})() }; })()`);
      assert.equal(at.hidden, true, 'not drawn yet');
      assert.ok(at.widths.length && at.widths.every(w => w > 0), `widths ${at.widths}`);
      await page.waitForSelector('.hgraph svg', { state: 'visible' });
      assert.ok((await page.evaluate(widths)).every(w => w > 200));
      await page.context().close();
    }
    // an older Engine says so, and a laptop shows only what it can
    await fake('how=old');
    const page = await open(390, 844);
    await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok'); await page.tap('#nav-setup'); await page.tap('#enginetab');
    await page.waitForFunction(() => /too old/.test(document.getElementById('healthwhy').textContent));
    assert.equal(await page.isVisible('#healthbody'), false);
    await fake('how=laptop'); await page.reload(); await page.waitForSelector('#conn.ok'); await page.tap('#nav-setup'); await page.tap('#enginetab');
    await page.waitForSelector('[data-card="cpu"]');
    assert.deepEqual(await page.$$eval('.hcard', l => l.map(c => c.dataset.card)), ['cpu', 'uses', 'dropouts', 'press', 'outputs', 'devices']);
    await page.context().close();
    await fake('how=fine');
  });

  await check('RW-32 without HTTPS it says once that the screen may turn itself off', async () => {
    const page = await open(1180, 820);
    await page.addInitScript(() => { delete Navigator.prototype.wakeLock; });
    await page.goto(BASE + '/'); await page.waitForSelector('#awake', { state: 'visible' });
    await page.waitForSelector('#conn.ok');
    await shot(page, 'awake');
    await page.tap('#awakeok'); await page.reload(); await page.waitForSelector('#conn.ok');
    assert.equal(await page.isVisible('#awake'), false);
    await page.context().close();
  });

  await check('RW-56 Spotify on a box: set up, logged in from a phone, kept by its own device alone, and out from any (#733)', async () => {
    const sent = async () => [...(await (await fetch(BASE + '/fake/log')).text()).matchAll(/"cmd":"(STREAMING SPOTIFY (?:[^"\\]|\\.)+)"/g)].map(m => m[1].replace(/\"/g, '"'));
    const hook = p => fetch(BASE + p), id = '4f1c0a7be2d94c58a3067d1be95f20ca';
    const paired = async (name, ...size) => {
      const page = await open(...size);
      await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok');
      assert.equal(await page.isVisible('#spotifytab'), false);
      // a phone that has paired: with its token, as the pairing keeps it
      await page.evaluate(async name => {
        const ws = new WebSocket(location.origin.replace('http', 'ws') + '/ovcp');
        const line = await new Promise(r => { let all = ''; ws.onopen = () => ws.send(`PAIR 123456 "${name}"\r\n`); ws.onmessage = e => { all += e.data; const m = /(\{.*\})\r\n/.exec(all); if (m) r(m[1]); }; });
        ws.close();
        localStorage.setItem('rinkdj.pairing', line);
      }, name);
      return page;
    };
    await hook('/fake/pairing?role=dj');   // it is a DJ's (#846)
    const page = await paired('Robin\'s phone', 390, 844), other = await paired('Desk', 1180, 820);
    await hook('/fake/spotify?box=1');
    for (const p of [page, other]) { await p.reload(); await p.waitForSelector('#conn.ok'); await p.tap('#nav-setup'); await p.tap('#spotifytab'); }
    const says = (p, t) => p.waitForFunction(x => document.getElementById('spnow').textContent === x, t);
    await says(page, 'Not logged in');
    assert.ok(await page.isDisabled('#splogin'), 'not without a Client ID');
    await page.fill('#spid', id.slice(1)); assert.ok(await page.isDisabled('#spsave'));
    await shot(page, 'spotify-new');
    await page.fill('#spid', id); await page.tap('#spsave');
    await page.waitForFunction(() => !document.getElementById('splogin').disabled);
    // the page opens by the press itself, or a phone would block it
    await page.context().route('https://accounts.spotify.com/**', r => r.fulfill({ contentType: 'text/html', body: 'sign in' }));
    const [tab] = await Promise.all([page.context().waitForEvent('page'), page.tap('#splogin')]);
    await tab.waitForURL(/accounts\.spotify\.com/); await tab.close();
    await says(page, "Sign in on Spotify's page"); await says(other, "Robin's phone is logging in to Spotify");
    assert.ok(await page.isDisabled('#spdone'));
    assert.equal(await other.isVisible('#spsign'), false);
    await shot(page, 'spotify-login');
    await page.fill('#spcode', 'http://127.0.0.1:8898/login?code=bad'); await page.tap('#spdone');
    await page.waitForFunction(() => /not the address of this login/.test(document.body.textContent));
    await page.fill('#spcode', 'http://127.0.0.1:8898/login?code=good&state=x'); await page.tap('#spdone');
    await says(page, "Spotify: Robin's account"); await says(other, "Spotify: Robin's account");
    assert.equal(await page.textContent('#spmore'), "This device's Spotify");
    assert.equal(await other.textContent('#spmore'), "Logged in from Robin's phone");
    assert.deepEqual([await page.isVisible('#spkeeprow'), await other.isVisible('#spkeeprow'), await other.isVisible('#spothers')], [true, false, true]);
    await page.tap('#spkeeprow'); await page.waitForFunction(() => document.getElementById('spkeepwhy').textContent.startsWith('You stay'));
    await page.waitForTimeout(3000);   // the toast goes
    await shot(page, 'spotify-phone'); await shot(other, 'spotify-other');
    for (const p of [page, other]) assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'it fits');
    assert.deepEqual(await page.evaluate(() => [...document.querySelectorAll('[data-page=spotify].page button,#spkeeprow')].filter(e => e.offsetParent && e.getBoundingClientRect().height < 44).map(e => e.id)), [], 'for a finger');
    // whose account plays it
    await hook('/fake/play?lane=1-60&clip=spotify:track:fake1&now=1');
    await page.tap('#nav-game'); await page.waitForSelector('[data-play="1-60"][title*="Spotify · Robin\'s account"]');
    await page.tap('#nav-songs'); await page.waitForFunction(() => /Robin's account/.test(document.getElementById('dqueue').textContent));
    await other.tap('#splogout'); await says(other, 'Not logged in');
    await hook('/fake/spotify?box=1&app=' + id + '&text=Logged out: Bench tablet was away for 4 hours.');
    await other.waitForFunction(() => document.getElementById('spmore').textContent === 'Logged out: Bench tablet was away for 4 hours.');
    await shot(other, 'spotify-out');
    assert.deepEqual((await sent()).map(c => c.split(' ').slice(2).join(' ')), [`APP ${id}`, 'LOGIN', 'CODE http://127.0.0.1:8898/login?code=bad', 'CODE http://127.0.0.1:8898/login?code=good&state=x', 'KEEP ON', 'LOGOUT']);
    // not a box: no words of it
    await hook('/fake/spotify?state=ready&user=Robin');
    await says(other, "Spotify: Robin's account");
    assert.deepEqual([await other.isVisible('#spkeeprow'), await other.isVisible('#spothers'), await other.textContent('#spmore')], [false, false, '']);
    await hook('/fake/spotify?none=1');
    await page.context().close(); await other.context().close();
  });

  await check('RW-59 what another device does is shown at once also while a fader is moved', async () => {
    const page = await open(1180, 820);
    await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok');
    await fetch(BASE + '/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1');
    await page.waitForFunction(() => document.getElementById('nplane').textContent && !/Paused/.test(document.getElementById('nplane').textContent));
    // the time on the page itself, from the news to what is shown
    const took = await page.evaluate(async () => {
      const el = document.getElementById('nplane');
      await fetch('/fake/fader?for=4000'); await new Promise(r => setTimeout(r, 300));
      const asks = async () => (await (await fetch('/fake/log')).json()).received.filter(c => c.cmd === 'INFO').length;
      const before = await asks(), t0 = performance.now();
      await fetch('/fake/pause?lane=1-60');
      while (!/Paused/.test(el.textContent) && performance.now() - t0 < 6000) await new Promise(r => setTimeout(r, 10));
      const ms = performance.now() - t0;
      await new Promise(r => setTimeout(r, 1000 - Math.min(ms, 1000)));
      return { ms, asked: await asks() - before };
    });
    assert.ok(took.ms < 1000, `shown after ${Math.round(took.ms)} ms`);
    assert.ok(took.asked <= 7, `it is not read for each event: ${took.asked} in a second`);
    await page.context().close();
  });

  await check('RW-32 the box is not found: it says so, looks again on a press, and is back', async () => {
    const page = await open(1180, 820);
    await page.goto(BASE + '/'); await page.waitForSelector('#conn.ok');
    fake.kill(); await new Promise(r => fake.once('exit', r));
    await page.waitForSelector('#down', { state: 'visible', timeout: 6000 });
    await page.waitForSelector('#away', { state: 'visible', timeout: 15000 });
    assert.equal(await page.isVisible('#down'), false);
    // RW-41: the time since goes on, also after a press that looks again
    const since = async () => (await page.textContent('#awaytxt')).match(/not been found for 0:(\d\d)/)?.[1] * 1;
    const one = await since();
    assert.ok(one >= 10, `gone for ${one} s`);
    await new Promise(r => setTimeout(r, 2100));
    assert.ok(await since() > one);
    await shot(page, 'away');
    fake = await start();
    await page.tap('#lookagain');
    await page.waitForSelector('#conn.ok', { timeout: 6000 });
    assert.equal(await page.isVisible('#away'), false);
    await page.context().close();
  });
  console.log(`${passed} checks passed`);
} finally { await browser.close(); fake.kill(); }
