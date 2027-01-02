// The screen in a headless Chromium against the fake server (dev/fake.mjs): heartbeat and reconnect, "not
// delivered", Pause/Resume, Stop now, New game behind a second press, the score by hand.
//
//   node dev/ui.mjs [--shots DIR] [--part alone|rest]
//
// Needs a browser: see dev/browser.mjs. Not part of dev/test.mjs, which needs nothing but node.
import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { launch } from './browser.mjs';

const args = process.argv.slice(2);
const SHOTS = args.includes('--shots') ? args[args.indexOf('--shots') + 1] : null;
// Checks with a page of their own, which need nothing from those before them: CI runs them in another job, as all
// one after the other take over 5 minutes (#851). Without --part all of them run.
const ALONE = ['(#884)', '(#844)', '(#905, #908, #914)', '(#803)'];
const PART = args.includes('--part') ? args[args.indexOf('--part') + 1] : null;
assert.ok([null, 'alone', 'rest'].includes(PART), '--part is alone or rest');
const PORT = 18000 + Math.floor(Math.random() * 2000);
const BASE = `http://127.0.0.1:${PORT}`;
// The fake and the browser run in a zone where it is now 12:xx, so a game "in 30 min" never crosses midnight
// (the games list gives today's "HH:MM"). Etc/GMT-N is UTC+N.
const off = ((12 - new Date().getUTCHours() + 36) % 24) - 12;
const TZ = `Etc/GMT${off > 0 ? '-' : '+'}${Math.abs(off)}`;

const fake = spawn(process.execPath, [path.join(path.dirname(fileURLToPath(import.meta.url)), 'fake.mjs'), '--port', String(PORT)], { stdio: ['ignore', 'pipe', 'inherit'], env: { ...process.env, TZ } });
await new Promise(r => fake.stdout.once('data', r));
const hook = async (p) => (await fetch(BASE + p)).text();
const log = async () => JSON.parse(await hook('/fake/log'));
const sleep = ms => new Promise(r => setTimeout(r, ms));
const browser = await launch();
let passed = 0;
const met = [];
const check = async (name, f) => {
  const own = ALONE.find(a => name.endsWith(a));
  if (own) met.push(own);
  if (PART && (PART === 'alone') !== !!own) return;
  await f(); passed++; console.log('ok', name);
};

try {
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, timezoneId: TZ });
  const page = await ctx.newPage();
  await ctx.route('https://i.scdn.co/**', r => r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><path fill="#9a6b4f" d="M0 0h4v4H0z"/><circle cx="2" cy="2" r="1.2" fill="#e8d9b5"/></svg>' }));
  // nothing moves behind the songs before RW-63's check: drawn without a graphics card it takes the time others count on
  await hook('/fake/loud?quiet=1');
  page.on('pageerror', e => { console.error('page error', e); process.exitCode = 1; });
  await page.goto(BASE + '/');
  await page.waitForSelector('#conn.ok');
  const shot = async n => { if (SHOTS) await page.screenshot({ path: path.join(SHOTS, n + '.png') }); };

  /** What Setup says, but for the country's row: its channels are the Wi-Fi's (#641). */
  const setupText = async page => (await page.textContent('#setup')).replace((await page.textContent('#countryrow .lbl')), '');
  await check('RW-36 a file\'s own cover, a Spotify song\'s with its title, and a made-up one', async () => {
    const styleOf = l => page.getAttribute(`[data-play="${l}"] .cover`, 'style');
    await page.waitForFunction(() => /^background:url\("data:image\/(jpeg|png);base64,/.test(document.querySelector('[data-play="1-60"] .cover').getAttribute('style')));
    assert.match(await styleOf('1-50'), /^background:radial-gradient/, 'no picture in the file: its made-up cover');
    const asked = async () => (await log()).received.filter(r => r.cmd.startsWith('THUMBNAIL')).map(r => r.cmd);
    await sleep(500);
    const once = await asked();
    assert.equal(new Set(once).size, once.length, 'each is asked for once: ' + once);
    // a picture comes later
    await hook('/fake/picture?clip=goals/unstoppable');
    await page.waitForFunction(() => /^background:url/.test(document.querySelector('[data-play="1-50"] .cover').getAttribute('style')));
    // a Spotify song: its album's cover and its own title; what is under it is drawn when the address does not answer
    await hook('/fake/play?lane=1-40&clip=spotify:track:fake1&now=1');
    await page.waitForFunction(() => /i\.scdn\.co\/image\/fake1/.test(document.querySelector('[data-play="1-40"] .cover').getAttribute('style')));
    assert.match(await styleOf('1-40'), /center\/cover,radial-gradient/);
    assert.equal(await page.textContent('[data-play="1-40"] .tr'), 'Skate "Faster" (Live)');
    await page.waitForFunction(() => document.getElementById('nptitle').textContent === 'Skate "Faster" (Live)'); // drawn a moment after the pads
    assert.match(await page.getAttribute('#npcover', 'style'), /fake1/);
    await shot('covers');
    await page.click('[data-play="1-40"]');
    await page.waitForSelector('[data-play="1-40"]:not(.playing)');
  });

  await check('RW-18 the HELLO name is kept per browser, over a reload', async () => {
    const name = await page.evaluate(() => localStorage.getItem('rinkdj.name'));
    assert.match(name, /^web-/);
    await page.reload();
    await page.waitForSelector('#conn.ok');
    const hellos = (await log()).received.filter(r => r.cmd.startsWith('HELLO')).map(r => r.cmd);
    assert.deepEqual(hellos, [`HELLO 0.1 ${name}`, `HELLO 0.1 ${name}`]);
  });

  await check('RW-20 on a phone: the page is as wide as the screen, and Setup shows that it has more pages (#911, #913)', async () => {
    for (const width of [600, 390, 320]) {
      const c = await browser.newContext({ viewport: { width, height: 844 }, timezoneId: TZ, hasTouch: true, isMobile: true, locale: 'sv-SE' }), g = await c.newPage();
      await g.goto(BASE + '/'); await g.waitForSelector('#conn.ok'); await g.waitForSelector('#tabs');
      // the red badge with the number of new events took the row of tabs past the screen, and the notices with it
      const wide = () => g.evaluate(() => { const b = document.getElementById('badge'); b.hidden = false; b.textContent = '12'; return [document.documentElement.scrollWidth, innerWidth, Math.round(document.querySelector('#strip .ctl').getBoundingClientRect().right)]; });
      const [page, screen, right] = await wide();
      assert.deepEqual([page, screen], [width, width]); assert.ok(right <= width, 'the size buttons');
      await g.tap('#nav-setup');
      const shows = id => g.waitForSelector(id, { state: 'visible', timeout: 5000 }), gone = id => g.waitForSelector(id, { state: 'hidden', timeout: 5000 });
      await shows('#subnext'); await gone('#subprev');
      for (let i = 0; i < 12 && await g.isVisible('#subnext'); i++) { await g.tap('#subnext'); await sleep(500); }
      await gone('#subnext'); await shows('#subprev');
      const last = await g.$$eval('#subnav button:not([hidden])', all => { const r = all.at(-1).getBoundingClientRect(); return r.right; });
      assert.ok(last <= width, 'the last page is in sight');
      // each game of today says how it is in the page's language (#949)
      await g.evaluate(() => document.querySelector('#subnav [data-page=ovr]').click()); await g.evaluate(() => document.getElementById('gamebtn').click());
      await g.waitForSelector('#gamelist .st'); const is = await g.$$eval('#gamelist .st', all => all.map(e => e.textContent));
      assert.ok(is.includes('slut') && is.every(w => ['slut', 'pågår', 'senare'].includes(w)), String(is));
      await c.close();
    }
    // nothing to show where all of them fit
    await page.click('#nav-setup'); await page.waitForSelector('#subnav', { state: 'visible' }); assert.ok(await page.isHidden('#subnext')); await page.click('#nav-game'); await page.waitForSelector('#setup', { state: 'hidden' });
  });

  await check('RW-02 a shortcut with a very long name: the song and its time are in the card, and Paused is said (#893)', async () => {
    const name = 'Publikens egen önskelåt innan nedsläpp i tredje perioden';
    await hook(`/fake/lane?at=1-72&name=${encodeURIComponent(name)}`);
    await hook('/fake/play?lane=1-72&clip=goals/rock-the-rink');
    await page.waitForFunction(n => document.getElementById('nplane').textContent === n, name);
    const card = () => page.evaluate(() => {
      const box = id => document.getElementById(id).getBoundingClientRect(), row = document.querySelector('#np .info').getBoundingClientRect(), t = box('nptitle'), l = box('nplane'), m = box('nptm');
      return { title: t.width, lane: l.width, over: Math.max(t.right - l.left, l.right - m.left), out: m.right - row.right, said: document.getElementById('nplane').scrollWidth - l.width };
    });
    for (const how of ['playing', 'paused']) {
      if (how === 'paused') { await hook('/fake/pause?lane=1-72'); await page.waitForFunction(() => /Paused$/.test(document.getElementById('nplane').textContent)); }
      for (const [w, h] of [[700, 900], [768, 1024], [820, 1180], [1024, 768], [1440, 900]]) {
        await page.setViewportSize({ width: w, height: h }); await sleep(150);
        const c = await card(), said = `${how}, ${w}×${h}: ${JSON.stringify(c)}`;
        assert.ok(c.title >= 60 && c.lane >= 60, said);
        assert.ok(c.over <= 0 && c.out <= 0 && c.said <= 1, said);
        await shot(`long-name-${how}-${w}`);
      }
    }
    await page.setViewportSize({ width: 1440, height: 900 });
    await hook('/fake/stop?lane=1-72');
    await page.waitForFunction(() => document.getElementById('nplane').textContent === '');
    await hook('/fake/lane?at=1-72');   // not before it has stopped: a lane that plays is not removed
    await page.waitForSelector('[data-play="1-72"]', { state: 'detached' });
  });

  await check('RW-18 a second tab of the same browser takes another name', async () => {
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

  await check('RW-18 Pause and Resume are explicit: two screens pressing at once leave it paused', async () => {
    await hook('/fake/play?lane=1-20&at=30000');
    await page.waitForSelector('[data-play="1-20"].playing');
    assert.equal(await page.textContent('#pz'), 'Pause');
    assert.equal(await page.textContent('[data-play="1-20"] .st'), 'PLAYING', 'the pad says no time: that is the header\'s (#163)');
    const other = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, timezoneId: TZ })).newPage();
    await other.goto(BASE + '/');
    await other.waitForSelector('#pz:not([disabled])');
    // At once: neither screen hears of the other's PAUSE before its own press. Without the lag the second click can
    // land after the first PAUSE's event has turned its button into Resume, and it then rightly sends RESUME (#70).
    await hook('/fake/lag?ms=1500');
    await Promise.all([page.click('#pz'), other.click('#pz')]);
    await hook('/fake/lag?ms=0');
    await page.waitForFunction(() => document.getElementById('pz').textContent === 'Resume');
    await other.waitForFunction(() => document.getElementById('pz').textContent === 'Resume');
    const pauses = (await log()).ran.filter(c => c.startsWith('PAUSE') || c.startsWith('RESUME'));
    assert.deepEqual(pauses, ['PAUSE 1-20', 'PAUSE 1-20']);
    await shot('paused');
    await page.click('#pz');
    await page.waitForFunction(() => document.getElementById('pz').textContent === 'Pause');
    assert.equal((await log()).ran.filter(c => /^(PAUSE|RESUME)/.test(c)).at(-1), 'RESUME 1-20');
    await other.context().close();
  });

  await check('RW-18 Fade out fades, Stop now cuts: each sounding or covered lane, the lowest first', async () => {
    // The break music plays (from the Pause check); a goal song covers it.
    await hook('/fake/play?lane=1-60');
    await page.waitForSelector('[data-key="pad:1-60"].playing');
    // #837: only the one that plays has a word
    await page.waitForSelector('[data-key="pad:1-20"].covered');
    assert.deepEqual(await page.$$eval('#pads .pad .st', all => all.map(e => e.textContent)), ['PLAYING']);
    const edge = l => page.$eval(`[data-key="pad:${l}"]`, e => { const s = getComputedStyle(e); return s.borderTopStyle + ' ' + s.borderTopColor; });
    assert.match(await edge('1-20'), /^dashed/);
    await shot('covered');
    const n0 = (await log()).ran.length;
    await page.click('#stop');
    await page.waitForSelector('#pz', { state: 'hidden' });
    await sleep(200);
    assert.deepEqual((await log()).ran.slice(n0).filter(c => /^(STOP|RESUME)/.test(c)), ['STOP 1-20 MIX 800', 'STOP 1-60 MIX 800'], 'per lane, faded, bottom-up');
    await hook('/fake/play?lane=2-10');
    await page.waitForSelector('#pz:not([hidden])');
    const n = (await log()).ran.length;
    await page.click('#stopnow');
    await page.waitForSelector('#pz', { state: 'hidden' });
    assert.deepEqual((await log()).ran.slice(n).filter(c => c.startsWith('STOP')), ['STOP 2-10 MIX 0'], 'per lane, no fade');
    const bg = await page.$eval('#stopnow', el => getComputedStyle(el).backgroundColor);
    const bg2 = await page.$eval('#stop', el => getComputedStyle(el).backgroundColor);
    assert.notEqual(bg, bg2, 'Stop now looks different from Fade out');
  });

  await check('RW-34 a hand-over that is set: the playing shortcut says where it goes, and the other NEXT', async () => {
    const events = await page.evaluate(() => document.querySelectorAll('.rows .row').length);
    await hook('/fake/then?lane=1-60&to=1-20&match=ON');
    await page.waitForSelector('[data-key="pad:1-60"] .then');
    await hook('/fake/play?lane=1-60&clip=goals/glory-days');
    await page.waitForFunction(() => document.querySelector('[data-key="pad:1-20"] .st')?.textContent === 'NEXT');
    assert.equal(await page.getAttribute('[data-key="pad:1-60"] .then', 'title'), 'To Break music, on the beat');
    await shot('hand-over');
    await hook('/fake/then?lane=1-60&to=1-20&match=TEMPO');
    await page.waitForFunction(() => /tempos too far apart/.test(document.querySelector('[data-key="pad:1-60"] .then').title));
    assert.equal(await page.evaluate(() => document.querySelectorAll('.rows .row').length), events, 'BEATS is no event of the match');
    await hook('/fake/warn?say=' + encodeURIComponent('Horn did not start with Home goal: it has no song to play'));
    await page.waitForFunction(() => /Horn did not start/.test(document.querySelector('#warning:not([hidden])')?.textContent || ''));
    const clear = await page.evaluate(() => document.getElementById('now').getBoundingClientRect().top - document.getElementById('warning').getBoundingClientRect().bottom);
    assert.ok(clear >= 0, 'a warning is not over the bar: ' + clear);
    await page.click('#warning');
    await hook('/fake/then?lane=1-60');
    await page.waitForSelector('[data-key="pad:1-60"] .then', { state: 'detached' });
    await page.click('#stopnow');
    await page.waitForSelector('#pz', { state: 'hidden' });
  });

  await check('RW-45 a transition is armed here or elsewhere, stays, and each shortcut says how it would come in', async () => {
    const armed = () => page.$$eval('#arms .armed', l => l.map(e => e.dataset.arm + (e.getAttribute('aria-pressed') === 'true' ? '' : ' not said')));
    assert.deepEqual(await armed(), ['cut']);
    assert.deepEqual(await page.$$eval('#arms button', l => l.map(e => e.title)), ['Cut', 'Crossfade, 4 s', 'On the beat, 8 beats']);
    assert.deepEqual(await page.$$eval('#arms button', l => l.map(e => e.textContent)), ['Cut', 'Fade', 'Beat'], 'a phone has no tooltip (#842)');
    await hook('/fake/play?lane=1-20&clip=pause/organ-loop&now=1&at=5000');
    await page.waitForSelector('[data-key="pad:1-20"].playing');
    assert.equal(await page.$$eval('.how', l => l.length), 0, 'a cut says nothing');
    await page.click('#arm-crossfade');
    await page.waitForSelector('#arm-crossfade.armed');
    assert.deepEqual(await armed(), ['crossfade']);
    assert.equal(await page.getAttribute('[data-key="pad:1-60"] .how', 'data-how'), 'crossfade');
    assert.equal(await page.$('[data-key="pad:1-20"] .how'), null, 'not the one that plays');
    assert.equal(await page.$('[data-key="pad:2-20"] .how'), null, 'not on a bus where nothing is heard');
    await shot('armed-crossfade');
    // another screen arms, and it is seen here; only the ones that fit meet the beat
    const other = await (await browser.newContext({ viewport: { width: 1440, height: 900 }, timezoneId: TZ })).newPage();
    await other.goto(BASE + '/');
    await other.waitForSelector('#arm-crossfade.armed');
    await other.click('#arm-beat');
    await page.waitForSelector('#arm-beat.armed');
    assert.equal(await page.getAttribute('[data-key="pad:1-60"] .how', 'data-how'), 'beat');
    assert.equal(await page.getAttribute('[data-key="pad:1-50"] .how', 'data-how'), 'crossfade');
    await other.context().close();
    await page.click('[data-key="pad:1-60"]');
    await page.waitForSelector('[data-key="pad:1-60"].playing');
    assert.equal((await log()).ran.filter(c => c.startsWith('PLAY')).at(-1), 'PLAY 1-60', 'Engine uses what is armed');
    assert.deepEqual(await armed(), ['beat'], 'it stays');
    await page.click('#arm-cut');
    await page.waitForSelector('#arm-cut.armed');
    assert.equal(await page.$$eval('.how', l => l.length), 0);
    assert.deepEqual((await log()).ran.filter(c => c.startsWith('TRANSITION')), ['TRANSITION ARM CROSSFADE 4000', 'TRANSITION ARM BEAT 8', 'TRANSITION ARM CUT']);
    await page.click('#stopnow');
    await page.waitForSelector('#pz', { state: 'hidden' });
  });

  await check('RW-46 Esc closes what is open, and with nothing open it is Fade out, on every page (#709)', async () => {
    const heard = () => page.waitForSelector('body.heard'), silent = () => page.waitForSelector('body:not(.heard)', { state: 'attached' });
    const stops = async () => (await log()).ran.filter(c => c.startsWith('STOP')).length;
    for (const nav of ['#nav-game', '#nav-songs', '#nav-setup']) {
      await page.click('#nav-game'); if (nav !== '#nav-game') await page.click(nav);
      await hook('/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1'); await heard();
      const n = await stops();
      await page.keyboard.press('Escape'); await silent();
      assert.ok(await stops() > n, nav);
    }
    // with nothing to stop it sends nothing
    let n = await stops(); await page.keyboard.press('Escape'); await sleep(200); assert.equal(await stops(), n);
    await page.click('#nav-game');
    await hook('/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1'); await heard(); n = await stops();
    await page.click('#menubtn'); await page.keyboard.press('Escape'); await page.waitForSelector('#menu', { state: 'hidden' });
    await page.click('#score'); await page.waitForSelector('#scoreedit', { state: 'visible' }); await page.keyboard.press('Escape'); await page.waitForSelector('#scoreedit', { state: 'hidden' });
    await page.click('#nav-songs'); await page.focus('#dfilter'); await page.keyboard.press('Escape');   // while typing it is the field's
    await sleep(200); assert.equal(await stops(), n, 'the song plays on');
    await page.click('#nav-game'); await page.keyboard.press('Escape'); await silent();
  });

  await check('RW-46 the bar is on every page while something is heard, and nothing moves when it comes', async () => {
    const places = () => page.evaluate(() => JSON.stringify([...document.querySelectorAll('.pad,#ann,#arms button,.slider,#dock,.subnav button,.page:not([hidden]) .srow,#drawer:not([hidden])')].filter(e => e.offsetParent || e.id === 'drawer').map(e => { const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })));
    const pages = [['game', '#nav-game'], ['media', '#nav-songs'], ['setup', '#nav-setup']];
    for (const [w, h] of [[1440, 900], [390, 844]]) {
      await page.setViewportSize({ width: w, height: h });
      for (const [name, nav] of pages) {
        await page.click('#nav-game'); if (name !== 'game') await page.click(nav);
        if (name === 'setup') await page.click('[data-page=screen]');
        await sleep(150);
        assert.equal(await page.isVisible('#stopnow'), false, name);
        const was = await places();
        await hook('/fake/play?lane=2-20');   // a horn alone shows it too
        await page.waitForSelector('#stopnow', { state: 'visible' });
        await sleep(100);
        assert.equal(await places(), was, `${name} ${w}: something moved`);
        const hit = await page.evaluate(() => ['pz', 'stop', 'stopnow'].map(i => { const r = document.getElementById(i).getBoundingClientRect(); return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.id + (r.height >= 44 ? '' : ' low'); }));
        assert.deepEqual(hit, ['pz', 'stop', 'stopnow'], `${name} ${w}: under something`);
        if (w > 600 || name !== 'game') { assert.equal(await page.textContent('#nowtitle'), 'Goal Horn'); assert.ok(await page.isVisible('#nowtitle')); assert.match(await page.textContent('#nowleft'), /^\d+:\d\d left$/); }
        await shot(`bar-${name}-${w}`);
        await page.click('#stopnow');
        await page.waitForSelector('#stopnow', { state: 'hidden' });
      }
    }
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.click('#nav-game');
  });

  await check('RW-46 it stays while a song is paused and until a fade is over; a covering Game sheet ends above it', async () => {
    await hook('/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1');
    await page.waitForFunction(() => document.getElementById('nowlane').textContent === 'Home goal');
    await page.click('#dock [data-size=max]');
    await page.waitForSelector('#dock.max');
    await page.click('#pz');
    await page.waitForFunction(() => document.getElementById('pz').textContent === 'Resume');
    assert.ok(await page.isVisible('#stop'));
    await page.click('#pz');
    await page.waitForFunction(() => document.getElementById('pz').textContent === 'Pause');
    await page.click('#stop');
    await page.waitForFunction(() => document.getElementById('nowleft').textContent === 'Fades out');
    assert.ok(await page.isDisabled('#pz')); assert.ok(await page.isVisible('#stopnow'));
    await page.waitForSelector('#stopnow', { state: 'hidden' });
    await page.click('#dock [data-size=open]');
  });

  await check('RW-18 RW-29 a score by hand while OVR feeds it holds until its next report', async () => {
    const homeIs = n => page.waitForFunction(n => document.querySelector('#score .n').textContent === n, n);
    assert.equal(await page.textContent('#score .src'), 'OVR');
    await page.click('#score');
    await page.waitForSelector('#scoreedit .pm');
    assert.match(await page.textContent('#scoreedit'), /score and the clock come from OVR: a change here holds until its next report/);
    await page.click('#scoreedit [data-edit="home:1"]');
    await homeIs('3');
    await page.waitForSelector('#score .rec');
    await shot('score-ovr');
    await hook('/fake/ovr?report=true');
    await homeIs('2');
    assert.equal(await page.$('#score .rec'), null);
    await page.click('#scoreedit [data-edit=close]');
  });

  await check('RW-18 RW-29 OVR stops answering: the score stays, marked, and is kept by hand', async () => {
    await hook('/fake/ovr?connected=false');
    await page.waitForFunction(() => document.querySelector('#score .src.late')?.textContent === 'No answer from OVR');
    assert.match(await page.textContent('#sheetlive'), /^No answer from OVR · updated/);
    await shot('score-stale');
    await page.click('#score');
    await page.click('#scoreedit [data-edit=byhand]');
    await page.waitForSelector('#scoreedit [data-edit=byhand]', { state: 'detached' });
    assert.equal(await page.textContent('#score .src'), 'By hand');
    await shot('score-edit');
    await page.click('#scoreedit [data-edit="home:1"]');
    await page.waitForFunction(() => document.querySelector('#score .n').textContent === '3');
    await page.click('#scoreedit [data-edit="away:-1"]');
    await page.waitForFunction(() => document.querySelectorAll('#score .n')[1].textContent === '0');
    const sets = (await log()).ran.filter(c => /^MATCH (SET|GAMETIME)/.test(c));
    assert.deepEqual(sets, ['MATCH SET HOME 3', 'MATCH GAMETIME OFF', 'MATCH SET HOME 3', 'MATCH SET AWAY 0']);
    await page.click('#scoreedit [data-edit=close]');
  });

  await check('RW-49 the clock is set by hand, within the period, and what is being written stays', async () => {
    const says = () => page.textContent('#score .clk > span'), last = async () => (await log()).ran.filter(c => c.startsWith('MATCH SET')).pop();
    await page.click('#score');
    await page.waitForFunction(() => document.querySelector('#clocktime').value === '12:47');
    // half-written when the score changes: it stays, and is sent when it is pressed
    await page.fill('#clocktime', '18:50');
    await page.click('#scoreedit [data-edit="home:1"]');
    await page.waitForFunction(() => document.querySelector('#scoreedit .er b').textContent === '4');
    await page.click('#scoreedit [data-edit="home:-1"]');
    await page.waitForFunction(() => document.querySelector('#score .n').textContent === '3');
    assert.equal(await page.inputValue('#clocktime'), '18:50');
    await shot('clock-set');
    await page.click('#scoreedit [data-edit=settime]');
    await page.waitForFunction(() => document.querySelector('#score .clk > span').textContent === '18:50');
    assert.equal(await last(), 'MATCH SET CLOCK 38:50');
    // past the period's end: it says so, and nothing is sent
    await page.fill('#clocktime', '20:01');
    await page.press('#clocktime', 'Enter');
    assert.match(await page.textContent('#scoreedit .bad'), /within the period: 0:00 to 20:00/);
    await shot('clock-wrong');
    assert.equal(await last(), 'MATCH SET CLOCK 38:50');
    await page.fill('#clocktime', '1247');
    await page.waitForSelector('#scoreedit .bad', { state: 'detached' });
    await page.press('#clocktime', 'Enter');
    await page.waitForFunction(() => document.querySelector('#score .clk > span').textContent === '12:47');
    assert.equal(await last(), 'MATCH SET CLOCK 32:47');
    assert.equal(await says(), '12:47');
    // a finger's size
    for (const s of ['#clocktime', '#scoreedit [data-edit=settime]']) assert.ok((await (await page.$(s)).boundingBox()).height >= 44, s);
    await page.click('#scoreedit [data-edit=close]');
  });

  await check('RW-54 the next period is a press where the score is, and there is none after the last (#766)', async () => {
    const sent = async () => (await log()).ran.filter(c => c.startsWith('MATCH SET PERIOD')), button = '#scoreedit [data-edit=period]';
    const says = t => page.waitForFunction(t => document.querySelector('#score').textContent.includes(t), t);
    await page.click('#score');
    await page.waitForSelector(button, { state: 'visible' });
    assert.equal(await page.textContent(button), 'Next period');
    assert.ok((await (await page.$(button)).boundingBox()).height >= 44);
    await shot('period-next');
    await page.dblclick(button);   // a double tap passes over no period
    await says('Period 3'); await page.waitForTimeout(700);
    assert.deepEqual(await sent(), ['MATCH SET PERIOD 3']);
    assert.equal(await page.textContent('#score .clk > span'), '0:00');
    assert.equal(await page.textContent(button), 'Overtime');
    await page.click(button); await says('Overtime');
    await page.waitForSelector(button, { state: 'detached' });
    assert.deepEqual(await sent(), ['MATCH SET PERIOD 3', 'MATCH SET PERIOD 4']);
    await page.click('#scoreedit [data-edit=close]');
    await hook('/fake/clock?period=2&clock=32:47'); await says('Period 2');
  });

  await check('RW-29 a score by hand that is not the one of the match data: both show', async () => {
    assert.equal(await page.textContent('#score .rec'), 'OVR has 2–1');
    await shot('score-mismatch');
    await hook('/fake/ovr?connected=true');
    await hook('/fake/ovr?report=true');
    await page.waitForFunction(() => /^Live/.test(document.getElementById('sheetlive').textContent));
    assert.equal(await page.textContent('#score .src'), 'By hand', 'OVR is back for the match data alone');
    assert.equal(await page.textContent('#score .n'), '3');
  });

  await check('RW-17 New game needs a second press, and says to stop the music first', async () => {
    await hook('/fake/play?lane=1-60&clip=goals/rock-the-rink');
    await page.waitForSelector('#pz:not([hidden])');
    await page.click('#nav-setup'); await page.click('[data-page=game]');
    await page.click('#newgame');
    await page.waitForFunction(() => /Press again/.test(document.getElementById('newgame').textContent));
    await shot('newgame-armed');
    assert.ok(!(await log()).received.some(r => r.cmd.startsWith('SESSION')), 'one press sends nothing');
    await page.click('#newgame');
    await page.waitForFunction(() => /Stop the music first/.test(document.getElementById('toast').textContent));
    await page.click('#nav-game');
    await page.click('#stopnow');
    await page.waitForSelector('#pz', { state: 'hidden' });
    await page.click('#nav-setup'); await page.click('[data-page=game]');
    await page.click('#newgame');
    await page.click('#newgame');
    await page.waitForFunction(() => [...document.querySelectorAll('#score .n')].map(e => e.textContent).join('-') === '0-0');
    assert.equal((await log()).ran.filter(c => c.startsWith('SESSION')).pop(), 'SESSION RESTART');
  });

  await check('RW-17 an unarmed New game goes back after 4 s', async () => {
    await page.click('#newgame');
    await sleep(4300);
    assert.equal(await page.textContent('#newgame'), 'New game');
    await page.click('#nav-game');
  });

  await check('RW-27 Setup › Game sets the teams by hand: one MATCH SET, the short form made by the server when left empty', async () => {
    await page.click('#nav-setup'); await page.click('[data-page=game]');
    await page.fill('#thome', 'Testby HC'); await page.fill('#thomec', 'tby');
    await page.fill('#taway', 'Provstads IF'); await page.fill('#tawayc', '');
    await page.click('#teamsuse');
    await page.waitForFunction(() => /Teams set/.test(document.getElementById('toast').textContent));
    // the fake logs the parameters as split (quotes gone): the names arrived whole
    assert.equal((await log()).ran.filter(c => c.startsWith('MATCH SET HOMENAME')).pop(), 'MATCH SET HOMENAME Testby HC HOMECODE TBY AWAYNAME Provstads IF');
    await page.waitForFunction(() => document.getElementById('tawayc').value === 'PRO');
    assert.doesNotMatch(await setupText(page), /\b[12]-\d0\b|channel|layer/i, 'RW-01: no lanes or channels on show');
    await shot('setup-teams');
    await page.click('#nav-game');
  });

  await check('RW-39 Setup › Game chooses how the game is played, and the clock within the period goes by it', async () => {
    const says = t => page.waitForFunction(t => document.querySelector('#score .clk').textContent.includes(t), t);
    await hook('/fake/clock?period=2&clock=32:47');
    await says('12:47');
    await page.click('#nav-setup'); await page.click('[data-page=game]');
    assert.deepEqual(await page.$$eval('#formats button', b => b.map(x => x.textContent + (x.className ? ' *' : ''))), ['3×20 *', '3×15', '2×20', '2×15', '3×8', '2×12', '2×8', '1×16', '1×15', 'U12 cup 1×40']);
    assert.deepEqual(await page.$$eval('#formats button', b => b.map(x => x.title)), ['15 min break', 'First break 4 min, then 15 min', '4 min break', '5 min break',
      ...Array(3).fill('2 min break, running clock'), ...Array(2).fill('No break, running clock'), 'No break']);
    // on a phone they are in rows, and none is outside the screen
    await page.setViewportSize({ width: 390, height: 844 });
    assert.ok(await page.$$eval('#formats button', b => b.every(x => x.getBoundingClientRect().right <= innerWidth)), 'a format is outside the screen');
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.click('[data-format="3×15"]');
    await page.waitForSelector('[data-format="3×15"].on');
    assert.equal((await log()).ran.filter(c => c.startsWith('MATCH FORMAT')).pop(), 'MATCH FORMAT USE 3×15');
    await shot('setup-format');
    await page.click('#nav-game');
    await says('17:47');
    await page.click('#nav-setup'); await page.click('[data-format="2×20"]'); await page.click('#nav-game');
    await hook('/fake/clock?period=OT&clock=41:10');
    await says('1:10'); await says('Overtime');
    // a site whose periods are shorter than the format's says where this one begins (#870)
    await hook('/fake/clock?period=2&clock=18:00&from=15:00&length=15:00');
    await says('3:00');
    await hook('/fake/clock?period=2&clock=21:00&from=15:00&length=15:00');
    await says('6:00');
    await page.click('#nav-setup'); await page.click('[data-format="3×20"]'); await page.click('#nav-game');
    await hook('/fake/clock?period=0');
    await says('Not started');
  });

  await check('RW-18 a press without a reply in 3 s says "not delivered"; a shortcut pressed again resends the same REQ id', async () => {
    const pad = '[data-key="pad:1-50"]';
    await hook('/fake/cue?lane=1-50&clip=goals/unstoppable');   // one more, for the checks after this
    await hook('/fake/lose?cmd=PLAY');
    await page.click(pad);
    const t0 = Date.now();
    await page.waitForSelector(pad + '.undelivered', { timeout: 4000 });
    assert.ok(Date.now() - t0 > 2500, 'not before 3 s');
    await sleep(1000);
    const sent = () => log().then(l => l.received.filter(r => r.cmd === 'PLAY 1-50'));
    const n = (await sent()).length;
    await hook('/fake/lose?cmd=');
    await page.click(pad);
    await page.waitForSelector(pad + '.playing:not(.undelivered)');
    const all = await sent();
    assert.equal(all.length, n + 1, 'not resent by itself');
    assert.equal(all.at(-1).req, all.at(-2).req, 'the same REQ id');
    await page.click('#stopnow');
    await page.waitForSelector('#pz', { state: 'hidden' });
  });

  await check('RW-18 a pad whose reply is lost but whose song plays is not marked "not delivered"', async () => {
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

  await check('RW-18 a pulled connection shows "Offline — reconnecting" within 5 s, then reconnects and subscribes again', async () => {
    await page.waitForSelector('#down', { state: 'hidden' });
    const before = (await log()).received.length;
    await hook('/fake/silence?ms=7000');
    const t0 = Date.now();
    await page.waitForSelector('#down:not([hidden])', { timeout: 6000 });
    const took = Date.now() - t0;
    assert.ok(took <= 5000, `banner after ${took} ms`);
    assert.match(await page.textContent('#down'), /Offline — reconnecting… OV DJ Engine has been gone for 0:0\d/); // RW-41
    await shot('offline');
    await page.waitForSelector('#down', { state: 'hidden', timeout: 10000 });
    const name = await page.evaluate(() => localStorage.getItem('rinkdj.name'));
    const after = (await log()).received.slice(before).map(r => r.cmd);
    assert.ok(after.includes(`HELLO 0.1 ${name}`) && after.includes('SUBSCRIBE'), after.join(', '));
    console.log(`   (banner after ${took} ms)`);
  });

  await check('RW-15 RW-26 RW-29 Setup › Game time and match data chooses what feeds each; every screen\'s Game sheet follows the server', async () => {
    // New game above chose no game; the match data is still OVR's: the Game sheet shows and asks for a game.
    await page.waitForSelector('#dock:not([hidden])');
    await page.waitForFunction(() => /No game chosen/.test(document.getElementById('sheetlive').textContent));
    await page.click('#nav-setup');
    await page.click('[data-page=ovr]');
    await page.waitForSelector('[data-feed="gametime:off"].on');
    await page.click('[data-feed="matchdata:off"]');
    await page.waitForSelector('[data-feed="matchdata:off"].on');
    assert.ok(await page.isHidden('#feed-matchdata'));
    await shot('settings-ovr-off');
    // OVR with no game chosen: the day's games open to pick one.
    await page.click('[data-feed="matchdata:ovr"]');
    await page.waitForSelector('#gamelist [data-game="1195846"]');
    await page.click('#gamelist [data-game="1195846"]');
    await page.waitForSelector('[data-feed="matchdata:ovr"].on');
    await page.waitForFunction(() => /Norrtuna/.test(document.getElementById('ovrgame').textContent));
    await page.click('[data-feed="gametime:ovr"]');
    await page.waitForSelector('[data-feed="gametime:ovr"].on');
    await shot('settings-ovr');
    assert.equal((await log()).ran.filter(c => /^MATCH (OVR|GAME|GAMETIME|MATCHDATA) /.test(c)).slice(-4).join(', '),
      'MATCH MATCHDATA OFF, MATCH MATCHDATA OVR, MATCH GAME 1195846, MATCH GAMETIME OVR');
    await page.click('#nav-game');
    await page.waitForSelector('#dock:not([hidden])');
    // Another screen turns it off (the server's state): the Game sheet goes here too, and comes back with it.
    await hook('/fake/ovr?on=false');
    await page.waitForSelector('#dock', { state: 'hidden' });
    await hook('/fake/ovr?on=true');
    await page.waitForSelector('#dock:not([hidden])');
    await page.waitForFunction(() => !/Waiting|No game/.test(document.getElementById('sheetlive').textContent));
  });

  await check('RW-48 the game is on Profixio or Genius Sports: chosen in Setup, and the Game sheet has their events (#467)', async () => {
    await page.click('#nav-setup'); await page.click('[data-page=ovr]');
    const site = s => page.waitForSelector(`#sites [data-site=${s}].on`), text = id => page.textContent('#' + id);
    await site('ovr');
    const sent = async () => (await log()).ran.filter(c => /^MATCH (GAMES|GAMETIME|MATCHDATA)/.test(c));
    // nothing is fed: the choice stays here, and the engine is not asked for another site's games
    await page.click('[data-feed="gametime:off"]'); await page.click('[data-feed="matchdata:off"]');
    await page.waitForSelector('[data-feed="gametime:off"].on'); await page.waitForSelector('[data-feed="matchdata:off"].on');
    const before = (await sent()).length;
    await page.click('#sites [data-site=profixio]'); await site('profixio');
    assert.equal(await text('gameon'), 'Game on Profixio');
    assert.match(await text('timenote'), /Profixio is some seconds late/);
    await page.click('#gamebtn');
    assert.equal(await text('gamelist'), 'First take the game time or the match data from Profixio.');
    assert.equal((await sent()).length, before);
    // the first section taken from it: its games open
    await page.click('[data-feed="gametime:profixio"]');
    await page.click('#gamelist [data-game="7000001"]');
    await page.click('[data-feed="matchdata:profixio"]');
    await page.waitForFunction(() => document.getElementById('feed-matchdata').textContent === 'From Profixio');
    await page.waitForFunction(() => /IK Testhof/.test(document.getElementById('ovrgame').textContent));
    await shot('settings-profixio');
    await page.click('#nav-game');
    const rows = () => page.$$eval('#rows .row', l => l.map(r => [...r.children].map(c => c.textContent.trim()).filter(Boolean).join(' | ')));
    await page.waitForFunction(() => document.querySelectorAll('#rows .row').length === 4);
    assert.deepEqual(await rows(), ['15:17 | GOAL | TES | #15 Elsa Provare', '16:27 | PENALTY | PRO | #8 Greta Skissgren 2 min, Utvisning', '16:47 | GOAL | TES | #7 Mira Testlund7M', '18:10 | TIMEOUT | PRO']);
    await page.waitForFunction(() => document.getElementById('sheetsite').textContent === 'Profixio');
    assert.equal(await page.textContent('#score .src'), 'Profixio');
    assert.equal(await page.$('#score .pen.pp'), null, 'a suspension is no power play');
    await shot('sheet-handball');
    // another site takes both sections along
    await page.click('#nav-setup');
    await page.click('#sites [data-site=genius]');
    await page.click('#gamelist [data-game="8000001"]');
    await page.waitForFunction(() => document.getElementById('feed-gametime').textContent === 'From Genius Sports' && document.getElementById('feed-matchdata').textContent === 'From Genius Sports');
    assert.match(await text('timenote'), /Genius Sports can be 40 seconds late/);
    await shot('settings-genius');
    await page.click('#nav-game');
    await page.waitForFunction(() => /FOUL/.test(document.getElementById('rows').textContent));
    assert.deepEqual(await rows(), ['05:02 | BASKET | TES | #11 Alva Exempel ass #4 Nora Prov', '05:31 | FOUL | PRO | #23 Ines Mallare personal', '05:40 | BASKET | TES | #9 Saga TestlundFT', '06:05 | BASKET | PRO | #14 Tuva Attrappsson3P']);
    await shot('sheet-basketball');
    // the words are the sport's when the score is by hand too (#649)
    await page.click('#nav-setup'); await page.click('[data-feed="gametime:off"]');
    await page.waitForSelector('[data-feed="gametime:off"].on');
    await hook('/fake/pregame?mins=30');
    await page.click('#nav-game');
    await page.reload(); await page.waitForSelector('#conn.ok');
    await page.waitForFunction(() => /^Start/.test(document.querySelector('#score .clk').textContent));
    // and back to hockey for the checks after this one
    await page.click('#nav-setup'); await page.click('[data-page=ovr]'); await page.click('#sites [data-site=ovr]');
    await page.click('#gamelist [data-game="1195846"]');
    await page.waitForFunction(() => document.getElementById('feed-matchdata').textContent === 'From OVR');
    await page.click('#nav-game');
  });

  await check('RW-11 RW-18 a read mark that was not delivered is sent again by itself after the reconnect', async () => {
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

  // ---------- #14: the Game sheet, sound-effect pads, Setup ----------
  const dockH = async () => { await sleep(80); return page.$eval('#dock', el => el.getBoundingClientRect().height); };
  await check('RW-09 RW-10 the Game sheet collapses, maximizes, comes back at its default size, and a dragged size is kept', async () => {
    await page.click('#dock [data-size=open]'); await sleep(80);
    assert.equal(Math.round(await dockH()), 300, 'default: 5 rows on a 900 px tall window');
    await page.click('#dock [data-size=collapsed]'); await sleep(80);
    assert.ok(await dockH() < 50, 'collapsed: the tabs only');
    assert.ok(await page.$eval('#pane-events', el => el.offsetParent === null), 'no rows when collapsed');
    await page.click('#dock [data-size=max]'); await sleep(80);
    const stage = await page.evaluate(() => document.getElementById('now').getBoundingClientRect().top - document.getElementById('stage').getBoundingClientRect().top);
    assert.equal(Math.round(await dockH()), Math.round(stage), 'maximized: the whole stage above the bar');
    await shot('sheet-max');
    await page.click('#dock [data-size=open]'); await sleep(80);
    const g = await (await page.$('#grip')).boundingBox();
    await page.mouse.move(g.x + g.width / 2, g.y + 8);
    await page.mouse.down();
    await page.mouse.move(g.x + g.width / 2, g.y - 92, { steps: 5 });
    await page.mouse.up();
    assert.equal(Math.round(await dockH()), 400, 'dragged 100 px up');
    await page.reload();
    await page.waitForSelector('#conn.ok');
    await page.waitForSelector('#dock:not([hidden])');
    assert.equal(Math.round(await dockH()), 400, 'kept over a reload');
    await page.click('#dock [data-size=open]'); await sleep(80);
    assert.equal(Math.round(await dockH()), 300, 'the default size again');
  });

  await check('RW-11 a new event while another tab is shown puts a count on Events', async () => {
    await page.click('#tabs [data-tab=home]'); await sleep(80);
    await hook('/fake/timeout');
    await page.waitForSelector('#badge:not([hidden])');
    assert.equal(await page.textContent('#badge'), '1');
    await hook('/fake/timeout');
    await page.waitForFunction(() => document.getElementById('badge').textContent === '2');
    await shot('sheet-badge');
    await page.click('#tabs [data-tab=events]'); await sleep(80);
    await page.waitForSelector('#badge', { state: 'hidden' });
    // each part of a row is inside its row, and beside the one before (#784)
    const out = await page.$$eval('#rows .row', rows => rows.filter(row => { const r = row.getBoundingClientRect(); let from = r.left - 1;
      return [...row.children].some(c => { const b = c.getBoundingClientRect(), wrong = b.left < from || b.right > r.right + 1 || b.top < r.top - 1 || b.bottom > r.bottom + 1; from = b.right - 1; return wrong; }); }).length);
    assert.equal(out, 0, 'rows with a part outside');
    const last = await page.$eval('#rows', el => { const r = el.lastElementChild.getBoundingClientRect(), b = el.getBoundingClientRect(); return r.bottom <= b.bottom + 1; });
    assert.ok(last, 'the newest row is in view');
  });

  await check('RW-12 RW-14 line-ups in read-out order; a click strikes a row, a 3 s hold undoes it with a ring around the pointer', async () => {
    await page.click('#tabs [data-tab=home]'); await sleep(80);
    await page.waitForSelector('#pane-lu .lrow');
    assert.deepEqual(await page.$$eval('#pane-lu .grp', els => els.map(e => e.textContent)), ['GOALIES', 'LINE 1', 'LINE 2', 'LINE 3', 'LINE 4', 'COACHES']);
    assert.match(await page.textContent('#pane-lu .lrow'), /#1\s*Hugo Ekström\s*G/);
    assert.match(await page.$$eval('#pane-lu .lrow', els => els.at(-2).textContent), /Mats Ekdahl\s*Head coach/, 'coaches last, "Last, First" turned around');
    const first = '#pane-lu .lrow >> nth=0';
    await page.click(first);
    await page.waitForSelector('#pane-lu .lrow.read');
    assert.ok(await page.$eval('#pane-lu .lrow:nth-child(3)', el => el.classList.contains('next')), 'the next row is marked');
    // A 3 s hold, with a mouse: a 26 px ring around the pointer, filling.
    const b = await (await page.$(first)).boundingBox();
    await page.mouse.move(b.x + 300, b.y + b.height / 2);
    await page.mouse.down();
    await sleep(1500);
    const ring = await page.$eval('#ring', el => ({ shown: !el.hidden, w: +el.firstChild.getAttribute('width'), r: +el.querySelector('.fg').getAttribute('r'), x: el.getBoundingClientRect().left + el.getBoundingClientRect().width / 2 }));
    assert.ok(ring.shown && ring.r === 26, JSON.stringify(ring));
    assert.ok(Math.abs(ring.x - (b.x + 300)) < 2, 'centred on the pointer');
    await shot('ring-mouse');
    assert.ok(await page.$eval('#pane-lu .lrow', el => el.classList.contains('read')), 'still struck at 1.5 s');
    await sleep(1700);
    await page.mouse.up();
    assert.ok(!(await page.$eval('#pane-lu .lrow', el => el.classList.contains('read'))), 'undone after 3 s');
    assert.ok(await page.$eval('#ring', el => el.hidden), 'the ring goes');
    // Letting go early changes nothing.
    await page.click(first);
    await page.mouse.move(b.x + 300, b.y + b.height / 2);
    await page.mouse.down(); await sleep(1000); await page.mouse.up(); await sleep(2300);
    assert.ok(await page.$eval('#pane-lu .lrow', el => el.classList.contains('read')), 'an early release keeps the mark');
    // With a finger: a 56 px ring.
    await page.$eval('#pane-lu .lrow', el => { const r = el.getBoundingClientRect(); el.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, pointerType: 'touch', clientX: r.left + 300, clientY: r.top + 20, isPrimary: true })); });
    await sleep(300);
    assert.equal(await page.$eval('#ring .fg', el => +el.getAttribute('r')), 56);
    await shot('ring-touch');
    await page.$eval('#pane-lu .lrow', el => window.dispatchEvent(new PointerEvent('pointerup', { pointerType: 'touch' })));
    // The marks are this screen's, by number, and stay over a reload.
    const keys = await page.evaluate(() => Object.keys(localStorage).filter(k => k.startsWith('rinkdj.lu.')).map(k => localStorage.getItem(k)).join());
    assert.match(keys, /home:#1/);
    assert.doesNotMatch(keys, /Hugo|Ekström/, 'no names kept');
    await page.click('#dock [data-size=max]'); await sleep(80);
    assert.equal(await page.$$eval('#pane-lu .lu .col', els => els.length), 2, 'maximized: two columns');
    await shot('sheet-max-home');
    await page.click('#dock [data-size=open]'); await sleep(80);
    // The 3 s undo on Events has the same ring and sends MATCH UNREAD.
    await page.click('#tabs [data-tab=events]'); await sleep(80);
    const row = await (await page.$('#rows .row.read')).boundingBox();
    const id = await page.$eval('#rows .row.read', el => el.dataset.id);
    await page.mouse.move(row.x + 400, row.y + row.height / 2);
    await page.mouse.down(); await sleep(800);
    assert.ok(await page.$eval('#ring', el => !el.hidden), 'the ring on Events too');
    await sleep(2400); await page.mouse.up();
    await page.waitForFunction(i => !document.querySelector(`#rows .row[data-id="${i}"]`).classList.contains('read'), id);
    assert.equal((await log()).ran.filter(c => c.startsWith('MATCH UNREAD')).at(-1), `MATCH UNREAD ${id}`);
  });

  await check('RW-13 a line-up not in OVR: "not published yet" early, "still missing · N min to start" from 10 min before', async () => {
    await hook('/fake/roster?away=none&officials=none');
    await hook('/fake/pregame?mins=30');
    await page.reload(); await page.waitForSelector('#conn.ok');
    await page.click('#tabs [data-tab=away]'); await sleep(80);
    await page.waitForFunction(() => /Line-up not published yet · game starts \d\d:\d\d/.test(document.getElementById('pane-lu').textContent));
    assert.match(await page.textContent('#score .clk'), /Puck drop/);
    await hook('/fake/pregame?mins=8');
    await page.reload(); await page.waitForSelector('#conn.ok');
    await page.waitForFunction(() => /Line-up still missing · [78] min to start/.test(document.getElementById('pane-lu').textContent));
    assert.ok(await page.$eval('#tabs [data-tab=away] .dot', el => !el.hidden), 'a dot on the tab');
    assert.match(await page.textContent('#sheetlive'), /line-ups pending/);
    await shot('away-missing');
    await page.click('#tabs [data-tab=officials]'); await sleep(80);
    await page.waitForFunction(() => /Line-up not published yet/.test(document.getElementById('pane-lu').textContent));
    await shot('officials-not-published');
    await page.click('#tabs [data-tab=home]'); await sleep(80);
    await page.waitForSelector('#pane-lu .lrow');
    await hook('/fake/roster');
    await page.click('#tabs [data-tab=events]'); await sleep(80);
  });

  const padCheck = () => page.evaluate(() => {
    const col = document.getElementById('padcol'), pads = document.getElementById('pads');
    return { col: col.clientHeight, pads: pads.getBoundingClientRect().height, rows: getComputedStyle(pads).gridTemplateRows.split(' ').length, low: pads.classList.contains('low'),
      n: pads.children.length, ann: document.getElementById('ann').getBoundingClientRect().height };
  });
  await check('RW-05 every lane is a pad; low rows when there are many, never under 44 px; the pads and Announce are capped', async () => {
    for (const [w, h, mode] of [[1456, 816, 'open'], [1456, 816, 'collapsed'], [1366, 768, 'open'], [1366, 768, 'collapsed'], [1920, 1080, 'open'], [1920, 1080, 'collapsed']]) {
      await page.setViewportSize({ width: w, height: h });
      await page.click(`#dock [data-size=${mode}]`); await sleep(230);
      const c = await padCheck(), row = (c.pads - (c.rows - 1) * (c.low ? 8 : 12)) / c.rows;
      assert.equal(c.n, 16, 'the music and the sound effects');
      assert.ok(row >= 43.5 && row <= 246, `${w}×${h} ${mode}: ${JSON.stringify(c)}`);
      assert.equal(c.low, c.pads < c.rows * 100 + (c.rows - 1) * 12, `${w}×${h} ${mode}: ${JSON.stringify(c)}`);
      assert.ok(c.ann <= Math.max(110, c.pads) + 1, `${w}×${h} ${mode}: Announce no taller than the pads`);
      await shot(`pads-${w}x${h}-${mode}`);
    }
    await page.setViewportSize({ width: 1456, height: 816 });
    await page.click('#dock [data-size=collapsed]'); await sleep(80);
  });

  await check('RW-19 Setup › Look › Shortcut text: Small, Medium, Large, kept on this screen; nothing clipped at any size', async () => {
    const fit = () => page.evaluate(() => {
      const bad = [];
      for (const pad of document.querySelectorAll('#pads .pad')) {
        const r = pad.getBoundingClientRect(), name = pad.querySelector('b'), n = name.getBoundingClientRect();
        const top = pad.querySelector('.ptop'), t = top && top.offsetParent && top.getBoundingClientRect();
        const tr = pad.querySelector('.tr'), x = tr && tr.getBoundingClientRect();
        if (name.scrollWidth > name.clientWidth + 1) bad.push(`${name.textContent}: name cut`);
        for (const e of [name, tr]) if (e && e.offsetWidth && e.scrollHeight > e.clientHeight + 1) bad.push(`${e.textContent}: cut across (#852)`);
        if (n.top < r.top || n.bottom > r.bottom) bad.push(`${name.textContent}: name outside`);
        if (t && n.top < t.bottom - 1) bad.push(`${name.textContent}: name over the top row`);
        if (x && (x.bottom > r.bottom - 2 || x.top < n.bottom - 1)) bad.push(`${name.textContent}: song outside`);
      }
      return { bad, size: parseFloat(getComputedStyle(document.querySelector('#pads .pad b')).fontSize) };
    });
    const sizes = {};
    for (const t of ['small', 'medium', 'large']) {
      await page.click('#nav-setup'); await page.click('[data-page=screen]');
      await page.click(`[data-padtext=${t}]`);
      await page.click('#nav-game'); await sleep(80);
      for (const [w, h] of [[1366, 768], [1456, 816], [1920, 1080]]) {
        await page.setViewportSize({ width: w, height: h });
        for (const mode of ['open', 'collapsed']) {
          await page.click(`#dock [data-size=${mode}]`); await sleep(120);
          const f = await fit(), c = await padCheck();
          assert.deepEqual(f.bad, [], `${t} ${w}×${h} ${mode}`);
          assert.ok(c.pads <= c.rows * 257, `${t} ${w}×${h} ${mode}: slot pads capped`);
          if (w === 1456) sizes[t] = f.size;
          if (mode === 'collapsed') await shot(`padtext-${t}-${w}x${h}`);
        }
      }
    }
    assert.ok(sizes.small < sizes.medium && sizes.medium < sizes.large, JSON.stringify(sizes));
    // both lines are whole at every height of a shortcut: a tablet upright, a laptop, a phone, and a phone on its side (#852, #879)
    for (const text of ['small', 'medium', 'large']) for (const [w, h] of [[820, 1180], [834, 1194], [768, 1024], [600, 900], [1440, 900], [1280, 800], [390, 844], [640, 360], [568, 320]]) {
      const c = await browser.newContext({ viewport: { width: w, height: h }, hasTouch: true, timezoneId: TZ }), p = await c.newPage();
      await p.addInitScript(t => localStorage.setItem('rinkdj.padText', t), text);
      await p.goto(BASE + '/'); await p.waitForSelector('#conn.ok'); await p.waitForSelector('#pads .pad'); await sleep(200);
      for (const mode of ['collapsed', 'open']) {
        if (!await p.isVisible(`#dock [data-size=${mode}]`)) continue;
        await p.click(`#dock [data-size=${mode}]`); await sleep(150);
        const cut = await p.evaluate(() => [...document.querySelectorAll('#pads .pad')].flatMap(pad => [...pad.querySelectorAll('b,.tr')]
          .filter(e => e.offsetWidth && (e.scrollHeight > e.clientHeight + 1 || e.getBoundingClientRect().bottom > pad.getBoundingClientRect().bottom)).map(e => e.textContent)));
        assert.deepEqual(cut, [], `${text} ${w}×${h} ${mode}: cut across`);
      }
      await c.close();
    }
    assert.ok(sizes.medium < 25, 'Medium is a little smaller than before (25 px)');
    await page.reload(); await page.waitForSelector('#conn.ok');
    assert.equal(await page.evaluate(() => document.documentElement.dataset.padtext), 'large', 'kept over a reload');
    assert.equal(await page.evaluate(() => localStorage.getItem('rinkdj.padText')), 'large');
    await page.click('#nav-setup'); await page.click('[data-page=screen]'); await page.click('[data-padtext=medium]'); await page.click('#nav-game');
    await page.setViewportSize({ width: 1456, height: 816 });
    await page.click('#dock [data-size=collapsed]'); await sleep(80);
  });

  await check('RW-06 a sound effect plays with the music, takes turns in its group, and its sound is there again', async () => {
    const horn = '[data-play="2-20"]', drums = '[data-play="2-30"]';
    const goal = `[data-play="${await page.getAttribute('#pads .pad.cued[data-play^="1-"]', 'data-play')}"]`;
    await page.click(goal);
    await page.waitForSelector(goal + '.playing');
    await page.click(horn);
    await page.waitForSelector(horn + '.playing');
    assert.equal((await log()).ran.filter(c => c.startsWith('PLAY 2-20')).at(-1), 'PLAY 2-20');
    assert.ok(await page.$(goal + '.playing'), 'both sound');
    // one of the same group over it: that one's turn
    await page.click(drums);
    await page.waitForSelector(drums + '.playing');
    await page.waitForSelector(horn + '.cued');
    assert.ok(await page.$(goal + '.playing'), 'the music goes on');
    await sleep(1000);   // sooner it is a double tap (#902)
    await page.click(drums);
    await page.waitForSelector(drums + '.cued');
    assert.equal((await log()).ran.filter(c => c.startsWith('STOP')).at(-1), 'STOP 2-30 MIX 800');
    assert.match(await page.textContent(drums), /Drumline/, 'the sound stays');
    await page.click(goal);
    await page.waitForSelector(goal + ':not(.playing)');
  });

  await check('RW-07 Setup › Sound effects adds a pad with a sound, changes its sound and removes it', async () => {
    await page.click('#nav-setup');
    await page.click('[data-page=presets]');
    await page.waitForSelector('#presetlist [data-psound="2-20"]');
    await shot('settings-presets');
    await page.fill('#pname', 'Test horn');
    await page.selectOption('#pclip', 'sfx/siren');
    await page.click('#padd');
    await page.waitForSelector('#presetlist [data-psound="2-110"]');
    const ran = (await log()).ran.filter(c => /^(LANE|LOADBG)/.test(c));
    assert.deepEqual(ran.slice(-2), ['LANE ADD 2-110 Test horn LOOP ON', 'LOADBG 2-110 sfx/siren REPLACE'], 'RW-24 a sound effect is a lane of the second group that loops');
    await page.selectOption('#presetlist [data-psound="2-110"]', 'sfx/buzzer');
    await page.waitForFunction(() => (document.querySelector('#presetlist [data-psound="2-110"]').closest('.srow').textContent).includes('Buzzer'));
    assert.equal((await log()).ran.filter(c => c.startsWith('LOADBG')).at(-1), 'LOADBG 2-110 sfx/buzzer REPLACE');
    await page.click('#presetlist [data-premove="2-110"]');
    await page.waitForSelector('#presetlist [data-psound="2-110"]', { state: 'detached' });
    assert.equal((await log()).ran.filter(c => c.startsWith('LANE')).at(-1), 'LANE REMOVE 2-110');
    assert.doesNotMatch(await setupText(page), /\b[12]-\d0\b|channel|layer/i, 'RW-01: no lanes or channels on show');
  });

  await check('RW-03 Setup › Look: Light, kept on this screen', async () => {
    await page.click('[data-page=screen]');
    await page.click('[data-skin=light]');
    await page.waitForFunction(() => document.body.classList.contains('light'));
    await page.click('#nav-game');
    await shot('light');
    await page.reload(); await page.waitForSelector('#conn.ok');
    assert.ok(await page.evaluate(() => document.body.classList.contains('light')));
    await page.click('#nav-setup'); await page.click('[data-page=screen]'); await page.click('[data-skin=dark]'); await page.click('#nav-game');
  });

  await check('RW-12 RW-18 another game followed: the events and line-ups of the old one go', async () => {
    await page.click('#tabs [data-tab=home]'); await sleep(80);
    await page.waitForSelector('#pane-lu .lrow');
    await page.click('#nav-setup'); await page.click('[data-page=ovr]');
    await page.click('#gamebtn');
    await page.waitForSelector('#gamelist [data-game="1195851"]');
    await page.click('#gamelist [data-game="1195851"]');
    await page.click('#nav-game'); await sleep(200);
    await page.waitForFunction(() => /Line-up (not published yet|still missing)/.test(document.getElementById('pane-lu').textContent));
    await page.click('#tabs [data-tab=events]'); await sleep(80);
    assert.match(await page.textContent('#rows'), /No events yet/);
    await page.click('#nav-setup'); await page.click('#gamebtn');
    await page.waitForSelector('#gamelist [data-game="1195846"]');
    await page.click('#gamelist [data-game="1195846"]');
    await page.click('#nav-game');
    await page.waitForSelector('#rows .row');
  });

  await check('RW-21 a server with no channels set up: the screen says so, and the note goes once it has them', async () => {
    assert.ok(await page.isHidden('#nosetup'));
    await hook('/fake/nochannels');
    await page.waitForSelector('#nosetup:not([hidden])');
    assert.equal(await page.textContent('#nosetup'), 'No buses set up — see default.toml where Engine runs');
    await shot('no-channels');
    await hook('/fake/nochannels?back=1');
    await page.waitForSelector('#nosetup', { state: 'hidden' });
  });

  await check('RW-20 Enter held down on a shortcut is one press (#885)', async () => {
    const pad = '[data-key="pad:1-50"]', n = (await log()).ran.length;
    await hook('/fake/play?lane=1-50&clip=goals/unstoppable');   // one more in the lane, for the checks after this
    await page.waitForSelector(pad + '.playing');
    await page.focus(pad);
    for (let i = 0; i < 8; i++) { await page.keyboard.down('Enter'); await sleep(40); }   // the second and on are repeats
    await page.keyboard.up('Enter');
    await sleep(300);
    assert.deepEqual((await log()).ran.slice(n).filter(c => /^(PLAY|STOP) /.test(c)), ['STOP 1-50 MIX 800']);
  });

  await check('RW-20 no tap is lost while the screen redraws: 200 taps during a storm of state, TIME and MATCH events every 50 ms', async () => {
    await page.setViewportSize({ width: 1456, height: 816 });
    await page.click('#nav-game');
    await page.click('#dock [data-size=open]'); await sleep(80);
    await page.click('#tabs [data-tab=events]'); await sleep(80);
    const ids = [];
    for (let i = 0; i < 30; i++) await hook('/fake/timeout');
    await page.waitForFunction(() => document.querySelectorAll('#rows .row:not(.read)').length >= 30);
    ids.push(...await page.$$eval('#rows .row:not(.read)', els => els.slice(-30).map(e => e.dataset.id)));
    await hook('/fake/storm?ms=50&for=120000&keep=1-20');
    await sleep(300);
    // A tap: down, 70 ms (a redraw or more in between), up.
    const tapAt = async b => { await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2); await page.mouse.down(); await sleep(70); await page.mouse.up(); };
    const tap = async sel => tapAt(await page.$eval(sel, el => { const r = el.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; }));
    const count = async (n0, re) => (await log()).received.slice(n0).filter(r => re.test(r.cmd)).length;
    const lost = [];
    // Game sheet rows: each tap marks one row read.
    let n0 = (await log()).received.length;
    for (const id of ids) {
      const sel = `#rows .row[data-id="${id}"]`;
      await page.$eval(sel, el => el.scrollIntoView({ block: 'center' }));
      await tap(sel); await sleep(40);
    }
    await sleep(300);
    const reads = await count(n0, /^MATCH READ /);
    if (reads !== 30) lost.push(`rows ${reads}/30`);
    await page.click('#dock [data-size=collapsed]'); await sleep(120);
    // A slot pad, played and stopped by turns.
    n0 = (await log()).received.length;
    // each tap is a second after the one before it by the page's own clock: faster ones are double taps (#902)
    await page.evaluate(() => { let later = 0; addEventListener('pointerdown', window.later = () => { later += 1000; }, true); performance.now = () => Performance.prototype.now.call(performance) + later; });
    for (let i = 0; i < 60; i++) { await tap('[data-key="pad:1-50"]'); await sleep(80); }
    await sleep(300);
    const pads = await count(n0, /^(PLAY|STOP) 1-50\b/);
    if (pads !== 60) lost.push(`pad ${pads}/60`);
    // A sound-effect pad.
    n0 = (await log()).received.length;
    for (let i = 0; i < 30; i++) { await tap('[data-key="pad:2-30"]'); await sleep(80); }
    await sleep(300);
    const pre = await count(n0, /^(PLAY|STOP) 2-30\b/);
    if (pre !== 30) lost.push(`effect ${pre}/30`);
    await page.evaluate(() => { delete performance.now; removeEventListener('pointerdown', window.later, true); });
    // Announce: down and back up by turns, one command per channel.
    n0 = (await log()).received.length;
    for (let i = 0; i < 40; i++) { await tap('#ann'); await sleep(80); }
    await sleep(300);
    const ann = await count(n0, /^MIXER 1 DUCK /);
    if (ann !== 40) lost.push(`announce ${ann}/40`);
    // Fade out: the storm starts Break music again after each.
    n0 = (await log()).received.length;
    for (let i = 0; i < 40; i++) { await page.waitForSelector('[data-key="pad:1-20"].playing, [data-key="pad:1-20"].suspended'); await tap('#stop'); await sleep(150); }
    await sleep(300);
    const stops = await count(n0, /^STOP 1-20 MIX 800/);
    if (stops !== 40) lost.push(`stop ${stops}/40`);
    // The 3 s hold-to-undo still works through the storm.
    await page.click('#dock [data-size=open]'); await sleep(120);
    const held = `#rows .row[data-id="${ids[29]}"]`;
    await page.$eval(held, el => el.scrollIntoView({ block: 'center' }));
    n0 = (await log()).received.length;
    const hb = await page.$eval(held, el => { const r = el.getBoundingClientRect(); return { x: r.x + 300, y: r.y + r.height / 2 }; });
    await page.mouse.move(hb.x, hb.y); await page.mouse.down(); await sleep(3300); await page.mouse.up();
    await sleep(300);
    const undo = await count(n0, new RegExp(`^MATCH UNREAD ${ids[29]}$`));
    if (undo !== 1) lost.push(`hold-to-undo ${undo}/1`);
    await hook('/fake/storm?for=0');
    console.log(`   (rows ${reads}/30, pad ${pads}/60, effect ${pre}/30, announce ${ann}/40, stop ${stops}/40)`);
    assert.deepEqual(lost, [], 'taps lost');
    if (await page.$eval('#ann', el => el.classList.contains('on'))) await page.click('#ann');
    await page.click('#stopnow');
  });

  await check('#903 #904 on a phone: what Load says is in sight, and Media lies over all of Queue', async () => {
    const c = await browser.newContext({ viewport: { width: 390, height: 844 }, timezoneId: TZ, hasTouch: true, isMobile: true, locale: 'sv-SE' }), g = await c.newPage();
    await g.goto(BASE + '/'); await g.waitForSelector('#conn.ok');
    await g.tap('#nav-setup'); await g.tap('[data-page=gametype]');
    const last = g.locator('[data-gtload]').last();
    await last.scrollIntoViewIfNeeded(); await last.tap();
    await g.waitForSelector('#gtprev .prev');
    const seen = () => g.$eval('#gtprev .gh', e => { const r = e.getBoundingClientRect(), on = document.elementFromPoint(r.x + 5, r.y + r.height / 2); return e.contains(on); });
    for (let i = 0; i < 40 && !await seen(); i++) await sleep(50);
    assert.ok(await seen(), 'the question');
    if (SHOTS) await g.screenshot({ path: path.join(SHOTS, 'load-phone.png') });
    await g.tap('#gtprev [data-gtcancel]');
    await g.tap('#nav-plan'); await g.waitForSelector('#planlanes .pl-cov i');
    await g.tap('#nav-songs'); await g.waitForSelector('#drawer:not([hidden])'); await sleep(300);
    await g.addStyleTag({ content: '.pl-cov i,.pl-fr em{pointer-events:auto!important}' });   // else what lies on top is not found
    const through = await g.$$eval('#planlanes .pl-cov i, #planlanes .pl-fr em', els => els.filter(e => { const r = e.getBoundingClientRect(), on = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return on && e.closest('#plan').contains(on); }).length);
    assert.equal(through, 0, 'covers through Media');
    if (SHOTS) await g.screenshot({ path: path.join(SHOTS, 'media-phone.png') });
    await c.close();
  });

  await check('RW-21 RW-22 a server with no pads offers the standard game type, which loads with one click', async () => {
    await page.setViewportSize({ width: 1366, height: 860 });
    await page.click('#nav-game');
    await hook('/fake/nolanes');
    await page.waitForSelector('#nosetup:not([hidden]) [data-loadstd]');
    assert.match(await page.textContent('#nosetup'), /^No shortcuts set up yet/);
    await shot('gametype-empty');
    await page.click('[data-loadstd]');
    await page.waitForSelector('[data-key="pad:1-60"]');
    assert.ok((await log()).ran.some(c => c.startsWith('GAMETYPE LOAD')), 'one GAMETYPE LOAD');
    await page.waitForSelector('#nosetup', { state: 'hidden' });
    assert.equal(await page.$$eval('#pads .pad', els => els.length), 7, 'the music and Crowd SFX');
    assert.ok(await page.$('[data-play="2-10"]'));
    // RW-23 the pad's colour and icon are the lane's own, from the game type.
    assert.equal(await page.$eval('[data-key="pad:1-30"] .ic', el => getComputedStyle(el).color), 'rgb(240, 201, 74)');
    await shot('gametype-standard-loaded');
    // RW-43 the background is the sport's, and plain without one
    // set and read at once: the page draws itself anew with the server's sport when it hears of anything
    const behind = sport => page.evaluate(sport => { if (sport) document.body.dataset.sport = sport; return [document.body.dataset.sport, (getComputedStyle(document.body).backgroundImage.match(/bg\/\w+\.jpg/) || ['plain'])[0]].join(' '); }, sport);
    assert.equal(await behind(), 'hockey bg/hockey.jpg');
    assert.equal(await behind('wrestling'), 'wrestling bg/wrestling.jpg');
    assert.equal(await behind('curling'), 'curling plain', 'one there is no drawing of');
  });

  await check('RW-22 Setup › Game type: a preview, then load; refused while music plays; save as a file; a bad file says why', async () => {
    await page.click('#nav-setup'); await page.click('[data-page=gametype]');
    await page.waitForSelector('[data-gtload="f10-poolspel.json"]');
    assert.match(await page.textContent('#gtnowtxt'), /7 shortcuts/);
    // The music plays: the preview says to stop it first, and Load is off.
    await hook('/fake/play?lane=1-20&clip=pause/organ-loop');
    await sleep(300);
    await page.click('[data-gtload="f10-poolspel.json"]');
    await page.waitForSelector('#gtprev .prev [data-gtconfirm]');
    assert.match(await page.textContent('#gtprev'), /Stop the music first/);
    assert.ok(await page.$eval('[data-gtconfirm]', b => b.disabled));
    await page.click('#nav-game'); await page.click('#stopnow'); await sleep(200);
    await page.click('#nav-setup');
    await page.click('[data-gtcancel]');
    await page.click('[data-gtload="f10-poolspel.json"]');
    await page.waitForSelector('#gtprev .prev [data-gtconfirm]:not([disabled])');
    const prev = await page.textContent('#gtprev');
    assert.match(prev, /F10 poolspel/); assert.match(prev, /Medals/); assert.match(prev, /GONE/); assert.match(prev, /Home goal/); assert.match(prev, /GONE.*Intermission/s);
    assert.match(prev, /It is a new game: the score, the clock and the game followed are cleared/);
    assert.match(prev, /1 song is not in this computer's music folder/); assert.match(prev, /warmup\/arena-anthem/);
    assert.ok((await log()).ran.some(c => c.startsWith('GAMETYPE CHECK')), 'the server says what it would do');
    await shot('gametype-preview');
    await page.click('[data-gtconfirm]');
    await page.waitForFunction(() => /LOADED/.test(document.getElementById('gtprev').textContent));
    assert.match(await page.textContent('#gtprev'), /warmup\/arena-anthem/);
    await page.waitForFunction(() => /5 shortcuts/.test(document.getElementById('gtnowtxt').textContent));
    // a new game (#682): nothing of the last one's score, period and clock
    await page.waitForFunction(() => /Not started.*––:––/s.test(document.querySelector('#score .clk').textContent));
    assert.deepEqual(await page.$$eval('#score .n', l => l.map(n => n.textContent)), ['0', '0']);
    assert.doesNotMatch(await setupText(page), /\b[12]-\d0\b|channel|layer|GAMETYPE/i, 'RW-01: no lanes, channels or OVCP words on show');
    // Save this setup: the server's GAMETYPE GET, kept as a file.
    await page.fill('#gtname', 'Pool day');
    const [dl] = await Promise.all([page.waitForEvent('download'), page.click('#gtsave')]);
    assert.equal(dl.suggestedFilename(), 'pool-day.json');
    const saved = JSON.parse(await (await import('node:fs')).promises.readFile(await dl.path(), 'utf8'));
    assert.equal(saved.format, 'rinkdj-game-type'); assert.equal(saved.name, 'Pool day');
    assert.deepEqual(saved.lanes.map(l => l.name), ['Warm-up', 'Match music', 'Team change', 'Start/stop signal', 'Medals']);
    // A file from elsewhere with an unsafe icon: refused, with the reason, and nothing changes.
    const bad = { ...saved, lanes: [{ lane: '1-20', name: 'Break music', icon: '<svg onload=alert(1)>' }] };
    await page.setInputFiles('#gtfile', { name: 'bad.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(bad)) });
    await page.waitForSelector('#gtprev .prev.bad');
    assert.match(await page.textContent('#gtprev'), /lane 1-20 \("Break music"\): "icon" must be a built-in icon/);
    await page.click('[data-gtcancel]');
    await hook('/fake/nolanes?back=1');
    await hook('/fake/follow?game=1195846');   // the game of the checks after this one
    await page.click('#nav-game');
    await page.waitForSelector('[data-key="pad:1-60"]');
  });

  // ---------- #60: a channel's standby output ----------
  let lane = null;   // the pad playing through the loss
  const mutes = async () => (await log()).ran.filter(c => / OUTPUT \d+ MUTE /.test(c));
  const sound = () => page.evaluate(() => { const b = document.getElementById('sound'); return b.hidden ? '' : b.className + ': ' + b.innerText; });
  await check('RW-25 the Scarlett is lost while a song plays: the standby is offered, and taking it unmutes it', async () => {
    await page.click('#nav-game');
    lane = await page.getAttribute('#pads .pad', 'data-play');
    await hook(`/fake/play?lane=${lane}&clip=goals/glory-days&at=30000`);
    await page.waitForSelector(`[data-play="${lane}"].playing`);
    const before = (await log()).ran.length;
    await hook('/fake/output?output=1&state=lost&error=The+sound+output+stopped');
    await page.waitForSelector('#sound [data-standby="switch"]');
    assert.match(await sound(), /sound: Sound lost on Scarlett 2i2 USB — switch to System default \(Built-in Audio\)\?\s*Switch to standby$/);
    assert.doesNotMatch(await sound(), /channel|MIXER|OUTPUT|layer|\b[12]-\d0\b/i, 'RW-01');
    assert.equal(await page.textContent('#soundstate'), 'Lost');
    assert.deepEqual(await mutes(), [], 'Ask (the default): nothing sent before the press');
    await shot('standby-lost');
    await page.click('#sound [data-standby="switch"]');
    await page.waitForFunction(() => document.getElementById('sound').classList.contains('standby'));
    assert.deepEqual(await mutes(), ['MIXER 1 OUTPUT 2 MUTE OFF', 'MIXER 1 OUTPUT 1 MUTE ON', 'MIXER 2 OUTPUT 2 MUTE OFF', 'MIXER 2 OUTPUT 1 MUTE ON'], 'the standby is unmuted before the lost one is muted');
    assert.match(await sound(), /Sound on standby: System default \(Built-in Audio\) \(Scarlett 2i2 USB lost\)/);
    assert.equal(await page.textContent('#soundstate'), 'Standby');
    // The song goes on from where it was: nothing was started, stopped or moved.
    assert.deepEqual((await log()).ran.slice(before).filter(c => /^(PLAY|STOP|PAUSE|RESUME|LOADBG|CLEAR|SEEK|CALL)\b/.test(c)), [], 'no song was started, stopped or moved');
    assert.ok(await page.$(`[data-play="${lane}"].playing`), 'still playing');
    await shot('standby-on');
  });

  await check('RW-25 switching back is one button, never done by itself', async () => {
    await hook('/fake/output?output=1&state=ok');
    await page.waitForSelector('#sound [data-standby="back"]');
    assert.match(await sound(), /standby: Sound on standby: System default \(Built-in Audio\)\. Scarlett 2i2 USB is back\.\s*Switch back to Scarlett 2i2 USB/);
    await sleep(800);
    assert.equal((await mutes()).length, 4, 'the Scarlett coming back unmutes nothing');
    await shot('standby-back');
    await page.click('#sound [data-standby="back"]');
    await page.waitForSelector('#sound', { state: 'hidden' });
    assert.deepEqual((await mutes()).slice(4), ['MIXER 1 OUTPUT 1 MUTE OFF', 'MIXER 1 OUTPUT 2 MUTE ON', 'MIXER 2 OUTPUT 1 MUTE OFF', 'MIXER 2 OUTPUT 2 MUTE ON']);
    assert.equal(await page.textContent('#soundstate'), 'Online');
  });

  await check('RW-25 Setup › Look "Switch at once" unmutes the standby without asking', async () => {
    await page.click('#nav-setup');
    await page.click('#subnav [data-page="screen"]');
    assert.equal(await page.getAttribute('#standbyset .on', 'data-standby'), 'ask', 'Ask is the default');
    await shot('standby-setting');
    await page.click('#standbyset [data-standby="auto"]');
    assert.equal(await page.evaluate(() => localStorage.getItem('rinkdj.standby')), 'auto');
    await page.click('#nav-game');
    await hook('/fake/output?output=1&state=lost&error=unplugged');
    await page.waitForFunction(() => document.getElementById('sound').classList.contains('standby'));
    await page.waitForFunction(() => /switched to System default/.test(document.getElementById('toast').textContent));
    const sent = (await mutes()).slice(8);
    // The channels' OUTPUT events come one by one, so the channels may switch in either order; each unmutes first.
    assert.deepEqual([...sent].sort(), ['MIXER 1 OUTPUT 1 MUTE ON', 'MIXER 1 OUTPUT 2 MUTE OFF', 'MIXER 2 OUTPUT 1 MUTE ON', 'MIXER 2 OUTPUT 2 MUTE OFF']);
    for (const c of [1, 2]) assert.ok(sent.indexOf(`MIXER ${c} OUTPUT 2 MUTE OFF`) < sent.indexOf(`MIXER ${c} OUTPUT 1 MUTE ON`), 'the standby is unmuted first');
    // Back is still the operator's, even with "Switch at once".
    await hook('/fake/output?output=1&state=ok');
    await page.waitForSelector('#sound [data-standby="back"]');
    await sleep(800);
    assert.equal((await mutes()).length, 12, 'nothing switches back by itself');
    await page.click('#sound [data-standby="back"]');
    await page.waitForSelector('#sound', { state: 'hidden' });
    // Kept over a reload.
    await page.reload(); await page.waitForSelector('#conn.ok');
    assert.equal(await page.evaluate(() => localStorage.getItem('rinkdj.standby')), 'auto');
    await page.click('#nav-setup'); await page.click('#subnav [data-page="screen"]');
    assert.equal(await page.getAttribute('#standbyset .on', 'data-standby'), 'auto');
    await page.click('#standbyset [data-standby="ask"]');
    await page.click('#nav-game');
  });

  await check('RW-25 a standby that is missing or lost is not offered; with no standby the usual lost banner shows', async () => {
    for (const st of ['missing', 'lost']) {
      await hook(`/fake/output?output=2&state=${st}`);
      await hook('/fake/output?output=1&state=lost&error=unplugged');
      await page.waitForFunction(() => /No sound in the arena/.test(document.getElementById('sound').textContent));
      assert.ok(!(await page.$('#sound [data-standby]')), `a ${st} standby: no button`);
      assert.match(await sound(), /sound: No sound in the arena\. Check the cable to Scarlett 2i2 USB\.\s*Look/);
      assert.match(await page.getAttribute('#sound span', 'title'), /unplugged/, 'the computer\'s own words, for who asks');
      await hook('/fake/output?state=ok');
      await page.waitForSelector('#sound', { state: 'hidden' });
    }
    await hook('/fake/output?count=1');
    await hook('/fake/output?state=lost&error=unplugged');
    await page.waitForFunction(() => /Check the cable to Scarlett 2i2 USB/.test(document.getElementById('sound').textContent));
    assert.ok(!(await page.$('#sound [data-standby]')), 'no standby: no button');
    await shot('standby-none');
    const was = page.viewportSize();
    for (const [w, h] of [[390, 844], [1024, 768]]) {
      await page.setViewportSize({ width: w, height: h }); await sleep(150);
      const b = await page.evaluate(() => { const r = document.getElementById('sound').getBoundingClientRect(), k = document.querySelector('#sound [data-look]').getBoundingClientRect(); return { left: r.left, right: innerWidth - r.right, key: Math.min(k.width, k.height), out: k.right - r.right }; });
      assert.ok(b.left >= 0 && b.right >= 0 && b.key >= 36 && b.out <= 0, `${w}: ${JSON.stringify(b)}`);
      await shot(`no-sound-${w}`);
    }
    await page.setViewportSize(was);
    // one message, and the check one tap away (#915)
    assert.ok(await page.isHidden('#ready'), 'the line of the check does not say it too');
    await page.click('#sound [data-look]'); await page.click('#checkclose');
    assert.ok(await page.evaluate(() => document.activeElement.matches('#sound [data-look]')), 'the check closed again, a keyboard is where it was');
    await page.click('#sound [data-look]');
    await page.waitForSelector('#check', { state: 'visible' });
    await page.waitForSelector('#sound [data-look]', { state: 'detached' });   // not offered where it leads
    await page.click('#checkclose');
    await page.waitForSelector('#sound [data-look]');
    await hook('/fake/output?count=2');
    await page.waitForSelector('#sound', { state: 'hidden' });
    assert.equal((await mutes()).length, 16, 'nothing was sent');
    await page.click(`[data-play="${lane}"]`);   // stop the song again
    await page.waitForSelector(`[data-play="${lane}"]:not(.playing)`);
    // the banner that offers the standby has no way to the check: its line is there
    await hook('/fake/output?output=1&state=lost&error=unplugged');
    await page.waitForSelector('#sound [data-standby="switch"]');
    await page.waitForSelector('#ready', { state: 'visible' });
    await hook('/fake/output?output=1&state=ok');
    await page.waitForSelector('#sound', { state: 'hidden' });
  });

  await check('RW-37 a stopped song keeps its cover and PLAYING until it has faded out', async () => {
    await hook('/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1');
    await page.waitForSelector('[data-play="1-60"].playing');
    const song = await page.textContent('[data-play="1-60"] .tr');
    await page.evaluate(() => document.querySelector('[data-play="1-60"]').click());
    await page.waitForSelector('[data-play="1-60"].playing:not([data-st="playing"])', { timeout: 700 });
    assert.equal(await page.textContent('[data-play="1-60"] .tr'), song);
    assert.equal(await page.textContent('[data-play="1-60"] .st'), 'PLAYING');
    await page.waitForSelector('[data-play="1-60"]:not(.playing)', { timeout: 3000 });
    // Stop now while it fades: it is silent, and says so at once (#280)
    await hook('/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1');
    await page.waitForSelector('[data-play="1-60"].playing');
    await page.click('#stop');
    await page.waitForSelector('[data-play="1-60"].playing:not([data-st="playing"])', { timeout: 700 });
    await page.click('#stopnow');
    await page.waitForSelector('[data-play="1-60"]:not(.playing)', { timeout: 400 });
  });

  await check('RW-01 the play screen shows no lane addresses, channels or OVCP terms', async () => {
    const text = await page.evaluate(() => document.querySelector('.play').innerText + document.getElementById('dock').innerText);
    assert.doesNotMatch(text, /\b[12]-\d0\b|channel|layer|LOADBG|QUEUE|MATCH /i);
  });
  await check('RW-38 the screen is in the browser\'s language, or the one chosen in the corner menu', async () => {
    const words = JSON.parse(fs.readFileSync(new URL('../lang/web.sv.json', import.meta.url), 'utf8')), engine = JSON.parse(fs.readFileSync(new URL('../lang/engine.sv.json', import.meta.url), 'utf8'));
    const c2 = await browser.newContext({ viewport: { width: 1440, height: 900 }, timezoneId: TZ, locale: 'sv-SE' });
    const sv = await c2.newPage();
    sv.on('pageerror', e => { console.error('page error', e); process.exitCode = 1; });
    await sv.goto(BASE + '/');
    await sv.waitForSelector('#conn.ok');
    const said = q => sv.evaluate(q => document.querySelector(q).textContent, q);
    assert.equal(await said('#conn'), words.Connected);
    assert.equal(await said('#stop b'), words['Fade out']);
    assert.match(await said('#ann'), new RegExp(words.Announce));
    assert.equal(await sv.evaluate(() => document.documentElement.lang), 'sv');
    if (SHOTS) await sv.screenshot({ path: path.join(SHOTS, 'swedish.png') });
    // a warning by its ID; one this screen does not know in the engine's words
    await hook('/fake/warn?say=Horn+has+stopped&id=lane.none_playable&values=' + encodeURIComponent('{"lane":"Horn"}'));
    await sv.waitForSelector('#warning:not([hidden])');
    assert.equal(await said('#warning'), engine['lane.none_playable'].replace('{lane}', 'Horn'));
    await hook('/fake/warn?say=Something+new&id=from.tomorrow');
    await sv.waitForFunction(() => document.getElementById('warning').textContent === 'Something new');
    await sv.click('#warning');
    await sv.click('#nav-setup');
    for (const p of ['gametype', 'game', 'ovr', 'presets', 'screen']) {
      await sv.click(`#subnav [data-page="${p}"]`);
      if (SHOTS) { await sleep(150); await sv.screenshot({ path: path.join(SHOTS, `swedish-${p}.png`) }); }
    }
    await sv.click('#menubtn');
    if (SHOTS) await sv.screenshot({ path: path.join(SHOTS, 'swedish-menu.png') });
    // a drop-down (#434): the device's own first, and then each in its own name
    assert.deepEqual(await sv.evaluate(() => [...document.querySelectorAll('#langs option')].map(o => o.textContent)), ['Som enheten (Svenska)', 'English', 'Svenska']);
    await sv.selectOption('#langs', 'en');
    await sv.waitForFunction(() => document.getElementById('conn') && document.getElementById('conn').textContent === 'Connected');
    await sv.reload();
    await sv.waitForSelector('#conn.ok');
    assert.equal(await said('#conn'), 'Connected', 'the choice is kept');
    await sv.click('#menubtn');
    assert.equal(await sv.inputValue('#langs'), 'en');
    await sv.selectOption('#langs', '');
    await sv.waitForFunction(w => document.getElementById('conn') && document.getElementById('conn').textContent === w, words.Connected);
    await c2.close();
  });

  await check('RW-40 the network blinks while the page loads: what did not come is asked for again (#382)', async () => {
    const c3 = await browser.newContext({ viewport: { width: 1440, height: 900 }, timezoneId: TZ, locale: 'sv-SE' });
    const p = await c3.newPage(), lost = {};
    p.on('pageerror', e => { console.error('page error', e); process.exitCode = 1; });
    const blink = ['names.js', 'health.js', 'sound.js', 'more.js', 'free.js', 'asking.js', 'app.js', 'style.css', 'lang/web.sv.json', 'lang/engine.sv.json'];
    for (const f of blink) await p.route('**/' + f, r => { lost[f] = (lost[f] || 0) + 1; return lost[f] <= 2 ? r.abort('internetdisconnected') : r.continue(); });
    await p.goto(BASE + '/');
    await p.waitForSelector('#conn.ok', { timeout: 30000 });   // the scripts come one after the other, and each is away for 2 s
    assert.equal(await p.textContent('#conn'), JSON.parse(fs.readFileSync(new URL('../lang/web.sv.json', import.meta.url), 'utf8')).Connected, 'in the language of the screen');
    await p.waitForFunction(() => [...document.styleSheets].some(s => { try { return /style\.css/.test(s.href) && s.cssRules.length > 10; } catch { return false; } }));   // one that failed cannot be read
    assert.deepEqual(blink.map(f => lost[f]), blink.map(() => 3));
    await c3.close();
  });

  await check('RW-42 an alert counts down over the wave, is closed here alone, and goes by itself (#414)', async () => {
    const c5 = await browser.newContext({ viewport: { width: 390, height: 844 }, timezoneId: TZ, locale: 'sv-SE' });
    const p = await c5.newPage();
    p.on('pageerror', e => { console.error('page error', e); process.exitCode = 1; });
    await p.goto(BASE + '/');
    await p.waitForSelector('#conn.ok');
    assert.equal(await p.isVisible('#alerts'), false);
    await hook('/fake/alert?id=a&left=60000&text=' + encodeURIComponent('1 minute left of the 2nd period: announce it') + '&sv=' + encodeURIComponent('1 minut kvar av period 2: säg till'));
    await p.waitForSelector('#alerts button');
    assert.equal(await p.textContent('#alerts span'), '1 minut kvar av period 2: säg till', 'in the language of the screen');
    assert.match(await p.textContent('#alerts i'), /^(1:00|0:59)$/);
    await p.waitForFunction(() => document.querySelector('#alerts i').textContent === '0:58');
    const at = await p.locator('#alerts').boundingBox(), pads = await p.locator('#pads').boundingBox();
    assert.ok(at.y + at.height <= pads.y, 'it covers no shortcut');
    if (SHOTS) await p.screenshot({ path: path.join(SHOTS, 'alert-phone.png') });
    await page.waitForSelector('#alerts button');
    await shot('alert');
    await p.click('#alerts button');
    await p.waitForSelector('#alerts', { state: 'hidden' });
    assert.ok(await page.isVisible('#alerts button'), 'the other screen still has it');
    await hook('/fake/alert?id=a&over=1');
    await page.waitForSelector('#alerts', { state: 'hidden' });
    await hook('/fake/alert?id=b&text=Hello&left=1200');
    await page.waitForSelector('#alerts button');
    await page.waitForSelector('#alerts', { state: 'hidden' });
    await hook('/fake/alert?id=b&over=1');
    await c5.close();
  });

  await check('RW-66 a preset says what In-game shows: no score and no clock at a party, or one of them (#920)', async () => {
    await hook('/fake/check'); await hook('/fake/ovr?on=true'); await hook('/fake/ovr?connected=true');
    for (const [name, o] of [['wide', { viewport: { width: 1024, height: 768 } }], ['phone', { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, locale: 'sv-SE' }]]) {
      const c = await browser.newContext({ timezoneId: TZ, ...o }), p = await c.newPage();
      p.on('pageerror', e => { console.error('page error', e); process.exitCode = 1; });
      await hook('/fake/show');
      await p.goto(BASE + '/'); await p.waitForSelector('#conn.ok'); await p.waitForSelector('#ready.ok'); await p.waitForSelector('#dock .strip');
      const sees = () => p.evaluate(() => ({ teams: document.querySelectorAll('#score .t').length, clock: /\d:\d\d|––/.test(document.querySelector('#score')?.textContent || ''), sheet: !document.getElementById('dock').hidden }));
      assert.deepEqual(await sees(), { teams: 2, clock: true, sheet: true }, name);
      await p.click('#score'); await p.waitForSelector('#scoreedit:not([hidden])');
      await hook('/fake/show?score=off&clock=off');
      await p.waitForSelector('#dock', { state: 'hidden' });
      assert.deepEqual(await sees(), { teams: 0, clock: false, sheet: false }, name);
      assert.equal(await p.isHidden('#scoreedit'), true, 'the editor goes with it');
      await p.waitForFunction(w => document.querySelector('#ready b').textContent === w, name === 'wide' ? 'Ready' : 'Redo');
      if (SHOTS) { await p.screenshot({ path: path.join(SHOTS, `show-none-${name}.png`) }); await p.evaluate(() => document.body.classList.add('light')); await p.screenshot({ path: path.join(SHOTS, `show-none-${name}-light.png`) }); }
      // it is so from the start too, and a press where the score was does nothing
      await p.reload(); await p.waitForSelector('#conn.ok'); await p.waitForSelector('#ready.ok');
      assert.deepEqual(await sees(), { teams: 0, clock: false, sheet: false }, name);
      await p.$eval('#score', e => getComputedStyle(e).pointerEvents).then(v => assert.equal(v, 'none'));
      await hook('/fake/check?songs=silent');
      await p.waitForSelector('#ready.bad');
      assert.equal(await p.textContent('#ready b'), name === 'wide' ? '1 thing to look at' : '1 sak att titta på');
      await hook('/fake/check');
      // the clock alone: its editor has no score, and the site's other score is not said
      await hook('/fake/show'); await hook('/fake/score?home=8&away=8');
      await p.waitForSelector('#score .rec');
      await hook('/fake/show?score=off');
      await p.waitForSelector('#score .t', { state: 'detached' });
      assert.equal(await p.locator('#score .rec').count(), 0);
      await hook('/fake/ovr?report=true');
      assert.deepEqual(await sees(), { teams: 0, clock: true, sheet: false }, name);
      await p.click('#score'); await p.waitForSelector('#clocktime');
      assert.equal(await p.locator('#scoreedit .er').count(), 0);
      if (SHOTS) await p.screenshot({ path: path.join(SHOTS, `show-clock-${name}.png`) });
      // the score alone
      await hook('/fake/show?clock=off');
      await p.waitForSelector('#scoreedit .er');
      assert.deepEqual(await sees(), { teams: 2, clock: false, sheet: true }, name);
      assert.equal(await p.locator('#clocktime').count(), 0);
      if (SHOTS) await p.screenshot({ path: path.join(SHOTS, `show-score-${name}.png`) });
      await c.close();
    }
    await hook('/fake/show');
  });

  await check('RW-47 the check before a game: its line on In-game, its page, and what follows by itself (#401)', async () => {
    await hook('/fake/check');
    const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, timezoneId: TZ, hasTouch: true, isMobile: true, locale: 'sv-SE' });
    const wide = await browser.newContext({ viewport: { width: 1440, height: 900 }, timezoneId: TZ });
    const p = await phone.newPage(), w = await wide.newPage();
    for (const q of [p, w]) { q.on('pageerror', e => { console.error('page error', e); process.exitCode = 1; }); await q.goto(BASE + '/'); await q.waitForSelector('#conn.ok'); }
    const pic = async (q, n) => { if (SHOTS) { await sleep(150); await q.screenshot({ path: path.join(SHOTS, n + '.png') }); } };
    await w.waitForSelector('#ready.ok');
    assert.match(await w.textContent('#ready'), /^Ready for the game/);
    assert.match(await p.textContent('#ready'), /^Redo för matchen/);
    await pic(w, 'check-ready'); await pic(p, 'check-ready-phone');
    const pads = await w.locator('#pads').boundingBox(), line = await w.locator('#ready').boundingBox();
    assert.ok(line.y + line.height <= pads.y && line.height >= 44, 'it covers no shortcut, and a finger finds it');
    // something is wrong: nobody presses anything
    await hook('/fake/check?songs=silent&spotify=out');
    await w.waitForSelector('#ready.bad');
    assert.equal(await w.textContent('#ready b'), 'Before the game: 2 things to look at');
    assert.equal(await w.textContent('#ready small'), 'Songs · Spotify');
    assert.deepEqual(await w.locator('#pads').boundingBox(), pads, 'no shortcut moved');
    assert.equal(await p.textContent('#ready b'), '2 saker att titta på');
    assert.equal(await p.textContent('#ready u'), 'Titta');
    assert.ok(await p.$eval('#ready b', b => b.scrollWidth <= b.clientWidth), 'nothing is cut off');
    await pic(w, 'check-look'); await pic(p, 'check-look-phone');
    await w.click('#ready'); await p.tap('#ready');
    assert.deepEqual(await w.$$eval('#checkbody li.look', l => l.map(e => e.dataset.check)), ['songs', 'spotify'], 'the worst first');
    assert.ok((await w.$$eval('#checkbody li.fine', l => l.map(e => e.dataset.check))).includes('engine'));
    assert.match(await p.textContent('#checkbody .head'), /^2 saker att titta på/);
    assert.doesNotMatch(await p.textContent('#checkbody'), /undefined|\{/);
    await pic(w, 'check-page'); await pic(p, 'check-page-phone');
    const small = await p.$$eval('#check button', l => l.map(e => e.getBoundingClientRect().height).filter(h => h < 44));
    assert.deepEqual(small, []);
    const asked = async () => (await log()).received.filter(r => r.cmd === 'CHECK').length, before = await asked();
    await w.click('#checkagain');
    await w.waitForFunction(() => document.querySelector('#checkbody .head'));
    await sleep(200);
    assert.equal(await asked(), before + 1);
    // music starts: the line goes, and the bar is not covered, on the phone either
    await hook('/fake/play?lane=1-60&at=1000');
    await p.waitForFunction(() => !document.getElementById('now').classList.contains('quiet'));
    await w.waitForSelector('#ready', { state: 'hidden' });   // each page hears of it in its own time
    const over = await p.evaluate(() => { const r = document.getElementById('stop').getBoundingClientRect(); return !!document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2).closest('#stop'); });
    assert.ok(over, 'Fade out can be pressed with the page open');
    await pic(p, 'check-music-phone');
    await w.keyboard.press('Escape');
    assert.equal(await w.isVisible('#check'), false);
    await w.click('#stopnow');
    await w.waitForSelector('#ready.bad');
    await hook('/fake/check');
    await w.waitForSelector('#ready.ok');
    // without the engine nothing is guessed, and it is looked at again by itself
    await p.waitForFunction(() => document.querySelector('#checkbody .head.ok'));
    await p.evaluate(() => document.body.classList.add('light'));
    await pic(p, 'check-page-light-phone');
    await hook('/fake/drop?ms=1500');
    await p.waitForFunction(() => document.querySelector('#checkbody .head.bad b')?.textContent === 'OV DJ Engine svarar inte');
    assert.deepEqual(await p.$$eval('#checkbody li', l => [...new Set(l.map(e => e.className.trim()))]), ['fine unknown']);
    assert.ok(await p.isDisabled('#checkagain'));
    await pic(p, 'check-gone-phone');
    await p.waitForFunction(() => document.querySelector('#checkbody .head.ok'));
    await w.waitForSelector('#ready.ok');
    // RW-60 closed with its ×, on this device alone, until there is something new to look at or another game (#823)
    const shut = w.locator('#readyshut'), size = await shut.boundingBox(), gone = () => w.waitForSelector('#ready', { state: 'hidden' });
    assert.ok(size.width >= 44 && size.height >= 44, 'a finger finds it');
    assert.equal(await p.getAttribute('#readyshut', 'aria-label'), 'Stäng');
    const still = await w.locator('#pads').boundingBox();
    await shut.click(); await gone();
    assert.deepEqual(await w.locator('#pads').boundingBox(), still, 'no shortcut moved');
    assert.equal(await w.isVisible('#check'), false, 'it does not open the page');
    await pic(w, 'check-closed');
    await hook('/fake/check'); await sleep(900); await gone();   // looked at again, and nothing is new
    await hook('/fake/check?spotify=out'); await w.waitForSelector('#ready.warn');
    await shut.click(); await gone();
    await hook('/fake/check?spotify=out'); await sleep(900); await gone();
    await hook('/fake/check?spotify=out&songs=missing'); await w.waitForSelector('#ready.warn');
    await shut.click(); await gone();
    await hook('/fake/check?songs=empty'); await w.waitForSelector('#ready.warn');   // shortcuts without a song are named (#906)
    await w.click('#readylook');
    await w.waitForFunction(() => document.querySelector('[data-check="songs"]')?.textContent.includes('2 shortcuts have no song: Away goal, Penalty.'));
    await pic(w, 'check-empty');
    await w.click('#checkclose');
    await shut.click(); await gone();
    await hook('/fake/check'); await sleep(900); await gone();
    await w.evaluate(() => new Promise((ok, no) => { const s = new WebSocket(location.origin.replace('http', 'ws') + '/ovcp'); s.onerror = no; s.onopen = () => { s.send('REQ x1 HELLO 0.1 other\r\n'); s.send('REQ x2 SESSION RESTART\r\n'); setTimeout(() => { s.close(); ok(); }, 300); }; }));
    await w.waitForSelector('#ready.ok');   // a new game
    // the game goes on
    await hook('/fake/clock?period=1&clock=00:10');
    await w.waitForSelector('#ready', { state: 'hidden' });
    await phone.close(); await wide.close();
  });

  await check('RW-40 a press on + just as the score editor closes does nothing (#371)', async () => {
    const c4 = await browser.newContext({ viewport: { width: 1440, height: 900 }, timezoneId: TZ });
    const p = await c4.newPage(), errors = [];
    p.on('pageerror', e => errors.push(String(e)));
    await p.goto(BASE + '/');
    await p.waitForSelector('#conn.ok');
    await p.click('#score');
    await p.waitForSelector('#scoreedit .pm');
    const sent = async () => (await log()).received.filter(r => r.cmd.startsWith('MATCH SET')).length, before = await sent();
    await p.evaluate(() => { const plus = document.querySelector('[data-edit="home:1"]'); document.querySelector('#score').click(); plus.click(); });
    await sleep(200);
    assert.deepEqual([errors, await sent()], [[], before]);
    await c4.close();
  });

  await check('RW-51 who scored? the player is chosen in time, or it is the team\'s song (#688)', async () => {
    const wide = await browser.newContext({ viewport: { width: 1440, height: 900 }, timezoneId: TZ });
    const small = await browser.newContext({ viewport: { width: 390, height: 844 }, timezoneId: TZ, hasTouch: true, isMobile: true, locale: 'sv-SE' });
    const w = await wide.newPage(), p = await small.newPage(), errors = [];
    for (const x of [w, p]) { x.on('pageerror', e => errors.push(String(e))); await x.goto(BASE + '/'); await x.waitForSelector('#conn.ok'); }
    const pic = async (x, n) => { if (SHOTS) await x.screenshot({ path: path.join(SHOTS, n + '.png') }); };
    const plays = async () => (await log()).ran.map(r => r.cmd || r).filter(c => c.startsWith('PLAY 1-60'));
    const heard = async clip => { await w.waitForSelector('[data-play="1-60"].playing'); assert.equal((await plays()).at(-1), clip); await w.click('#stopnow'); for (const x of [w, p]) await x.waitForSelector('[data-play="1-60"][data-st="cued"]'); };
    if (await w.$('[data-play="1-60"].playing')) await w.click('#stopnow');
    await hook('/fake/ovr?on=false');
    await hook('/fake/goalsongs?home=17,1,9,24&choose=2');
    await w.waitForSelector('[data-play="1-60"][data-st="cued"]');
    await sleep(300);
    const before = (await plays()).length;
    // a number, and nothing is heard before it
    await w.click('[data-play="1-60"]');
    await w.waitForSelector('#who:not([hidden])');
    assert.equal(await w.textContent('#whohead'), 'Home goal: who scored?');
    assert.deepEqual(await w.$$eval('#whoall b', l => l.map(b => b.textContent)), ['1', '9', '17', '24']);
    await sleep(1200);
    assert.equal((await plays()).length, before);
    assert.ok(await w.isVisible('#who'), 'a second is too little');
    const free = await w.evaluate(() => ['ann', 'now'].map(id => document.getElementById(id).getBoundingClientRect()).every(r => { const c = document.getElementById('who').getBoundingClientRect(); return c.right <= r.left || c.left >= r.right || c.bottom <= r.top || c.top >= r.bottom; }));
    assert.ok(free, 'Announce and the bar are not covered');
    await pic(w, 'who-scored');
    await w.evaluate(() => document.body.classList.add('light')); await pic(w, 'who-scored-light'); await w.evaluate(() => document.body.classList.remove('light'));
    await w.click('[data-who="17"]');
    assert.ok(await w.isHidden('#who'));
    await heard('PLAY 1-60 sfx/air-horn ONCE');
    // typed: 1 waits for a 7, and Enter is the 1
    await w.click('[data-play="1-60"]');
    await w.keyboard.press('1');
    assert.ok(await w.isVisible('#who'));
    await w.keyboard.press('Enter');
    await heard('PLAY 1-60 goals/unstoppable ONCE');
    // a key held down is one press (#885): Enter on the shortcut asks and does not answer, and a 1 is not 11
    const held = async key => { for (let i = 0; i < 6; i++) { await w.keyboard.down(key); await sleep(40); } await w.keyboard.up(key); };
    await hook('/fake/goalsongs?home=17,11,1&choose=2');
    await sleep(300);
    const quiet = (await plays()).length;
    await w.focus('[data-play="1-60"]');
    await held('Enter');
    assert.ok(await w.isVisible('#who'), 'Enter held down opens it, and does not answer');
    await held('1');
    assert.ok(await w.isVisible('#who'), 'a 1 held down waits for a 7 or a 1');
    await w.keyboard.press('Escape');
    assert.ok(await w.isHidden('#who'));
    assert.equal((await plays()).length, quiet);
    await hook('/fake/goalsongs?home=17,1,9,24&choose=2');
    await sleep(300);
    // Enter alone, the button, or a second press: the team's at once; and nobody in time
    for (const how of [() => w.keyboard.press('Enter'), () => w.click('#whoteam'), () => w.dispatchEvent('[data-play="1-60"]', 'click'), () => sleep(2100)]) {
      await w.click('[data-play="1-60"]');
      await w.waitForSelector('#who:not([hidden])');
      await how();
      await heard('PLAY 1-60');
    }
    // a double-click, wherever on the shortcut: the card has come under it, and it is the team's all the same (#695)
    const pad = await (await w.$('[data-play="1-60"]')).boundingBox();
    for (const x of [.1, .5, .9]) for (const y of [.1, .5, .9]) {
      await hook('/fake/goalsongs?home=17,1,9,24&choose=2');
      await w.waitForSelector('[data-play="1-60"][data-st="cued"]');
      const n = (await plays()).length;
      for (const wait of [150, 0]) { await w.mouse.click(pad.x + pad.width * x, pad.y + pad.height * y); await sleep(wait); }
      assert.ok(await w.isHidden('#who'), `${x} ${y}`);
      await heard('PLAY 1-60');
      assert.equal((await plays()).length, n + 1);
    }
    // Esc, or a stop: nothing
    const n = (await plays()).length;
    await w.click('[data-play="1-60"]'); await w.keyboard.press('Escape');
    assert.ok(await w.isHidden('#who'));
    await w.click('[data-play="1-60"]'); await w.dispatchEvent('[data-play^="2-"][data-st="cued"]', 'click');   // it may lie under the question
    assert.ok(await w.isHidden('#who'));
    await w.waitForSelector('[data-play^="2-"].playing'); await w.click('#stopnow');
    await sleep(2300);
    assert.equal((await plays()).length, n);
    // a phone, in Swedish: fingers find it, and Announce and the bar stay free
    await hook('/fake/goalsongs?home=17,1,9,24');
    await sleep(300);
    await p.tap('[data-play="1-60"]');
    await p.waitForSelector('#who:not([hidden])');
    assert.match(await p.textContent('#whohead'), /vem gjorde målet\?$/);
    await pic(p, 'who-scored-phone');
    const box = await p.evaluate(() => { const c = document.getElementById('who').getBoundingClientRect(), a = document.getElementById('ann').getBoundingClientRect();
      return { in: c.left >= 0 && c.right <= innerWidth && c.bottom <= innerHeight, ann: !a.height || c.right <= a.left || c.left >= a.right || c.bottom <= a.top || c.top >= a.bottom, low: [...document.querySelectorAll('#who button')].filter(b => b.getBoundingClientRect().height < 44).length }; });
    assert.deepEqual(box, { in: true, ann: true, low: 0 });
    await p.tap('[data-who="24"]');
    await heard('PLAY 1-60 goals/unstoppable ONCE');
    // a song that is gone: the team's
    await hook('/fake/goalsongs?home=17&gone=1');
    await sleep(300);
    await w.click('[data-play="1-60"]'); await w.click('[data-who="17"]');
    await heard('PLAY 1-60');
    // a site that tells who scored: no question
    await hook('/fake/ovr?on=true'); await hook('/fake/ovr?connected=true');
    await sleep(300);
    await w.click('[data-play="1-60"]');
    assert.ok(await w.isHidden('#who'));
    await heard('PLAY 1-60');
    await hook('/fake/goalsongs');
    assert.deepEqual(errors, []);
    await small.close(); await wide.close();
  });

  await check('RW-65 Queue: a playlist\'s link lists its songs, and all of them go on a shortcut in one go (#922)', async () => {
    const LINK = n => `https://open.spotify.com/playlist/7abcdefghijklmnopqr${String(n).padStart(3, '0')}?si=1`;
    await hook('/fake/spotify?state=ready&user=Robin');
    for (const [name, o] of [['tablet', { viewport: { width: 1024, height: 768 } }], ['phone', { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, locale: 'sv-SE' }]]) {
      const sv = name === 'phone', c = await browser.newContext({ timezoneId: TZ, ...o }), g = await c.newPage(), errors = [];
      g.on('pageerror', e => errors.push(String(e)));
      const library = () => sv ? g.click('#plantabs [data-tab=songs]') : null, says = t => g.waitForFunction(t => document.querySelector('#plansongs').textContent.includes(t), t);
      await g.goto(BASE + '/'); await g.waitForSelector('#conn.ok'); await g.click('#nav-plan'); await g.waitForSelector('#planlanes .pl-lane'); await library();
      const before = await g.$$eval('[data-lane="1-40"] [data-mix]', f => f.length), sent = async () => (await log()).ran.filter(x => /^LOADBG 1-40 spotify:track:7abc/.test(x));
      const was = (await sent()).length;
      await g.fill('#planfilter', LINK(55));
      await g.waitForSelector('.pl-all');
      assert.equal(await g.textContent('.pl-all b'), sv ? 'Alla 55 låtar' : 'All 55 songs');
      assert.ok((await (await g.$('.pl-all')).boundingBox()).height >= 72);
      await g.click('.pl-all'); await g.waitForSelector('[data-putin="1-40"]');
      assert.equal(await g.textContent('#planbar b'), sv ? 'Alla 55 låtar' : 'All 55 songs');
      if (SHOTS) { await library(); await g.screenshot({ path: path.join(SHOTS, `link-${name}.png`) }); await g.evaluate(() => document.body.classList.add('light')); await g.screenshot({ path: path.join(SHOTS, `link-${name}-light.png`) }); await g.evaluate(() => document.body.classList.remove('light')); if (sv) await g.click('#plantabs [data-tab=lanes]'); }
      await g.click('[data-putin="1-40"]');
      await g.waitForFunction(n => document.querySelectorAll('[data-lane="1-40"] [data-mix]').length === n, before + 55);
      const cmds = (await sent()).slice(was);
      assert.equal(cmds.length, 55);
      assert.ok(cmds.every((x, i) => x.includes(`${String(i).padStart(4, '0')} PLAN `)), 'in the order of the playlist');
      await g.waitForFunction(t => document.body.textContent.includes(t), sv ? 'Alla 55 låtar: ' : 'All 55 songs: now on ');
      // one of them alone
      await library(); await g.click('[data-song]'); await g.waitForSelector('#planbar b'); assert.equal(await g.textContent('#planbar b'), 'Midnight Ferry'); await g.click('[data-unpick]');
      // as many as it takes, and what Spotify does not give
      await library(); await g.fill('#planfilter', LINK(200)); await says(sv ? 'De första 200 låtarna' : 'The first 200 songs');
      await g.fill('#planfilter', 'https://open.spotify.com/playlist/0000efghijklmnopqrstuv'); await says(sv ? 'Spotify ger bara låtarna i dina egna spellistor' : 'Spotify only gives the songs of your own playlists');
      assert.equal(await g.$('.pl-all'), null);
      await g.fill('#planfilter', 'https://example.com/x'); await says(sv ? 'Det är ingen länk' : 'That is no link');
      await hook('/fake/spotify?state=out'); await sleep(100);
      await g.fill('#planfilter', LINK(4)); await says(sv ? 'Logga in på Spotify först' : 'Log in to Spotify first');
      // the same link again: once it is logged in, when it is pasted once more, and with a key pressed right after it
      await hook('/fake/spotify?state=ready&user=Robin'); await g.waitForSelector('.pl-all');
      await g.fill('#planfilter', 'https://open.spotify.com/playlist/0000efghijklmnopqrstuv'); await says(sv ? 'Spotify ger bara' : 'Spotify only gives');
      const looked = async () => (await log()).ran.filter(x => x.startsWith('STREAMING LINK') && x.includes('/0000efgh')).length, times = await looked();
      await g.fill('#planfilter', 'https://open.spotify.com/playlist/0000efghijklmnopqrstuv');
      for (let i = 0; i < 40 && await looked() === times; i++) await sleep(50);
      assert.equal(await looked(), times + 1);
      await g.evaluate(l => { const f = document.getElementById('planfilter'); for (const v of [l, l + ' ']) { f.value = v; f.dispatchEvent(new Event('input', { bubbles: true })); } }, LINK(4));
      await says(sv ? 'Alla 4 låtar' : 'All 4 songs');
      await g.fill('#planfilter', 'organ'); await g.waitForFunction(() => document.querySelectorAll('[data-song]').length === 1);
      await hook('/fake/unlink?lane=1-40');
      assert.deepEqual(errors, []); await c.close();
    }
    await hook('/fake/spotify?none=1');
  });

  await check('RW-58 Queue: a song is put on a shortcut, moved and taken away, by mouse, on a tablet and on a phone (#803)', async () => {
    await hook('/fake/ovr?on=false');
    const errors = [], sent = async () => (await log()).ran.filter(c => /^(LOADBG|MOVE|CLEAR) /.test(c) && / PLAN /.test(c));
    const last = async (n, cmd) => { for (let i = 0; i < 40 && (await sent()).length < n; i++) await sleep(50); const s = await sent(); assert.equal(s.length, n, s.join('\n')); assert.equal(s[n - 1], cmd); };
    const open = async (w, h, touch, lang) => {
      const c = await browser.newContext({ viewport: { width: w, height: h }, hasTouch: touch, isMobile: touch, timezoneId: TZ, locale: lang || 'en-GB' }), g = await c.newPage();
      g.on('pageerror', e => errors.push(String(e)));
      await g.goto(BASE + '/'); await g.waitForSelector('#conn.ok'); await g.waitForSelector('#nav-plan', { state: 'visible' });
      await g.click('#nav-plan'); await g.waitForSelector('#planlanes .pl-lane');
      return g;
    };
    const on = (g, a) => g.$$eval(`[data-lane="${a}"] [data-mix]`, fs => fs.map(f => f.title));
    const has = (g, a, want) => g.waitForFunction(([a, want]) => JSON.stringify([...document.querySelectorAll(`[data-lane="${a}"] [data-mix]`)].map(f => f.title)) === want, [a, JSON.stringify(want)]);
    const mid = async (g, q) => { const b = await (await g.$(q)).boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2, b]; };
    const fits = g => g.evaluate(() => document.documentElement.scrollWidth <= innerWidth && [...document.querySelectorAll('#plan button')].filter(b => b.offsetParent).every(b => b.getBoundingClientRect().height >= 43.5));
    let n = (await sent()).length;

    // the mouse: out of the library, between two shortcuts, and to the bin
    const w = await open(1440, 900, false);
    const drag = async (from, x, y) => { const [a, b] = await mid(w, from); await w.mouse.move(a, b); await w.mouse.down(); await w.mouse.move(a + 20, b + 5, { steps: 3 }); await w.mouse.move(x, y, { steps: 8 }); await sleep(120); };
    const goal = await on(w, '1-60'), penalty = await on(w, '1-40');
    assert.ok(goal.length >= 1);
    await w.fill('#planfilter', 'organ'); await w.waitForFunction(() => document.querySelectorAll('[data-song]').length === 1);
    let [x, y, b] = await mid(w, '[data-lane="1-60"] [data-mix="0"]');
    await drag('[data-song]', b.x + 4, y);
    assert.ok(await w.isVisible('#planmark') && await w.isVisible('#planheld') && await w.isHidden('#planbin'), 'it says where it lands');
    if (SHOTS) await w.screenshot({ path: path.join(SHOTS, 'queue-drag.png') });
    await w.mouse.up();
    await last(++n, 'LOADBG 1-60 pause/organ-loop PLAN 1');
    await has(w, '1-60', ['Organ Loop', ...goal]);
    [x, y, b] = await mid(w, '[data-lane="1-40"] .pl-strip');
    await drag('[data-lane="1-60"] [data-mix="0"]', b.x + b.width - 80, y);
    assert.ok(await w.isVisible('#planbin'));
    await w.mouse.up();
    await last(++n, `MOVE 1-60 PLAN 1 ${penalty.length + 1} TO 1-40`);
    await has(w, '1-40', [...penalty, 'Organ Loop']); await has(w, '1-60', goal);
    const [, , from] = await mid(w, '#planlanes');
    await drag(`[data-lane="1-40"] [data-mix="${penalty.length}"]`, from.x + from.width / 2, from.y + from.height - 40);
    await w.mouse.up();
    await last(++n, `CLEAR 1-40 PLAN ${penalty.length + 1}`);
    await has(w, '1-40', penalty);
    // let go beside everything, or Esc: nothing
    await drag('[data-song]', 700, 20); await w.mouse.up();
    [x, y] = await mid(w, '[data-lane="1-40"] .pl-strip');
    await drag('[data-song]', x, y); await w.keyboard.press('Escape'); await w.mouse.up(); await sleep(200);
    assert.equal((await sent()).length, n);
    await w.fill('#planfilter', '');
    await w.waitForFunction(() => document.querySelectorAll('[data-song]').length > 5);
    // what plays stays where it is, and Stop now is in reach
    await hook('/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1');
    await w.waitForSelector('[data-lane="1-60"] .st-p');
    [x, y] = await mid(w, '[data-lane="1-40"] .pl-strip');
    await drag('[data-lane="1-60"] .st-p', x, y); assert.ok(await w.isHidden('#planheld')); await w.mouse.up(); await sleep(200);
    assert.equal((await sent()).length, n);
    assert.ok(await w.isVisible('#stopnow'));
    if (SHOTS) await w.screenshot({ path: path.join(SHOTS, 'queue-wide.png') });
    await w.click('#stopnow'); await w.waitForSelector('#stopnow', { state: 'hidden' });

    // a tablet: a finger draws a cover sideways out of the library, or rests on one of a shortcut; a quick one scrolls
    const t = await open(1024, 768, true), cdp = await t.context().newCDPSession(t);
    const finger = (type, x, y) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y }] });
    const slide = async (from, x, y, rest) => { const [a, b] = await mid(t, from); await finger('touchStart', a, b); if (rest) await sleep(rest); for (let i = 1; i <= 10; i++) { await finger('touchMove', a + (x - a) * i / 10, b + (y - b) * i / 10); await sleep(20); } await sleep(120); };
    const pause = await on(t, '1-20'), was = await on(t, '1-50');
    [x, y] = await mid(t, '[data-lane="1-50"] .pl-strip');
    await t.fill('#planfilter', 'organ'); await t.waitForFunction(() => document.querySelectorAll('[data-song]').length === 1);
    { const [a, b] = await mid(t, '[data-song]'); await finger('touchStart', a, b); for (let i = 1; i <= 5; i++) { await finger('touchMove', a + 10 * i, b); await sleep(15); } }
    for (let i = 1; i <= 8; i++) { await finger('touchMove', 100 + (x + 150 - 100) * i / 8, y); await sleep(20); }
    await sleep(120);
    assert.ok(await t.isVisible('#planheld'));
    if (SHOTS) await t.screenshot({ path: path.join(SHOTS, 'queue-tablet-drag.png') });
    await finger('touchEnd');
    await last(++n, `LOADBG 1-50 pause/organ-loop PLAN ${was.length + 1}`);
    await has(t, '1-50', [...was, 'Organ Loop']);
    [x, y] = await mid(t, '[data-lane="1-40"] .pl-strip');
    await slide(`[data-lane="1-50"] [data-mix="${was.length}"]`, x, y); await finger('touchEnd'); await sleep(200);
    assert.equal((await sent()).length, n, 'no rest: it scrolls');
    [x, y, b] = await mid(t, '[data-lane="1-40"] .pl-strip');
    await slide(`[data-lane="1-50"] [data-mix="${was.length}"]`, b.x + b.width - 60, y, 400); await finger('touchEnd');
    await last(++n, `MOVE 1-50 PLAN ${was.length + 1} ${penalty.length + 1} TO 1-40`);
    await has(t, '1-50', was);
    assert.ok(await fits(t));
    assert.deepEqual(await on(t, '1-20'), pause);

    // a phone: a tap on the cover, and one on the shortcut
    const p = await open(390, 844, true);
    const shoot = async f => { if (SHOTS) await p.screenshot({ path: path.join(SHOTS, `queue-phone-${f}.png`) }); };
    await sleep(200); await shoot('lanes');
    assert.ok(await fits(p));
    assert.equal(await p.isVisible('#plansongs'), false);
    await p.tap('#plantabs [data-tab=songs]'); await p.waitForSelector('[data-song="pause/organ-loop"]'); assert.ok(await fits(p));
    await sleep(200); await shoot('songs');
    await p.tap('[data-song="pause/organ-loop"]');
    await p.waitForSelector('[data-putin="1-60"]');
    assert.equal(await p.textContent('[data-putin="1-60"]'), 'Add to Home goal');
    assert.ok(await fits(p)); await shoot('put');
    await p.tap('[data-putin="1-60"]');
    const now = (await on(w, '1-60')).filter(s => s !== 'Organ Loop').length;
    await last(++n, `LOADBG 1-60 pause/organ-loop PLAN ${now + 1}`);
    await p.waitForSelector('[data-lane="1-60"] [title="Organ Loop"]');
    await p.tap('[data-lane="1-60"] [title="Organ Loop"]');
    assert.equal(await p.textContent('[data-putin="1-50"]'), 'Move to Away goal'); await shoot('picked');
    await p.tap('[data-putin="1-50"]');
    await last(++n, `MOVE 1-60 PLAN ${now + 1} ${was.length + 1} TO 1-50`);
    await p.waitForSelector('[data-lane="1-50"] [title="Organ Loop"]');
    await p.tap('[data-lane="1-50"] [title="Organ Loop"]'); await p.tap('[data-take]');
    await last(++n, `CLEAR 1-50 PLAN ${was.length + 1}`);
    await has(p, '1-50', was);

    // RW-61 how a shortcut plays (#822): by itself, in any order, over again, with the commands of the desk, said since a finger sees no tooltip
    const modes = async () => (await log()).ran.filter(c => /^LANE SET /.test(c)), mode = (g, a, f) => g.locator(`[data-lane="${a}"] [data-mode=${f}]`), before = (await modes()).length;
    const lit = (g, a, f, on) => g.waitForFunction(([a, f, on]) => document.querySelector(`[data-lane="${a}"] [data-mode=${f}]`).getAttribute('aria-pressed') === String(on), [a, f, on]);
    assert.deepEqual(await w.$$eval('[data-lane="1-20"] [data-mode]', l => l.map(b => [b.dataset.mode, b.getAttribute('aria-pressed'), b.title])),
      [['auto', 'true', 'Plays on by itself'], ['shuffle', 'false', 'Shuffle: its songs in any order'], ['loop', 'false', 'Repeat: after the last song, the first']]);
    await mode(p, '1-20', 'shuffle').tap(); await lit(p, '1-20', 'shuffle', true); await lit(w, '1-20', 'shuffle', true);
    await p.waitForFunction(() => /Break music: Shuffle is on: its songs come in any order/.test(document.body.textContent));
    await mode(p, '1-20', 'loop').tap(); await lit(p, '1-20', 'loop', true);
    await mode(p, '1-60', 'auto').tap(); await lit(p, '1-60', 'auto', true);
    await sleep(200); await shoot('modes'); assert.ok(await fits(p));
    for (const g of [w, t, p]) assert.deepEqual(await g.$$eval('.pl-modes button', l => l.map(b => b.getBoundingClientRect()).filter(r => r.width < 43.5 || r.height < 43.5).length), 0);
    assert.ok(await w.$$eval('.pl-head', l => l.every(h => h.scrollHeight <= h.clientHeight + 1 && h.scrollWidth <= h.clientWidth + 1)), 'nothing is cut off');
    if (SHOTS) { await w.screenshot({ path: path.join(SHOTS, 'queue-modes.png') }); await t.screenshot({ path: path.join(SHOTS, 'queue-modes-tablet.png') }); }
    await mode(w, '1-20', 'shuffle').click(); await lit(w, '1-20', 'shuffle', false);
    await mode(w, '1-20', 'loop').click(); await lit(w, '1-20', 'loop', false);
    await mode(w, '1-60', 'auto').click(); await lit(w, '1-60', 'auto', false);
    assert.deepEqual((await modes()).slice(before), ['LANE SET 1-20 SHUFFLE ON', 'LANE SET 1-20 LOOP ON', 'LANE SET 1-60 AUTO ON', 'LANE SET 1-20 SHUFFLE OFF', 'LANE SET 1-20 LOOP OFF', 'LANE SET 1-60 AUTO OFF']);
    assert.equal(await w.isVisible('[data-putin]'), false, 'nothing is picked by it');

    // Swedish and light
    const s = await open(1024, 768, true, 'sv-SE');
    assert.equal((await s.textContent('#nav-plan')).trim(), 'Kö');
    await s.evaluate(() => localStorage.setItem('rinkdj.skin', 'light')); await s.reload(); await s.waitForSelector('#conn.ok'); await s.tap('#nav-plan'); await s.waitForSelector('.pl-lane');
    assert.equal(await s.locator('[data-lane="1-20"] [data-mode=shuffle]').getAttribute('title'), 'Blanda: låtarna i valfri ordning');
    if (SHOTS) { await sleep(300); await s.screenshot({ path: path.join(SHOTS, 'queue-modes-light-sv.png') }); }
    await s.tap('[data-song]'); await s.waitForSelector('[data-putin]'); assert.match(await s.textContent('[data-putin]'), /^Lägg till i /);
    await sleep(300); if (SHOTS) await s.screenshot({ path: path.join(SHOTS, 'queue-light-sv.png') });
    // only with full access
    const v = await ctx.newPage();
    await v.addInitScript(() => { const W = WebSocket; window.WebSocket = class extends W { set onmessage(f) { super.onmessage = e => f({ data: typeof e.data === 'string' ? e.data.replace('"access":"full"', '"access":"readonly"').replace('"role":"admin"', '"role":"viewer"') : e.data }); } }; });
    await v.goto(BASE + '/'); await v.waitForSelector('#conn.ok');
    if (await v.evaluate(() => document.body.classList.contains('looks'))) assert.equal(await v.isVisible('#nav-plan'), false);
    else assert.fail('the page was not told that it only looks');
    await v.close();
    assert.deepEqual(errors, []);
    for (const g of [w, t, p, s]) await g.context().close();
  });

  await check('RW-20 a double tap on a shortcut starts its song, and does not stop it again (#902)', async () => {
    const c = await browser.newContext({ viewport: { width: 390, height: 844 }, timezoneId: TZ, hasTouch: true, isMobile: true, locale: 'sv-SE' }), g = await c.newPage(), pad = '[data-key="pad:1-50"]';
    const since = async n => (await log()).ran.slice(n).filter(x => /^(PLAY|STOP) /.test(x));
    await g.goto(BASE + '/'); await g.waitForSelector('#conn.ok'); await g.waitForSelector(pad);
    // the page's own clock, moved by hand: a slow computer takes no double tap for two presses (#980)
    await g.evaluate(() => { window.now = 1e6; performance.now = () => window.now; });
    const later = ms => g.evaluate(ms => { window.now += ms; }, ms);
    for (const gap of [0, 150, 999]) {
      await later(5000);
      await hook('/fake/cue?lane=1-50&clip=goals/unstoppable'); await g.waitForSelector(pad + '.cued');
      const n = (await log()).ran.length;
      await g.tap(pad); await later(gap); await g.tap(pad);
      await g.waitForSelector(pad + '.playing'); await sleep(200);
      assert.deepEqual(await since(n), ['PLAY 1-50'], `${gap} ms`);
      if (gap === 150) { await g.tap('#pz'); await g.waitForSelector(pad + '.suspended'); await g.tap(pad); for (let i = 0; i < 40 && (await since(n)).length < 2; i++) await sleep(50); assert.deepEqual(await since(n), ['PLAY 1-50', 'PLAY 1-50'], 'paused within the second: the next press counts'); }
      // Stop now is never too early, and a second later the shortcut stops it too
      if (gap) await g.tap('#stopnow'); else { await later(1000); await g.tap(pad); }
      await g.waitForSelector(pad + ':not(.playing)');
      assert.equal((await since(n)).at(-1), gap ? 'STOP 1-50 MIX 0' : 'STOP 1-50 MIX 800');
    }
    // the song stops at the first of two quick taps, and the next one does not start at the second (#965)
    for (const gap of [0, 300, 999]) {
      await later(5000);
      await hook('/fake/play?lane=1-50&now=1&clip=goals/glory-days'); await hook('/fake/cue?lane=1-50&clip=goals/unstoppable'); await g.waitForSelector(pad + '[data-st="playing"]');
      const n = (await log()).ran.length;
      await g.tap(pad); await later(gap); if (gap) await g.waitForSelector(pad + ':not(.playing)'); await g.tap(pad);
      await sleep(300);
      assert.deepEqual(await since(n), ['STOP 1-50 MIX 800'], `a stop, ${gap} ms`);
      await g.waitForSelector(pad + ':not(.playing)');
      await later(1000); await g.tap(pad); await g.waitForSelector(pad + '.playing');
    }
    // another device starts a song there meanwhile, or the paused one goes on: the next press stops that
    for (const how of ['play?now=1&', 'goeson?']) {
      await later(5000); await g.tap(pad); await g.waitForSelector(pad + ':not(.playing)');
      await hook(`/fake/${how}lane=1-50&clip=goals/glory-days`); await g.waitForSelector(pad + '[data-st="playing"]');
      const n = (await log()).ran.length;
      await g.tap(pad); await sleep(300);
      assert.deepEqual(await since(n), ['STOP 1-50 MIX 800'], how);
      await hook('/fake/play?lane=1-50&now=1&clip=goals/glory-days'); await g.waitForSelector(pad + '[data-st="playing"]');
    }
    // after Fade out the next press counts at once
    {
      await later(5000);
      const n = (await log()).ran.length;
      await g.tap('#stop'); await g.waitForSelector(pad + ':not([data-st="playing"])'); await hook('/fake/cue?lane=1-50&clip=goals/unstoppable'); await g.waitForSelector(pad + '.cued');
      await g.tap(pad); await g.waitForSelector(pad + '[data-st="playing"]');
      assert.equal((await since(n)).at(-1), 'PLAY 1-50');
    }
    // the connection goes before the answer (#980): what was lost is pressed again at once, and what got through is a double tap
    for (const through of [false, true]) {
      await g.tap('#stopnow'); await g.waitForSelector(pad + ':not(.playing)'); await later(5000);
      await hook('/fake/cue?lane=1-50&clip=goals/unstoppable'); await g.waitForSelector(pad + '.cued');
      const n = (await log()).ran.length;
      await hook(through ? '/fake/hold?cmd=PLAY' : '/fake/silence?ms=60000');
      await g.tap(pad); await sleep(200);
      await hook(through ? '/fake/hold?cmd=' : '/fake/silence?ms=0'); await hook('/fake/drop');
      await g.waitForSelector('#conn:not(.ok)'); await g.waitForSelector('#conn.ok', { timeout: 15000 });
      await g.waitForSelector(pad + (through ? '[data-st="playing"]' : '.cued'));
      await g.tap(pad); await g.waitForSelector(pad + '[data-st="playing"]'); await sleep(300);
      assert.deepEqual(await since(n), ['PLAY 1-50'], through ? 'it got through, and plays on' : 'it was lost, and is pressed again');
    }
    await c.close();
  });

  await check('RW-31 nothing lies over anything on a phone, in either language, with any team (#842)', async () => {
    const hooked = async (w, h, locale) => {
      const c = await browser.newContext({ viewport: { width: w, height: h }, isMobile: w < 600, hasTouch: true, locale, timezoneId: TZ }), p = await c.newPage();
      await p.goto(BASE + '/'); await p.waitForSelector('#conn.ok'); await p.waitForSelector('#arm-crossfade.armed'); await p.waitForSelector('.pad .how');
      return p;
    };
    await page.click('#nav-game');
    await hook('/fake/play?lane=1-60');
    await page.waitForSelector('[data-key="pad:1-60"].playing');
    await page.click('#arm-crossfade');
    for (const [w, h] of [[320, 568], [360, 740], [390, 844], [430, 932], [600, 900], [768, 1024], [1024, 768]]) for (const locale of ['sv-SE', 'en-GB']) {
      const p = await hooked(w, h, locale);
      for (const team of ['BORTA', 'WMWMWMWM']) {
        // the worst a card can say: a song that is skipped, with how it goes over
        const wrong = await p.evaluate(team => {
          document.querySelectorAll('.score .t').forEach(e => { e.textContent = team; });
          const pad = document.querySelector('.pad:has(.how)'), said = pad.querySelector('.st') || pad.querySelector('.ic').insertAdjacentElement('afterend', document.createElement('span'));
          said.className = 'st gone'; said.textContent = 'HOPPAR ÖVER 1 SAKNAD';
          const box = e => e.getBoundingClientRect(), out = [];
          const over = (a, b) => { const x = box(a), y = box(b); return x.left < y.right - 1 && y.left < x.right - 1 && x.top < y.bottom - 1 && y.top < x.bottom - 1; };
          const seen = q => [...document.querySelectorAll(q)].filter(e => e.offsetWidth);
          for (const a of seen('.score .t,.score .n,.score .clk,.score .pen')) for (const b of seen('.brand img,.brand div,#conn,#menubtn')) if (over(a, b)) out.push(`${a.className} over ${b.id || 'the icon'}`);
          for (const e of seen('.now button,.nav button,.arms button')) {
            const r = document.createRange(); r.selectNodeContents(e); const t = r.getBoundingClientRect(), x = box(e), room = e.closest('.now') ? 6 : 0;
            if (t.left < x.left + room || t.right > x.right - room) out.push(`${e.textContent.trim()} runs out`);
          }
          for (const e of seen('.pad')) {
            const parts = [...e.querySelectorAll('.st,.how,.cover.pa,.ic,b,.tr')].filter(c => c.offsetWidth), x = box(e);
            for (const c of parts) if (box(c).right > x.right - 4) out.push(`${c.className} at the edge of ${e.querySelector('b').textContent}`);
            const [st, how, cover] = ['.st', '.how', '.cover.pa'].map(q => parts.find(c => c.matches(q)));
            for (const [a, b] of [[st, how], [st, cover], [how, cover]]) if (a && b && over(a, b)) out.push(`${a.className} over ${b.className}`);
          }
          if (document.documentElement.scrollWidth > innerWidth) out.push('wider than the screen');
          // the names that are always short enough are whole, also with two figures and the longest word for where the time comes from
          document.querySelectorAll('.score .n').forEach(e => { e.textContent = '12'; });
          const src = document.querySelector('.score .src'); if (src) src.textContent = 'För hand';
          for (const names of [['HEMMA', 'BORTA'], ['MODO', 'LHF'], ['HOME', 'AWAY']]) {
            [...document.querySelectorAll('.score .t')].forEach((e, i) => { e.textContent = names[i]; });
            for (const e of document.querySelectorAll('.score .t')) if (e.scrollWidth > e.clientWidth) out.push(`${e.textContent} is cut`);
          }
          const top = box(document.querySelector('.top'));
          for (const e of document.querySelectorAll('.score .clk small')) if (e.offsetWidth && (box(e).bottom > top.bottom || box(e).top < top.top)) out.push(`${e.textContent} outside the bar`);
          const left = document.querySelector('.now .left');
          if (left.offsetWidth && over(left, document.querySelector('.now button'))) out.push('the time left is under Pause');
          for (const e of seen('.pad.playing .st')) if (e.scrollWidth > e.clientWidth) out.push(`${e.textContent} is cut`);
          return out;
        }, team);
        assert.deepEqual(wrong, [], `${w} × ${h}, ${locale}, ${team}`);
      }
      if (locale === 'sv-SE') {
        assert.equal((await p.textContent('#stop b')), 'Tona ut'); assert.equal((await p.textContent('#stopnow b')), 'Stoppa nu');
        assert.equal((await p.textContent('#nav-setup')).trim(), 'Inställningar');
        assert.deepEqual(await p.$$eval('#arms button', l => l.map(e => e.textContent)), ['Klipp', 'Tona', 'Beat']);
        if (SHOTS && w === 390) await p.screenshot({ path: path.join(SHOTS, 'phone-worst.png') });
      }
      await p.context().close();
    }
    await page.click('#arm-cut'); await page.click('#stop');
  });

  await check('RW-09 in a low window the Game sheet folds, and the shortcuts and Announce have their room (#987)', async () => {
    await page.click('#nav-game');
    await hook('/fake/ovr?on=true'); await hook('/fake/ovr?connected=true');
    await hook('/fake/play?lane=1-60');
    const c = await browser.newContext({ viewport: { width: 900, height: 900 }, timezoneId: TZ }), p = await c.newPage();
    await p.goto(BASE + '/'); await p.waitForSelector('#conn.ok'); await p.waitForSelector('#pads .pad.playing'); await p.waitForSelector('#dock .strip');
    await p.click('#dock [data-size=open]');
    const shown = () => p.evaluate(() => document.getElementById('dock').className.replace('dock ', ''));
    const wrong = [];
    for (const w of [600, 900, 1023, 1024, 1280]) for (const h of [500, 520, 560, 600, 660, 700, 740, 800, 900]) {
      await p.setViewportSize({ width: w, height: h }); await sleep(120);
      wrong.push(...(await p.evaluate(() => {
        const box = e => e.getBoundingClientRect(), out = [], dock = box(document.getElementById('dock')), col = box(document.getElementById('padcol')), row = box(document.querySelector('#pads .pad')).height;
        if (col.height < row * 2) out.push(`the shortcuts have ${col.height} px, and a row ${row}`);
        for (const e of [...document.querySelectorAll('#ann,#arms button'), document.querySelector('#pads .pad')]) {
          const x = box(e), at = document.elementFromPoint((x.left + x.right) / 2, (x.top + x.bottom) / 2);
          if (!e.contains(at) || x.bottom > dock.top + 1) out.push(`${e.textContent} is covered`);
        }
        return out;
      })).map(t => `${w} × ${h}: ${t}`));
      if (SHOTS && w === 900 && (h === 500 || h === 740)) await p.screenshot({ path: path.join(SHOTS, `low-${h}.png`) });
    }
    assert.deepEqual(wrong, []);
    assert.equal(await shown(), 'open', 'high again: as it was chosen');
    // folded for want of room, a tab opens it over the page, and folding it gives the shortcuts back
    await p.setViewportSize({ width: 900, height: 500 }); await sleep(120);
    assert.equal(await shown(), 'collapsed');
    await p.click('#dock [data-tab=home]'); await sleep(120);
    assert.equal(await shown(), 'max'); assert.ok(await p.isVisible('#pane-lu'));
    await p.click('#dock [data-size=collapsed]'); await sleep(120); assert.equal(await shown(), 'collapsed');
    await p.click('#dock [data-size=open]'); await sleep(120);
    assert.equal(await shown(), 'max', 'nor does its button do nothing');
    // only for want of room: it is not what was chosen
    assert.equal(await p.evaluate(() => JSON.parse(localStorage.getItem('rinkdj.sheet')).mode), 'open');
    await p.setViewportSize({ width: 900, height: 900 }); await sleep(120);
    assert.equal(await shown(), 'open', 'high again');
    // an event that comes while Setup is shown is counted, and does not open the sheet, though another device announces (#1014)
    for (const [w, h] of [[900, 500], [820, 600], [1024, 540], [1280, 520]]) {
      await p.click('#dock [data-tab=events]'); await sleep(80);   // seen: nothing is counted
      await p.setViewportSize({ width: w, height: h }); await sleep(120);
      assert.equal(await shown(), 'collapsed', `${w} × ${h}`);
      await p.click('#nav-setup'); await hook('/fake/timeout'); await sleep(200);
      await hook('/fake/announce?on=true'); await sleep(120);
      await p.click('#nav-game'); await sleep(120);
      assert.equal(await shown(), 'collapsed', `${w} × ${h}, an event in Setup, announcing`);
      assert.equal(await p.textContent('#badge'), '1', `${w} × ${h}, the event is counted`);
      await hook('/fake/announce?on=false'); await p.waitForSelector('#ann:not(.on)');
      // opened over the page it is so after Setup, and an event there
      await p.click('#dock [data-tab=home]'); await sleep(80); assert.equal(await shown(), 'max');
      await p.click('#nav-setup'); await hook('/fake/timeout'); await sleep(200); await p.click('#nav-game'); await sleep(120);
      assert.equal(await shown(), 'max', `${w} × ${h}, over the page after an event in Setup`);
      await p.click('#dock [data-size=collapsed]');
      await p.setViewportSize({ width: 900, height: 900 }); await sleep(120);
    }
    await c.close();
    // Announce stays under the finger, and the sheet is as it was after Setup, phones too
    for (const locale of ['en-GB', 'sv-SE']) for (const [w, hs] of [[360, [660, 676, 684, 700, 740]], [390, [660, 680, 686, 700, 715, 740]], [600, [660, 700, 740, 760]], [900, [600, 640, 660, 700]], [1280, [500, 540, 560, 600]]]) {
      const c = await browser.newContext({ viewport: { width: w, height: 900 }, timezoneId: TZ, hasTouch: true, locale }), p = await c.newPage();
      await p.goto(BASE + '/'); await p.waitForSelector('#conn.ok'); await p.waitForSelector('#pads .pad.playing'); await p.waitForSelector('#dock .strip');
      await p.click('#dock [data-tab=home]'); await sleep(120);
      assert.equal(await p.evaluate(() => document.getElementById('dock').classList.contains('open')), true, `${w} wide`);
      const is = () => p.evaluate(() => [document.getElementById('dock').className, document.getElementById('dock').offsetHeight]);
      for (const h of hs) {
        await p.setViewportSize({ width: w, height: h }); await sleep(120);
        const was = await is(), b = await p.locator('#ann').boundingBox(), x = b.x + b.width / 2, y = b.y + b.height / 2, what = `${locale} ${w} × ${h}`;
        await p.touchscreen.tap(x, y); await p.waitForSelector('#ann.on'); await sleep(80);
        assert.deepEqual(await is(), was, `${what}, announcing`);
        await p.touchscreen.tap(x, y); await p.waitForSelector('#ann:not(.on)'); await sleep(80);
        assert.deepEqual(await is(), was, `${what}, after it`);
        await p.click('#nav-setup'); await sleep(80); await p.click('#nav-game'); await sleep(80);
        assert.deepEqual(await is(), was, `${what}, after Setup`);
      }
      await c.close();
    }
  });

  await check('RW-31 a phone on its side: the shortcuts, Announce and the transitions are all above the bar (#879)', async () => {
    await page.click('#nav-game');
    await hook('/fake/ovr?on=true'); await hook('/fake/ovr?connected=true');   // so that the Game sheet is there
    for (const told of [false, true]) for (const [w, h] of [[568, 320], [640, 360], [667, 375], [844, 390], [932, 430]]) for (const locale of ['sv-SE', 'en-GB']) {
      await hook('/fake/play?lane=1-60');
      if (told) await hook('/fake/alert?id=side&text=Powerplay%20over&left=20000');   // it has the song's card to itself
      const c = await browser.newContext({ viewport: { width: w, height: h }, isMobile: true, hasTouch: true, locale, timezoneId: TZ }), p = await c.newPage();
      await p.goto(BASE + '/'); await p.waitForSelector('#conn.ok'); await p.waitForSelector('#pads .pad.playing'); await p.waitForSelector('#dock .strip');
      if (told) await p.waitForSelector('#alerts button');
      await sleep(250);
      const wrong = await p.evaluate(told => {
        const box = e => e.getBoundingClientRect(), out = [], col = box(document.getElementById('padcol')), dock = box(document.getElementById('dock'));
        // a whole row at least, and the next one seen to be there
        const row = box(document.querySelector('#pads .pad')).height;
        if (col.height < (told && innerHeight < 360 ? row : row * 2)) out.push(`the shortcuts have ${col.height} px`);
        if (col.bottom > dock.top + 1) out.push('the shortcuts run under the Game sheet');
        for (const e of document.querySelectorAll('#ann,#arms button,#alerts button')) {
          const x = box(e);
          if (!x.width) { if (told || !e.closest('#alerts')) out.push(`${e.textContent} is not shown`); continue; }
          if (x.bottom > dock.top + 1) out.push(`${e.textContent} runs under the Game sheet: ${x.bottom} of ${dock.top}`);
          if (x.height < 44 || x.width < 44) out.push(`${e.textContent} is ${x.width} × ${x.height}`);
          const at = document.elementFromPoint((x.left + x.right) / 2, (x.top + x.bottom) / 2);
          if (!e.contains(at)) out.push(`${e.textContent} is covered`);
        }
        for (const e of document.querySelectorAll('.now button,.nav button')) { const x = box(e); if (x.height && (x.bottom > innerHeight + 1 || x.height < 44 && !e.closest('.nav'))) out.push(`${e.textContent} is outside`); }
        if (document.documentElement.scrollWidth > innerWidth) out.push('wider than the screen');
        return out;
      }, told);
      if (SHOTS && locale === 'sv-SE') await p.screenshot({ path: path.join(SHOTS, `side-${w}${told ? '-told' : ''}.png`) });
      // announcing says how the music comes back: inside the button, also where that is low
      await p.click('#ann'); await p.waitForSelector('#ann.on'); await sleep(150);
      wrong.push(...await p.evaluate(() => {
        const e = document.getElementById('ann'), b = e.getBoundingClientRect(), out = [], r = document.createRange();
        for (const of of e.querySelectorAll('b,span')) { r.selectNodeContents(of); const x = r.getBoundingClientRect(); if (!x.width || x.left < b.left || x.right > b.right || x.top < b.top || x.bottom > b.bottom) out.push(`announcing: ${of.textContent} runs out: ${[x.left, x.right, x.top, x.bottom].map(Math.round)} of ${[b.left, b.right, b.top, b.bottom].map(Math.round)}`); }
        return out;
      }));
      if (SHOTS && locale === 'sv-SE' && !told) await p.screenshot({ path: path.join(SHOTS, `side-${w}-announcing.png`) });
      await p.click('#ann'); await p.waitForSelector('#ann:not(.on)');
      // over Media and Setup the bar lies over nothing, and nothing shows between the top and the drawer
      for (const to of ['#nav-songs', '#nav-setup']) {
        await p.click(to); await sleep(350);
        wrong.push(...await p.evaluate(to => {
          const box = s => document.querySelector(s).getBoundingClientRect(), out = [], nav = box('.nav'), low = nav.top > 100;
          for (const e of document.querySelectorAll('.now button')) { const x = e.getBoundingClientRect(); if (x.height && low && x.bottom > nav.top + 1) out.push(`${to}: ${e.textContent} lies over the menu`); }
          if (to === '#nav-songs') { const gap = box('.drawer').top - box('.top').bottom; if (Math.abs(gap) > 1) out.push(`${gap} px between the top bar and Media`); }
          return out;
        }, to));
      }
      assert.deepEqual(wrong, [], `${w} × ${h}, ${locale}${told ? ', told' : ''}`);
      await c.close();
    }
    // and upright, where it stands beside the shortcuts
    for (const [w, h] of [[600, 900], [768, 1024]]) {
      const c = await browser.newContext({ viewport: { width: w, height: h }, hasTouch: true, locale: 'sv-SE', timezoneId: TZ }), p = await c.newPage();
      await p.goto(BASE + '/'); await p.waitForSelector('#conn.ok'); await p.click('#ann'); await p.waitForSelector('#ann.on'); await sleep(150);
      assert.deepEqual(await p.evaluate(() => {
        const e = document.getElementById('ann'), b = e.getBoundingClientRect(), r = document.createRange();
        return [...e.querySelectorAll('b,span')].map(of => { r.selectNodeContents(of); const x = r.getBoundingClientRect(); return x.width && x.left >= b.left && x.right <= b.right && x.top >= b.top && x.bottom <= b.bottom; });
      }), [true, true], `${w} × ${h}, announcing`);
      await p.click('#ann'); await p.waitForSelector('#ann:not(.on)'); await c.close();
    }
    await hook('/fake/alert?id=side&over=1'); await page.click('#stop');
  });

  await check('RW-63 the landscape and the level meter: on a tablet and a laptop, on a phone when it is chosen, and never for Spotify (#844)', async () => {
    const open = async (width, height, more = {}) => {
      const p = await (await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 2, timezoneId: TZ, ...more })).newPage();
      p.on('pageerror', e => { console.error('page error', e); process.exitCode = 1; });
      await p.goto(BASE + '/'); await p.waitForSelector('#conn.ok');
      return p;
    };
    const asked = async () => (await log()).received.map(r => r.cmd).filter(c => /SUBSCRIBE SPECTRUM/.test(c));
    // how much is drawn on a canvas
    const inked = (p, id) => p.evaluate(id => { const c = document.getElementById(id); if (!c.width) return 0; const d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 3; i < d.length; i += 4) n += d[i] > 40; return n; }, id);
    const shown = (p, sel) => p.isVisible(sel), until = async (f, what) => { for (let i = 0; i < 300; i++) { if (await f()) return; await sleep(50); } assert.fail(what); };
    await hook('/fake/loud?lufs=-9&peak=-2');
    await hook('/fake/play?lane=1-20&at=30000');
    const before = (await asked()).length, now = async () => (await asked()).slice(before);

    const t = await open(820, 1180);
    await until(async () => await inked(t, 'landscape') > 2000, 'the landscape is drawn');
    assert.deepEqual(await now(), ['SUBSCRIBE SPECTRUM'], 'asked for once');
    assert.equal(await shown(t, '#meter'), true); assert.equal(await shown(t, '#unmeasured'), false);
    const red = () => t.evaluate(() => { const c = document.getElementById('meter'), d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) n += d[i + 3] > 200 && d[i] > 200 && d[i + 1] < 120; return n; });
    await until(async () => await red() > 20, 'a peak of −2 dBFS is red');   // not in its first picture
    // it moves, and keeps its pace: 25 pictures a second
    const pace = await t.evaluate(() => new Promise(done => { const g = CanvasRenderingContext2D.prototype, was = g.putImageData; let n = 0; g.putImageData = function (...a) { n++; return was.apply(this, a); }; setTimeout(() => { g.putImageData = was; done(n / 2); }, 2000); }));
    assert.ok(pace > 15 && pace <= 27, 'pictures a second: ' + pace);
    // the score is in front of it, and a press there is the score's
    assert.equal(await t.evaluate(() => { const r = document.querySelector('.score .clk').getBoundingClientRect(); return !!document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2).closest('#score'); }), true);
    if (SHOTS) await t.screenshot({ path: path.join(SHOTS, 'landscape-upright.png') });
    // only while it is seen
    await t.click('#nav-setup');
    await until(async () => (await now()).at(-1) === 'UNSUBSCRIBE SPECTRUM', 'Setup: not asked for');
    await t.click('#nav-game');
    await until(async () => (await now()).length === 3, 'and again in In-game');
    // a tab that is hidden gets no animation frames (the headless browser hides none: held back here)
    await t.evaluate(() => {
      const was = window.requestAnimationFrame, kept = []; let hidden = true;
      Object.defineProperty(document, 'hidden', { configurable: true, get: () => hidden });
      window.requestAnimationFrame = f => kept.push(f);
      window.showAgain = () => { hidden = false; window.requestAnimationFrame = was; kept.forEach(f => was.call(window, f)); document.dispatchEvent(new Event('visibilitychange')); };
      document.dispatchEvent(new Event('visibilitychange'));
    });
    await until(async () => (await now()).length === 4, 'hidden: not asked for');
    assert.equal((await now()).at(-1), 'UNSUBSCRIBE SPECTRUM');
    await t.evaluate(() => window.showAgain());
    await until(async () => (await now()).length === 5, 'and again when it is back');
    await until(async () => await inked(t, 'landscape') > 2000, 'and drawn again');
    // Spotify: the words, and no picture
    await hook('/fake/play?lane=1-40&clip=spotify:track:fake1&now=1');
    await t.waitForSelector('#unmeasured:not([hidden])');
    const why = 'Spotify\'s sound is not measured, under Spotify\'s rules.';
    assert.equal(await t.textContent('#unmeasured'), why);
    assert.equal(await t.getAttribute('#loud', 'title'), why);
    await t.click('#loud');
    await t.waitForFunction(w => document.getElementById('toast').textContent === w, why);
    // the song's own made-up waveform, as far as it has come
    assert.deepEqual(await t.evaluate(() => { const b = [...document.querySelectorAll('#wave i')].map(i => parseInt(i.style.height)); return b.join() === waveBars('spotify:track:fake1', b.length).join() && b.length >= 20; }), true);
    await t.waitForFunction(() => getComputedStyle(document.getElementById('landscape')).opacity === '0');
    assert.equal(await t.evaluate(() => getComputedStyle(document.getElementById('wave')).visibility), 'visible');
    if (SHOTS) await t.screenshot({ path: path.join(SHOTS, 'landscape-spotify.png') });
    await t.click('[data-play="1-40"]');
    await t.waitForSelector('#unmeasured', { state: 'hidden' });
    await hook('/fake/play?lane=1-20&at=30000');
    // no shortcut moves when a Spotify song follows a file, at any size
    await t.evaluate(() => localStorage.setItem('rinkdj.landscape', 'on')); await t.reload(); await t.waitForSelector('#conn.ok');
    const high = {};
    for (const clip of ['pause/breathe-instrumental', 'spotify:track:fake1']) {
      await hook('/fake/play?lane=1-40&now=1&clip=' + clip);
      await t.waitForFunction(is => document.getElementById('unmeasured').hidden !== is, clip.startsWith('spotify:'));
      for (const [width, height] of [[820, 1180], [1180, 820], [1366, 650], [390, 844]]) {
        await t.setViewportSize({ width, height }); await sleep(150);
        (high[width] ||= []).push(await t.evaluate(() => document.getElementById('np').getBoundingClientRect().height));
      }
    }
    for (const [w, [file, spotify]] of Object.entries(high)) assert.equal(file, spotify, 'the same height at ' + w);
    await t.setViewportSize({ width: 820, height: 1180 });
    await t.evaluate(() => localStorage.removeItem('rinkdj.landscape'));
    await t.click('[data-play="1-40"]');
    await t.waitForSelector('#unmeasured', { state: 'hidden' });
    await hook('/fake/play?lane=1-20&at=30000');
    await t.waitForSelector('#landscape:not(.flat)');
    // the connection is lost and comes back: it goes flat, and moves again (other pages that are open ask again too)
    await hook('/fake/drop?ms=3000');
    await t.waitForSelector('#landscape.flat');
    await t.waitForSelector('#conn.ok');
    await t.waitForSelector('#landscape:not(.flat)');
    await t.context().close();

    // a phone: not before it is chosen, also on its side; kept on the device
    const count = (await now()).length;
    for (const [w, h] of [[844, 390], [390, 844]]) {
      const p = await open(w, h);
      await sleep(300);
      assert.deepEqual([await shown(p, '#meter'), await shown(p, '#landscape'), (await now()).length], [false, false, count], w + ' × ' + h);
      if (w < h) {
        await p.click('#nav-setup'); await p.click('[data-page="screen"]:not(section)');
        assert.equal(await p.getAttribute('#soundset .on', 'data-sound'), 'off');
        await p.click('#soundset [data-sound="on"]');
        if (SHOTS) await p.screenshot({ path: path.join(SHOTS, 'landscape-setting.png') });
        await p.reload(); await p.waitForSelector('#conn.ok');
        await until(async () => await inked(p, 'landscape') > 500, 'on the phone');
        assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'nothing beside the screen');
        if (SHOTS) await p.screenshot({ path: path.join(SHOTS, 'landscape-phone.png') });
      }
      await p.context().close();
    }
    // reduced motion: the meter alone; light, and on a laptop
    const calm = await open(1440, 900, { reducedMotion: 'reduce' });
    await until(async () => await inked(calm, 'meter') > 500, 'the meter is there');
    assert.deepEqual([await shown(calm, '#landscape'), await calm.evaluate(() => getComputedStyle(document.getElementById('wave')).visibility)], [false, 'visible']);
    await calm.context().close();
    const s = await open(1180, 820, { locale: 'sv-SE' });
    await s.evaluate(() => localStorage.setItem('rinkdj.skin', 'light')); await s.reload(); await s.waitForSelector('#conn.ok');
    await until(async () => await inked(s, 'landscape') > 2000, 'light');
    await sleep(1200);
    if (SHOTS) await s.screenshot({ path: path.join(SHOTS, 'landscape-light-sv.png') });
    // the engine says nothing more: it goes flat by itself
    await hook('/fake/loud?quiet=1');
    await s.waitForSelector('#landscape.flat');
    await s.context().close();
    await hook('/fake/loud');
  });

  await check('RW-20 a press in Media is not lost when something happens meanwhile, and Remove takes the song that was pressed (#884)', async () => {
    const p = await (await browser.newContext({ viewport: { width: 1180, height: 820 }, hasTouch: true, timezoneId: TZ })).newPage(), cdp = await p.context().newCDPSession(p);
    await p.goto(BASE + '/'); await p.waitForSelector('#conn.ok');
    await p.click('#nav-songs');
    await p.waitForSelector('#dclips [data-add]');
    await p.selectOption('#dlane', '1-40');
    const songs = () => p.$$eval('#dqueue [data-rm]', l => l.map(b => b.closest('li').children[1].title));
    const ran = async () => (await log()).ran.filter(c => /^(LOADBG|CLEAR) /.test(c));
    const A = 'goals/unstoppable', B = 'goals/rock-the-rink', C = 'goals/glory-days', add = `#dclips [data-add="${B}"]`, rm = n => `#dqueue [data-rm="${n}"]`;
    /** Held down by the mouse or a finger while `meanwhile` happens; what was sent for it, and how far the row would have moved. */
    const hold = async (touch, sel, meanwhile, ms = 300, also = null) => {
      // the lane as it is at the start of each: a song plays, and three come up
      await hook('/fake/play?lane=1-40&now=1&clip=' + C);
      await hook('/fake/empty?lane=1-40');
      await p.waitForFunction(() => !document.querySelector('#dqueue [data-rm]'));
      for (const clip of [A, B, C]) await hook(`/fake/cue?lane=1-40&clip=${clip}`);
      await p.waitForFunction(() => document.querySelectorAll('#dqueue [data-rm]').length === 3);
      await sleep(150);
      const r = await p.locator(sel).boundingBox(), x = r.x + r.width / 2, y = r.y + r.height / 2, n = (await ran()).length, rows = await p.$eval('#dqueue', e => e.offsetHeight);
      if (touch === 'space') { await p.focus(sel); await p.keyboard.down(' '); }
      else if (touch) await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] }); else { await p.mouse.move(x, y); await p.mouse.down(); }
      await hook(meanwhile); await sleep(ms);
      if (also === 'away') { await p.evaluate(() => dispatchEvent(new Event('blur'))); await sleep(200); }   // the window is left, and the press goes on
      else if (also === 'blur') { await p.evaluate(() => dispatchEvent(new Event('blur'))); return sleep(200); }   // and its end is not told
      else if (also) { await p.keyboard.press(also); await sleep(200); }
      const by = await ran();
      if (touch === 'space') await p.keyboard.up(' ');
      else if (touch) await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }); else await p.mouse.up();
      await sleep(300);
      return { sent: (await ran()).slice(by.length), moved: await p.$eval('#dqueue', e => e.offsetHeight) - rows, n };
    };
    // by the space bar: the button keeps the focus, and the song that stood there when it was pressed goes
    {
      const r = await hold('space', rm(3), '/fake/play?lane=1-40');
      assert.deepEqual(r.sent, ['CLEAR 1-40 2'], 'the space bar: the next song starts, and the songs move up');
      assert.deepEqual(await songs(), [B]);
    }
    // for more than 5 s: the list is drawn again under it, with another song there, and the press counts no more (#941)
    for (const [touch, how, also] of [[false, 'the mouse'], [true, 'a finger'], ['space', 'the space bar'], [false, 'the mouse, and another key meanwhile (#963)', 'Shift']]) {
      await p.evaluate(() => { const t = document.getElementById('toast'); t.classList.remove('on'); t.textContent = ''; });
      const r = await hold(touch, rm(2), '/fake/play?lane=1-40', 5500, also);
      assert.deepEqual([r.sent, await songs()], [[], [B, C]], how + ': held for too long');
      await p.waitForFunction(() => /too long/.test(document.querySelector('#toast.on')?.textContent), null, { timeout: 2000 }).catch(() => assert.fail(how + ': no message'));
      await p.click(rm(2)); await sleep(200);
      assert.deepEqual(await songs(), [B], how + ': the next press counts');
    }
    // the mouse is the press for as long as it is down: the space bar on the same button begins no other (#963)
    {
      const r = await hold(false, rm(2), '/fake/play?lane=1-40', 5500, 'Space');
      assert.deepEqual([r.sent, await songs()], [[], [B, C]], 'the mouse, and the space bar meanwhile');
    }
    // the window is left with a finger or the mouse down, and it is let go of in the page after all: still the song that was pressed, or none (#1010)
    for (const touch of [false, true]) {
      const how = touch ? 'a finger' : 'the mouse';
      let r = await hold(touch, rm(2), '/fake/play?lane=1-40', 300, 'away');
      assert.deepEqual([r.sent, await songs()], [['CLEAR 1-40 1'], [C]], how + ', and the window was left');
      r = await hold(touch, rm(2), '/fake/play?lane=1-40', 5500, 'away');
      assert.deepEqual([r.sent, await songs()], [[], [B, C]], how + ', held for too long, and the window was left');
    }
    // the space bar is let go of in another window, so that its end is never told: the next press counts
    {
      await hold('space', rm(2), '/fake/play?lane=1-40', 5500, 'blur');
      const was = (await ran()).length;
      await p.focus(rm(2)); await p.keyboard.press('Enter'); await sleep(200);
      assert.deepEqual((await ran()).slice(was), ['CLEAR 1-40 2'], 'Enter after the space bar was lost');
      await p.evaluate(() => document.activeElement.blur()); await p.keyboard.up(' ');
    }
    // the end of a pointer is lost: each press after it counts, by a finger, by the mouse, and by a key once the mouse has moved
    for (const [first, then] of [[true, 'a finger'], [false, 'a finger'], [false, 'the mouse'], [false, 'a key'], [true, 'the mouse']]) {
      await p.evaluate(() => addEventListener('pointerup', window.swallow = e => e.stopImmediatePropagation(), true));
      await hold(first, rm(3), '/fake/play?lane=1-40', 5500);
      await p.evaluate(() => removeEventListener('pointerup', window.swallow, true));
      for (let i = 0; i < 2; i++) {
        const was = (await ran()).length, r = await p.locator(add).boundingBox();
        if (then === 'a finger') { await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: r.x + r.width / 2, y: r.y + r.height / 2 }] }); await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }); }
        else if (then === 'the mouse') await p.click(add);
        else { await p.mouse.move(5, 5); await p.focus(add); await p.keyboard.press(i ? 'Space' : 'Enter'); }
        await sleep(250);
        assert.equal((await ran()).length, was + 1, `${first ? 'a finger' : 'the mouse'} whose end was lost, then ${then}, press ${i + 1}`);
      }
    }
    {
      const r = await hold(false, rm(3), '/fake/play?lane=1-40', 300, 'Shift');
      assert.deepEqual([r.sent, await songs()], [['CLEAR 1-40 2'], [B]], 'another key does not end it: nothing is drawn under the mouse');
    }
    for (const touch of [false, true]) {
      const how = touch ? 'a finger' : 'the mouse';
      let r = await hold(touch, add, '/fake/play?lane=1-60&clip=' + A);
      assert.deepEqual(r.sent, ['LOADBG 1-40 ' + B], how + ': another lane starts');
      r = await hold(touch, add, '/fake/stop?lane=1-40');
      assert.deepEqual(r.sent, ['LOADBG 1-40 ' + B], how + ': the song of this lane is stopped, and its row goes');
      r = await hold(touch, add, '/fake/cue?lane=1-40&clip=' + A);
      assert.deepEqual(r.sent, ['LOADBG 1-40 ' + B], how + ': a song is added from another device');
      assert.ok(r.moved > 50, 'drawn when it is let go of: ' + r.moved);
      r = await hold(touch, rm(3), '/fake/play?lane=1-40');
      assert.deepEqual(r.sent, ['CLEAR 1-40 2'], how + ': the next song starts, and the songs move up');
      assert.deepEqual(await songs(), [B], 'the song that was pressed went');
      r = await hold(touch, rm(1), '/fake/play?lane=1-40');
      assert.deepEqual(r.sent, [], how + ': it has started itself');
      assert.match(await p.textContent('body'), /The list has changed: nothing was removed/);
      r = await hold(touch, rm(2), '/fake/cue?lane=1-40&clip=' + B);
      assert.deepEqual(r.sent, ['CLEAR 1-40 2'], how + ': the same song is added at the end');
      assert.deepEqual(await songs(), [A, C, B]);
    }
    await hook('/fake/stop?lane=1-40'); await hook('/fake/stop?lane=1-60');
    await p.context().close();
  });

  await check('RW-18 Stop now that is lost while only a fade is heard says so (#880)', async () => {
    await hook('/fake/play?lane=1-40&clip=goals/unstoppable');
    await page.waitForFunction(() => document.getElementById('pz').dataset.cmd === 'PAUSE 1-40' && !document.getElementById('pz').disabled);
    await page.click('#stop');
    await page.waitForFunction(() => document.getElementById('pz').disabled);
    await hook('/fake/lose?cmd=STOP');
    await page.click('#stopnow');
    await page.waitForSelector('#stopnow.undelivered', { timeout: 4000 });
    await hook('/fake/lose?cmd=');
    await page.click('#stopnow');
    await page.waitForSelector('#stopnow:not(.undelivered)', { state: 'attached' });
  });

  await check('RW-18 a mark goes when its press did arrive, also of a song that waits, and when its button is pressed for another lane (#880)', async () => {
    const sounds = on => page.waitForFunction(on => document.getElementById('pz').disabled !== on, on), unmarked = b => page.waitForSelector(b + ':not(.undelivered)', { state: 'attached', timeout: 2000 });
    const stops = () => log().then(l => l.ran.filter(c => c.startsWith('STOP 1-40')).length);
    // it waits where it was stopped: a stop ends it, and the reply is lost
    await hook('/fake/waits?lane=1-40&on=1');
    try {
      await hook('/fake/play?lane=1-40&clip=goals/unstoppable');
      await page.waitForFunction(() => document.getElementById('pz').dataset.cmd === 'PAUSE 1-40');
      await page.click('#stop');
      await page.waitForFunction(() => document.getElementById('pz').dataset.cmd === 'RESUME 1-40');
      await hook('/fake/lose?cmd=STOP');   // this one never arrives: the song waits still, and the mark stays
      await page.click('#stop');
      await page.waitForSelector('#stop.undelivered', { timeout: 4000 });
      await sleep(1500);
      assert.ok(await page.$('#stop.undelivered'), 'the song waits still');
      await hook('/fake/lose?cmd=');
      await hook('/fake/hold?cmd=STOP');
      const n = await stops();
      await page.click('#stop');
      await sleep(3600);
      assert.equal(await stops(), n + 1);
      await unmarked('#stop');
      await page.waitForSelector('#pz', { state: 'hidden' });
    } finally { await hook('/fake/hold?cmd='); await hook('/fake/waits?lane=1-40&on=0'); }
    // marked for a lane where only a fade was heard, and then pressed for another
    await hook('/fake/play?lane=1-40&clip=goals/unstoppable');
    await sounds(true);
    await page.click('#stop');
    await sounds(false);
    await hook('/fake/lose?cmd=STOP');
    await page.click('#stopnow');
    await page.waitForSelector('#stopnow.undelivered', { timeout: 4000 });
    await hook('/fake/lose?cmd=');
    await hook('/fake/play?lane=1-40&clip=goals/unstoppable');
    await sounds(true);
    await page.click('#stopnow');
    await unmarked('#stopnow');
    await page.waitForSelector('#pz', { state: 'hidden' });
    // pressed again and answered, and then the connection goes: the first press says nothing more
    await hook('/fake/play?lane=1-40&clip=goals/unstoppable');
    await sounds(true);
    await hook('/fake/lose?cmd=STOP');
    await page.click('#stopnow');
    await page.waitForSelector('#stopnow.undelivered', { timeout: 4000 });
    await hook('/fake/lose?cmd=');
    await page.click('#stopnow');
    await unmarked('#stopnow');
    await hook('/fake/drop?ms=500');
    await page.waitForSelector('#down:not([hidden])', { timeout: 5000 });
    assert.equal(await page.$('#stopnow.undelivered'), null, 'the old press is over');
    await page.waitForSelector('#down', { state: 'hidden', timeout: 8000 });
  });

  await check('RW-18 a stop or a pause that was lost is a new press when it is pressed again (#880)', async () => {
    const ran = what => log().then(l => l.ran.filter(c => c.startsWith(what)).length);
    for (const [button, what] of [['#stop', 'STOP 1-40 MIX 800'], ['#stopnow', 'STOP 1-40 MIX 0'], ['#pz', 'PAUSE 1-40']]) {
      const key = button === '#pz' ? 'pause' : button.slice(1), marked = () => page.$eval(button, e => e.classList.contains('undelivered'));
      const n0 = await ran(what), done = async (n, why) => { for (let i = 0; i < 40 && await ran(what) < n0 + n; i++) await sleep(50); assert.equal(await ran(what), n0 + n, `${key}: ${why}`); };
      // it never arrives: the mark stays, and nothing is sent by itself
      await hook('/fake/play?lane=1-40&clip=goals/unstoppable');
      await page.waitForSelector('#pz:not([hidden]):not(:disabled)');
      await hook('/fake/lose?cmd=' + what.split(' ')[0]);
      await page.click(button);
      await page.waitForSelector(button + '.undelivered', { timeout: 4000 });
      if (button === '#stop') await shot('not-delivered');
      await hook('/fake/lose?cmd=');
      await sleep(500);
      await done(0, 'not resent by itself');
      await page.click(button);
      await done(1, 'pressed again');
      // it arrives and the reply is lost: nothing is left to press again
      await hook(button === '#pz' ? '/fake/resume?lane=1-40' : '/fake/play?lane=1-40&clip=goals/unstoppable');
      await page.waitForFunction(() => document.getElementById('pz').dataset.cmd === 'PAUSE 1-40' && !document.getElementById('pz').disabled);
      await hook('/fake/hold?cmd=' + what.split(' ')[0]);
      await page.click(button);
      await done(2, 'it arrives');
      await sleep(3400);
      assert.equal(await marked(), false, `${key}: it did arrive`);
      // and when music has started again meanwhile, the press is for that
      await hook(button === '#pz' ? '/fake/resume?lane=1-40' : '/fake/play?lane=1-40&clip=goals/unstoppable');
      await page.waitForFunction(() => document.getElementById('pz').dataset.cmd === 'PAUSE 1-40' && !document.getElementById('pz').disabled);
      await page.click(button);
      await done(3, 'the one before');
      await hook(button === '#pz' ? '/fake/resume?lane=1-40' : '/fake/play?lane=1-40&clip=goals/unstoppable');
      await page.waitForSelector(button + '.undelivered', { timeout: 4500 });
      await page.click(button);
      await done(4, 'the music that was started since is stopped');
      await hook('/fake/hold?cmd=');
      if (button === '#pz') await page.click('#stopnow');   // a paused song is still there
      await page.waitForSelector('#pz', { state: 'hidden' });
    }
  });

  await check('RW-03 every text can be read, 4.5 : 1 or more, in both looks (#905, #908, #914)', async () => {
    const { hardToRead } = await import('./contrast.mjs'), bad = [];
    await hook('/fake/kit?new=1'); await hook('/fake/devices');
    await hook('/fake/play?lane=1-60&clip=goals/rock-the-rink&now=1');
    for (const skin of ['light', 'dark']) {
      const c = await browser.newContext({ viewport: { width: 1440, height: 4000 }, timezoneId: TZ }), g = await c.newPage();   // so high that nothing is below its edge
      await g.addInitScript(s => { localStorage.setItem('rinkdj.skin', s); localStorage.setItem('rinkdj.guideSkipped', '1'); }, skin);
      await g.goto(BASE + '/'); await g.waitForSelector('#conn.ok'); await g.waitForSelector('[data-key="pad:1-60"].playing');
      assert.equal(await g.evaluate(() => document.body.classList.contains('light')), skin === 'light');
      const look = async where => { await sleep(300); for (const b of await g.evaluate(hardToRead, 4.5)) bad.push(`${skin}, ${where}: ${b}`); };
      await look('In-game');
      await g.click('#nav-plan'); await look('Queue');
      await g.click('#nav-songs'); await look('Media'); await g.click('#nav-songs');
      await g.click('#nav-setup'); await g.waitForSelector('#nettab:not([hidden])'); await g.waitForSelector('#enginetab:not([hidden])');
      const pages = await g.$$eval('#setup button[data-page]:not([hidden])', all => all.map(b => b.dataset.page));
      for (const p of ['gametype', 'game', 'ovr', 'presets', 'screen', 'sound', 'network', 'engine']) assert.ok(pages.includes(p), `Setup has ${p}: ${pages}`);
      for (const p of pages) { await g.click(`#setup button[data-page=${p}]`); await look('Setup, ' + p); }
      await g.click('#setup button[data-page=game]'); await g.click('#newgame'); await g.waitForSelector('.newgame.armed'); await look('New game, pressed once');
      // the guide: the page is open by its number, so it says where to go, as a button for a finger
      await g.click('#setup button[data-page=network]'); await g.click('#netmode [data-net=venue]'); await g.waitForSelector('#joinnote .openhere', { state: 'visible' }); await look('Setup, network, the venue\'s'); await g.click('#guideopen');
      const go = async () => { await g.waitForSelector('#gerr .openhere'); const a = await g.$eval('#gerr .openhere', e => [e.getAttribute('href'), e.getBoundingClientRect().height]); assert.match(a[0], /^http:\/\/ovdj\.local$/); assert.ok(a[1] >= 44, 'high enough'); };
      await go(); await look('the guide, 1'); await g.click('#gnext');
      await g.waitForSelector('#gerr', { state: 'hidden' }); await g.click('[data-side=venue]'); await look('the guide, 2'); await g.click('#gnext');
      await go(); await look('the guide, 3'); await g.click('#gskip');
      // on a tablet the list of devices has a card behind it
      await g.setViewportSize({ width: 820, height: 1180 }); await g.click('.dots'); await look('the menu'); await g.click('#devices'); await g.waitForSelector('.dev'); await look('Paired devices');
      assert.notEqual(await g.$eval('.devsin', e => getComputedStyle(e).backgroundColor), 'rgba(0, 0, 0, 0)');
      await c.close();
    }
    assert.deepEqual(bad, []);
  });
} finally {
  await browser.close();
  fake.kill();
}
assert.deepEqual(met.sort(), [...ALONE].sort(), 'each in ALONE is the end of one check\'s name, and of no more');
console.log(`ovcp-web ui: ${passed} checks ok`);
