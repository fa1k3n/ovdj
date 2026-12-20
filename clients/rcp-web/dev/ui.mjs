// The screen in a headless Chromium against the fake server (dev/fake.mjs): heartbeat and reconnect, "not
// delivered", Pause/Resume, Stop now, New game behind a second press, the score by hand.
//
//   node dev/ui.mjs [--shots DIR]
//
// Needs playwright-core and a Chromium: PLAYWRIGHT (the path of playwright-core's index.mjs) and CHROMIUM (the
// browser), by default the ones in ~/.cache. Not part of dev/test.mjs, which needs nothing but node.
import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HOME = process.env.HOME;
const PW = process.env.PLAYWRIGHT || `${HOME}/.cache/mytrip-shots/node_modules/playwright-core/index.mjs`;
const CHROMIUM = process.env.CHROMIUM || `${HOME}/.cache/ms-playwright/chromium_headless_shell-1243/chrome-headless-shell-linux64/chrome-headless-shell`;
const args = process.argv.slice(2);
const SHOTS = args.includes('--shots') ? args[args.indexOf('--shots') + 1] : null;
const PORT = 18000 + Math.floor(Math.random() * 2000);
const BASE = `http://127.0.0.1:${PORT}`;
const { chromium } = await import(PW);

const fake = spawn(process.execPath, [path.join(path.dirname(fileURLToPath(import.meta.url)), 'fake.mjs'), '--port', String(PORT)], { stdio: ['ignore', 'pipe', 'inherit'] });
await new Promise(r => fake.stdout.once('data', r));
const hook = async (p) => (await fetch(BASE + p)).text();
const log = async () => JSON.parse(await hook('/fake/log'));
const sleep = ms => new Promise(r => setTimeout(r, ms));
const browser = await chromium.launch({ executablePath: CHROMIUM });
let passed = 0;
const check = async (name, f) => { await f(); passed++; console.log('ok', name); };

try {
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await ctx.newPage();
  page.on('pageerror', e => { console.error('page error', e); process.exitCode = 1; });
  await page.goto(BASE + '/');
  await page.waitForSelector('#conn.ok');
  const shot = async n => { if (SHOTS) await page.screenshot({ path: path.join(SHOTS, n + '.png') }); };

  await check('the HELLO name is kept per browser, over a reload', async () => {
    const name = await page.evaluate(() => localStorage.getItem('rinkdj.name'));
    assert.match(name, /^web-/);
    await page.reload();
    await page.waitForSelector('#conn.ok');
    const hellos = (await log()).received.filter(r => r.cmd.startsWith('HELLO')).map(r => r.cmd);
    assert.deepEqual(hellos, [`HELLO 0.1 ${name}`, `HELLO 0.1 ${name}`]);
  });

  await check('a second tab of the same browser takes another name', async () => {
    const p2 = await ctx.newPage();
    await p2.goto(BASE + '/');
    await p2.waitForSelector('#conn.ok');
    const name = await page.evaluate(() => localStorage.getItem('rinkdj.name'));
    const last = (await log()).received.filter(r => r.cmd.startsWith('HELLO')).pop().cmd;
    assert.equal(last, `HELLO 0.1 ${name}-2`);
    await p2.close();
    await sleep(300);
    assert.equal(await page.textContent('#conn'), 'Connected', 'the first tab was not taken over');
  });

  await check('Pause and Resume are explicit: two screens pressing at once leave it paused', async () => {
    await hook('/fake/play?lane=1-20&at=30000');
    await page.waitForSelector('#pz:not([hidden])');
    assert.equal(await page.textContent('#pz'), '❚❚ Pause');
    const other = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage();
    await other.goto(BASE + '/');
    await other.waitForSelector('#pz:not([hidden])');
    await Promise.all([page.click('#pz'), other.click('#pz')]);
    await page.waitForFunction(() => document.getElementById('pz').textContent === '▶ Resume');
    await other.waitForFunction(() => document.getElementById('pz').textContent === '▶ Resume');
    const pauses = (await log()).ran.filter(c => c.startsWith('PAUSE') || c.startsWith('RESUME'));
    assert.deepEqual(pauses, ['PAUSE 1-20', 'PAUSE 1-20']);
    await shot('paused');
    await page.click('#pz');
    await page.waitForFunction(() => document.getElementById('pz').textContent === '❚❚ Pause');
    assert.equal((await log()).ran.filter(c => /^(PAUSE|RESUME)/.test(c)).at(-1), 'RESUME 1-20');
    await other.context().close();
  });

  await check('Stop music fades, Stop now cuts every channel at once', async () => {
    const n0 = (await log()).ran.length;
    await page.click('#stop');
    await sleep(200);
    assert.deepEqual((await log()).ran.slice(n0).filter(c => c.startsWith('STOP')), ['STOP 1 MIX 800', 'STOP 2 MIX 800'], 'every channel, faded');
    await hook('/fake/play?lane=1-60');
    await page.waitForSelector('#pz:not([hidden])');
    const n = (await log()).ran.length;
    await page.click('#stopnow');
    await page.waitForSelector('#pz', { state: 'hidden' });
    assert.deepEqual((await log()).ran.slice(n).filter(c => c.startsWith('STOP')), ['STOP 1', 'STOP 2'], 'every channel, no fade');
    const bg = await page.$eval('#stopnow', el => getComputedStyle(el).backgroundColor);
    const bg2 = await page.$eval('#stop', el => getComputedStyle(el).backgroundColor);
    assert.notEqual(bg, bg2, 'Stop now looks different from Stop music');
  });

  await check('the score cannot be changed while OVR is connected, and says why', async () => {
    await page.click('#score');
    await page.waitForSelector('#scoreedit:not([hidden])');
    assert.match(await page.textContent('#scoreedit'), /comes from OVR/);
    await shot('score-ovr');
    await page.click('#scoreedit [data-edit=close]');
  });

  await check('the score by hand when OVR is not connected', async () => {
    await hook('/fake/ovr?connected=false');
    await page.click('#score');
    await page.waitForSelector('#scoreedit .pm');
    await shot('score-edit');
    await page.click('#scoreedit [data-edit="home:1"]');
    await page.waitForFunction(() => document.querySelector('#score .n').textContent === '3');
    await page.click('#scoreedit [data-edit="away:-1"]');
    await page.waitForFunction(() => document.querySelectorAll('#score .n')[1].textContent === '0');
    const sets = (await log()).ran.filter(c => c.startsWith('MATCH SET'));
    assert.deepEqual(sets, ['MATCH SET HOME 3', 'MATCH SET AWAY 0']);
    await page.click('#scoreedit [data-edit=close]');
  });

  await check('New game needs a second press, and says to stop the music first', async () => {
    await hook('/fake/play?lane=1-60');
    await page.waitForSelector('#pz:not([hidden])');
    await page.click('#nav-setup');
    await page.click('#newgame');
    await page.waitForFunction(() => /Press again/.test(document.getElementById('newgame').textContent));
    await shot('newgame-armed');
    assert.ok(!(await log()).received.some(r => r.cmd.startsWith('SESSION')), 'one press sends nothing');
    await page.click('#newgame');
    await page.waitForFunction(() => /Stop the music first/.test(document.getElementById('toast').textContent));
    await page.click('#nav-game');
    await page.click('#stopnow');
    await page.waitForSelector('#pz', { state: 'hidden' });
    await page.click('#nav-setup');
    await page.click('#newgame');
    await page.click('#newgame');
    await page.waitForFunction(() => [...document.querySelectorAll('#score .n')].map(e => e.textContent).join('-') === '0-0');
    assert.equal((await log()).ran.filter(c => c.startsWith('SESSION')).pop(), 'SESSION LOAD Saturday FRESH');
  });

  await check('an unarmed New game goes back after 4 s', async () => {
    await page.click('#newgame');
    await sleep(4300);
    assert.equal(await page.textContent('#newgame'), 'New game');
    await page.click('#nav-game');
  });

  await check('a press without a reply in 3 s says "not delivered"; pressing again resends the same REQ id, run once', async () => {
    await hook('/fake/hold?cmd=STOP');
    const n0 = (await log()).ran.length;
    await page.click('#stop');
    const t0 = Date.now();
    await page.waitForSelector('#stop.undelivered', { timeout: 4000 });
    assert.ok(Date.now() - t0 > 2500, 'not before 3 s');
    await shot('not-delivered');
    await sleep(1000);
    const stops = () => log().then(l => l.ran.slice(n0).filter(c => c.startsWith('STOP')));
    assert.deepEqual(await stops(), ['STOP 1 MIX 800', 'STOP 2 MIX 800'], 'not resent by itself');
    await hook('/fake/hold?cmd=');
    await page.click('#stop');
    await page.waitForSelector('#stop:not(.undelivered)');
    const sent = (await log()).received.filter(r => r.cmd === 'STOP 1 MIX 800').slice(-2);
    assert.equal(sent[0].req, sent[1].req, 'the same REQ id');
    assert.deepEqual(await stops(), ['STOP 1 MIX 800', 'STOP 2 MIX 800'], 'the server ran them once');
  });

  await check('a pad whose reply is lost but whose song plays is not marked "not delivered"', async () => {
    await hook('/fake/hold?cmd=PLAY');
    const pad = '[data-key="pad:1-50"]';
    await page.click(pad);
    await page.waitForSelector(pad + '.playing');
    await sleep(3500);
    assert.ok(!(await page.$(pad + '.undelivered')), 'it plays: nothing to press again');
    await hook('/fake/hold?cmd=');
    await page.click('#stopnow');
    await page.waitForSelector('#pz', { state: 'hidden' });
  });

  await check('a pulled connection shows "Offline — reconnecting" within 5 s, then reconnects and subscribes again', async () => {
    await page.waitForSelector('#down', { state: 'hidden' });
    const before = (await log()).received.length;
    await hook('/fake/silence?ms=7000');
    const t0 = Date.now();
    await page.waitForSelector('#down:not([hidden])', { timeout: 6000 });
    const took = Date.now() - t0;
    assert.ok(took <= 5000, `banner after ${took} ms`);
    assert.match(await page.textContent('#down'), /Offline — reconnecting/);
    await shot('offline');
    await page.waitForSelector('#down', { state: 'hidden', timeout: 10000 });
    const name = await page.evaluate(() => localStorage.getItem('rinkdj.name'));
    const after = (await log()).received.slice(before).map(r => r.cmd);
    assert.ok(after.includes(`HELLO 0.1 ${name}`) && after.includes('SUBSCRIBE'), after.join(', '));
    console.log(`   (banner after ${took} ms)`);
  });

  await check('Setup › OVR connection: the switch on (with a game picked) shows the Game sheet; off hides it', async () => {
    // New game above left OVR off: no Game sheet.
    assert.ok(await page.$eval('#dock', el => el.hidden), 'hidden while OVR is off');
    await page.click('#nav-setup');
    await page.click('[data-page=ovr]');
    await shot('settings-ovr-off');
    await page.click('#ovrsw');
    await page.waitForSelector('#gamelist [data-game="1195846"]');
    await page.click('#gamelist [data-game="1195846"]');
    await page.waitForSelector('#ovrsw.on');
    assert.equal(await page.textContent('#ovrswl'), 'On');
    await shot('settings-ovr');
    await page.click('#ovrsw');
    await page.waitForSelector('#ovrsw:not(.on)');
    assert.equal((await log()).ran.filter(c => c.startsWith('MATCH GAME ')).slice(-2).join(', '), 'MATCH GAME 1195846, MATCH GAME OFF');
    await page.click('#ovrsw');   // on again: the game last picked, without asking
    await page.waitForSelector('#ovrsw.on');
    await page.click('#nav-game');
    await page.waitForSelector('#dock:not([hidden])');
  });

  await check('a read mark that was not delivered is sent again by itself after the reconnect', async () => {
    await hook('/fake/goal');
    await page.waitForSelector('.row:not(.read)');
    await hook('/fake/silence?ms=6000');
    await page.click('.row:not(.read)');
    await page.waitForSelector('#down:not([hidden])', { timeout: 6000 });
    await page.waitForSelector('#down', { state: 'hidden', timeout: 10000 });
    await page.waitForFunction(() => !document.querySelector('.row:not(.read)'), null, { timeout: 3000 });
    assert.deepEqual((await log()).ran.filter(c => c.startsWith('MATCH READ')), ['MATCH READ 3405-goal-NOR']);
  });
  await shot('main');
} finally {
  await browser.close();
  fake.kill();
}
console.log(`rcp-web ui: ${passed} checks ok`);
