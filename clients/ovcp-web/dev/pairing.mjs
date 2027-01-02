// A headless check of pairing (#5) against the fake server in --pair mode, with screenshots:
//   node dev/pairing.mjs [OUT_DIR]
// Needs a browser: see dev/browser.mjs.
import { spawn } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { launch } from './browser.mjs';

const OUT = process.argv[2] || '/tmp';
const PORT = 18000 + Math.floor(Math.random() * 1000);
const dev = path.dirname(fileURLToPath(import.meta.url));

const fake = spawn(process.execPath, [path.join(dev, 'fake.mjs'), '--port', String(PORT), '--pair'], { stdio: ['ignore', 'pipe', 'inherit'] });
await new Promise(r => fake.stdout.once('data', r));
const browser = await launch();
let failed = false;
const check = (c, m) => { console.log(c ? 'ok  ' : 'FAIL', m); if (!c) failed = true; };
try {
  const page = await (await browser.newContext({ viewport: { width: 1280, height: 800 } })).newPage();
  await page.goto(`http://127.0.0.1:${PORT}/`);
  await page.waitForSelector('#pairview:not([hidden])', { timeout: 5000 });
  check(await page.isVisible('#pin'), 'a screen not paired shows "Pair this device"');
  await page.screenshot({ path: `${OUT}/ovcp-web-pair.png` });
  // The heartbeat goes on while the screen waits for its PIN: PING is allowed before pairing, so no reconnects.
  await page.waitForTimeout(6500);
  const log = await (await fetch(`http://127.0.0.1:${PORT}/fake/log`)).json();
  check(log.received.filter(r => r.cmd.startsWith('HELLO')).length === 1 && log.received.some(r => r.cmd === 'PING'), 'the pairing view keeps its connection with PING (no reconnects)');
  check(await page.isHidden('#down'), 'no "Offline" banner over the pairing view');

  await page.fill('#pin', '000000');
  await page.fill('#pairname', 'Bench tablet');
  await page.click('#pairgo');
  await page.waitForFunction(() => document.getElementById('pairerr').textContent !== '');
  check((await page.textContent('#pairerr')).startsWith('Wrong PIN'), 'a wrong PIN is refused');
  await page.screenshot({ path: `${OUT}/ovcp-web-pair-wrong.png` });

  await page.fill('#pin', '123456');
  await page.click('#pairgo');
  await page.waitForSelector('#pairview', { state: 'hidden', timeout: 5000 });
  await page.waitForFunction(() => document.getElementById('conn').textContent.includes('Connected'));
  check(true, 'the right PIN: the in-game screen');

  await page.reload();
  await page.waitForFunction(() => document.getElementById('conn').textContent.includes('Connected'));
  check(await page.isHidden('#pairview'), 'still paired after a reload');

  // a phone of each role (#1024): it pairs, stays connected, and is in after a reload; also when its network is gone as it pairs
  const get = p => fetch(`http://127.0.0.1:${PORT}${p}`), count = async what => (await (await get('/fake/log')).json()).received.filter(r => r.cmd.startsWith(what)).length;
  const connected = p => p.waitForFunction(() => document.getElementById('conn').textContent.includes('Connected'), null, { timeout: 12000 });
  const phone = async () => { const p = await (await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true })).newPage(); await p.goto(`http://127.0.0.1:${PORT}/`); await p.waitForSelector('#pairview:not([hidden])'); return p; };
  const stays = async (p, role, how) => {
    const n = await count('HELLO');
    await p.waitForTimeout(5000);
    check(await count('HELLO') === n && await p.isHidden('#down') && await p.isHidden('#away') && await p.isHidden('#pairview'), `one that is ${role}, ${how}, stays connected`);
    await p.reload(); await connected(p);
    check(await p.isHidden('#pairview'), `one that is ${role}, ${how}, is still in after a reload`);
  };
  check(await (await phone()).locator('#pairform input[type=checkbox]').count() === 0, 'what a device may do is its role: the form does not ask (#1025)');
  for (const role of ['admin', 'dj', 'volunteer', 'viewer']) {
    await get(`/fake/pinrole?role=${role}`);
    const p = await phone();
    await p.fill('#pin', '123456'); await p.fill('#pairname', `A ${role}`); await p.tap('#pairgo');
    await connected(p);
    await stays(p, role, 'that paired');
    await p.context().close();
  }
  for (const reload of [false, true]) {
    await get('/fake/hold?cmd=PAIR');   // it is paired, and does not hear of it
    const p = await phone(), n = await count('PAIR');
    await p.fill('#pin', '123456'); await p.fill('#pairname', `Lost ${reload}`); await p.tap('#pairgo');
    for (let i = 0; i < 40 && await count('PAIR') === n; i++) await p.waitForTimeout(50);
    await get('/fake/drop?ms=1200');
    await p.waitForFunction(() => document.getElementById('pairerr').textContent.startsWith('Not connected'));
    await get('/fake/hold?cmd=');
    if (reload) await p.reload();
    await connected(p);
    const log = (await (await get('/fake/log')).json()).received.filter(r => r.cmd.startsWith('PAIR')).slice(-2);
    check(log[0].req === log[1].req && log[0].req.length === 32 && await p.textContent('#pairerr') === '', `the connection ended before the answer${reload ? ', and the page was loaded anew' : ''}: it asks again and is in`);
    await stays(p, 'viewer', 'and did not hear it at first');
    await p.context().close();
  }
  {
    // no contact while the PIN is asked for, and then there is: it does not go on saying so
    const p = await phone();
    await get('/fake/drop?ms=1500');
    await p.fill('#pin', '000000'); await p.fill('#pairname', 'Early'); await p.tap('#pairgo');
    await p.waitForFunction(() => document.getElementById('pairerr').textContent.startsWith('Not connected'));
    await p.waitForFunction(() => document.getElementById('pairerr').textContent.startsWith('Wrong PIN'), null, { timeout: 8000 });
    check(true, 'what was asked without contact is asked when there is');
    await p.context().close();
  }
  {
    // Pair is pressed when there is contact again and before HELLO is answered: one line is sent, and the button works after it
    const p = await phone();
    await p.fill('#pin', '111111'); await p.fill('#pairname', 'Hasty');
    await get('/fake/lag?ms=1500');
    const n = await count('HELLO'), asked = await count('PAIR');
    await get('/fake/drop?ms=300');
    for (let i = 0; i < 100 && await count('HELLO') === n; i++) await p.waitForTimeout(50);
    await p.tap('#pairgo');
    await p.waitForFunction(() => document.getElementById('pairerr').textContent.startsWith('Wrong PIN'), null, { timeout: 8000 });
    await p.waitForTimeout(300);
    check(await count('PAIR') === asked + 1 && await p.isEnabled('#pairgo'), 'Pair pressed just as contact is back: asked once, and it can be pressed again');
    await get('/fake/lag?ms=0');
    await p.fill('#pin', '123456'); await p.tap('#pairgo');
    await connected(p);
    await p.context().close();
  }
  {
    // a phone that sleeps runs nothing, and hears nothing; its connection is there when it wakes
    const p = await phone();
    await p.fill('#pin', '123456'); await p.fill('#pairname', 'Sleeper'); await p.tap('#pairgo');
    await connected(p);
    const its = async () => (await (await get('/fake/log')).json()).received.filter(r => /^HELLO .*Sleeper/.test(r.cmd)).length, n = await its();
    await p.waitForTimeout(300);
    await get('/fake/silence?ms=6800');   // nothing that came meanwhile waits for it
    await p.evaluate(() => { const end = Date.now() + 7000; while (Date.now() < end); });
    await p.waitForTimeout(3000);
    check(await its() === n && await p.isHidden('#down'), 'a phone that slept for 7 s goes on with its connection');
    await p.context().close();
    await get('/fake/pinrole?role=admin');
  }

  // a second tab (#881): one of them has the connection, and the other says so and lets it be
  const hellos = async () => (await (await fetch(`http://127.0.0.1:${PORT}/fake/log`)).json()).received.filter(r => r.cmd.startsWith('HELLO')).length;
  const up = p => p.waitForFunction(() => document.getElementById('conn').textContent.includes('Connected'), null, { timeout: 6000 });
  const waits = p => p.waitForSelector('#elsewhere:not([hidden])', { timeout: 6000 });
  const n0 = await hellos(), second = await page.context().newPage();
  await second.goto(`http://127.0.0.1:${PORT}/`);
  await up(second); await waits(page);
  await page.waitForTimeout(6000);
  check(await hellos() === n0 + 1, 'two tabs of a paired browser: the one opened last is connected, and stays so');
  check(await page.isHidden('#down') && await page.isHidden('#away') && await second.isHidden('#elsewhere'), 'the other says where it is open, and not that Engine is gone');
  await page.screenshot({ path: `${OUT}/ovcp-web-elsewhere.png` });
  await page.click('#usehere');
  await up(page); await waits(second);
  await page.waitForTimeout(3000);
  check(await hellos() === n0 + 2 && await page.isHidden('#elsewhere'), '"Use it here" takes it back, once');
  await second.click('#usehere');
  await up(second); await waits(page);
  await second.close({ runBeforeUnload: false });
  await up(page);
  check(await page.isHidden('#elsewhere'), 'the tab that has it is closed: the other goes on by itself');

  // the pairing changes while a tab waits
  const received = async what => (await (await fetch(`http://127.0.0.1:${PORT}/fake/log`)).json()).received.filter(r => r.cmd.startsWith(what)).length;
  const asksPin = p => p.waitForSelector('#pairview:not([hidden])', { timeout: 8000 }), token = p => p.evaluate(() => (JSON.parse(localStorage.getItem('rinkdj.pairing')) || {}).token);
  const forget = async p => { await p.click('#menubtn'); await p.click('#forget'); await p.click('#devyes'); };
  const pair = async (p, name) => { await p.fill('#pin', '123456'); await p.fill('#pairname', name); await p.click('#pairgo'); await up(p); };
  const other = await page.context().newPage();
  await other.goto(`http://127.0.0.1:${PORT}/`);
  await up(other); await waits(page);
  for (const name of ['Bench tablet', 'Another name']) {
    const was = await token(other);
    await forget(other);
    await asksPin(other); await asksPin(page);
    await pair(other, name);
    await waits(page);
    const now = await token(other);
    await page.click('#usehere');
    await up(page); await waits(other);
    await page.waitForTimeout(1500);
    check(now && now !== was && await token(page) === now && await page.isHidden('#pairview'), `forgotten and paired again as ${name} in one tab: the other goes on with the new pairing`);
    await other.click('#usehere');
    await up(other); await waits(page);
  }
  // a tab that did not hear of it: the new pairing is neither lost nor taken for its own old one
  await page.evaluate(() => { const g = Storage.prototype.getItem; window.back = () => { Storage.prototype.getItem = g; }; const old = localStorage.getItem('rinkdj.pairing'); Storage.prototype.getItem = function (k) { return k === 'rinkdj.pairing' ? old : g.call(this, k); }; });
  await forget(other); await asksPin(other); await pair(other, 'Another name');
  const kept = await token(other);
  await page.evaluate(() => window.back && window.back());
  await waits(page);
  await page.click('#usehere');
  await up(page); await waits(other);
  check(await token(page) === kept, 'a tab with an old pairing goes on with the new one, and does not delete it');
  // the clock was set back
  await other.evaluate(() => { const now = Date.now; Date.now = () => now() - 3600e3; });
  await other.click('#usehere');
  await up(other); await waits(page);
  await other.waitForTimeout(1500);
  check(await other.isHidden('#elsewhere'), '"Use it here" takes it also when the clock has been set back');
  // forgotten in the tab that waits: the engine is told, and no tab is let in
  const u0 = await received('UNPAIR');
  await forget(page);
  await asksPin(page); await asksPin(other);
  check(await received('UNPAIR') === u0 + 1 && await token(page) === undefined, 'forgotten in the tab that waits: the engine hears of it, and both tabs are out');
  await other.close();
  await pair(page, 'Bench tablet');

  await page.click('#menubtn');
  await page.click('#pairother');
  await page.waitForFunction(() => /\d{6}/.test(document.getElementById('letpin').textContent));
  check(true, 'the corner menu shows the PIN for another device');
  await page.screenshot({ path: `${OUT}/ovcp-web-pair-menu.png` });

  await page.click('#letx');
  await page.click('#menubtn');
  await page.click('#forget');
  await page.click('#devyes');
  await page.waitForSelector('#pairview:not([hidden])', { timeout: 5000 });
  check(await page.evaluate(() => localStorage.getItem('rinkdj.pairing')) === null, '"Forget this device": pair again');
} finally {
  await browser.close();
  fake.kill();
}
console.log(`screenshots in ${OUT}`);
process.exit(failed ? 1 : 0);
