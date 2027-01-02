// Unit tests of the screen's OVCP line parsing and framing: node dev/test.mjs
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { texts } from './words.mjs';
const { tappedTwice, kindOf, qrSvg, whoScored, whoTyped, wrongOwn, networkCommand, gameOn, beforeGame, troubleKeys, stillClosed, feedOf, feedText, split, quote, Framer, anyDucked, announceCommands, stopCommands, padCommand, newGameCommand, resendsItself, stopNowCommands,
  stoppableLanes, groupsOf, nextUp, nextEffectAddr, gameTypePreview, gameTypeFile, gameTypeWords, gameTypeIn, busName, messageText, refusalReason, laneSound, addToLane, removeFromLane, comingUp, entryNow, cueOnLane, laneMixes, planAdd, planAddAll, isLink, linkSays, planMove, planTake, padLayout, sheetDefaultHeight, personName, readoutOrder,
  sentAnew, stopLanded, stopShows, stopShown,
  lineupState, startOf, waveBars, setupNote, laneTime, laneRuns, standbyPlan, teamsCommand, clockCommand, nextPeriod, nextPeriodText, formatLabel, formatBreak, handsOver, handOverOf, coverLayer, howOver, ARMS, spotifySays, accountOf,
  tr, languageOf, setLanguage, told, toldRefusal } = createRequire(import.meta.url)('../app.js');

// The name is changed in names.js alone (#254), but for the files that others read as they are: they say the same.
const NAMES = createRequire(import.meta.url)('../names.js');
const repo = new URL('../../../', import.meta.url), text = f => fs.readFileSync(new URL(f, repo), 'utf8');
const manifest = JSON.parse(text('clients/ovcp-web/app.webmanifest'));
assert.deepEqual([manifest.name, manifest.short_name], [NAMES.web, NAMES.product], 'app.webmanifest');
assert.ok(text('packaging/ovdj-desktop.desktop').includes(`\nName=${NAMES.desktop}\n`), 'ovdj-desktop.desktop');
// every name the page asks for is there
for (const [, n] of text('clients/ovcp-web/index.html').matchAll(/data-name="(\w+)"/g)) assert.ok(NAMES[n], n);
// RW-04: what a press plays, past the songs whose files are gone (#217).
assert.equal(nextUp({ background: null, waiting: [] }), null);
assert.deepEqual(nextUp({ background: { clip: 'a' }, waiting: [{ clip: 'b', missing: true }] }), { clip: 'a', label: '', gone: false });
assert.deepEqual(nextUp({ background: { clip: 'a', missing: true }, waiting: [{ clip: 'b' }] }), { clip: 'b', label: 'Skips 1 missing', gone: true });
assert.deepEqual(nextUp({ background: { clip: 'a', missing: true } }), { clip: 'a', label: 'Missing', gone: true });

// RW-57: what a phone that comes by a QR code is called, and the code drawn (#764)
assert.deepEqual([['Mozilla/5.0 (iPhone; CPU iPhone OS 19_2 like Mac OS X)', 5], ['Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', 5], ['Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)', 0], ['Mozilla/5.0 (Linux; Android 16; K)', 5],
  ['Mozilla/5.0 (Windows NT 10.0; Win64; x64)', 0], ['curl', 0]].map(a => kindOf(...a)), ['iPhone', 'iPad', 'Mac', 'Android', 'Windows', 'Device']);
assert.match(qrSvg(['110', '001']), /viewBox="0 0 10 10".*d="M4 4h2v1h-2zM6 5h1v1h-1z"/);
// RW-58: a lane's plan in frames, and the commands of Queue (#803), as OV DJ Desktop's tst_ovcpviews.cpp and tst_ovcprules.cpp have them
{
  const e = (clip, more) => ({ clip, ...more }), auto = { auto: true, mix: 2000 };
  const lane = { played: [e('b', auto), e('a')], foreground: null, background: e('c'), waiting: [e('d', auto), e('e')] };
  const mixes = laneMixes(lane), says = l => laneMixes(l).map(m => m.st + m.songs.map(s => s.clip).join('')).join(' ');
  assert.equal(says(lane), 'xab ncd we');
  assert.equal(planMove('1-60', mixes, 1, '1-60', mixes, 3), 'MOVE 1-60 PLAN 3 4 COUNT 2');
  assert.equal(planMove('1-60', mixes, 0, '1-60', mixes, 3), 'MOVE 1-60 PLAN 1 4 COUNT 2');
  assert.equal(planMove('1-60', mixes, 2, '1-60', mixes, 0), 'MOVE 1-60 PLAN 5 1');
  assert.deepEqual([planMove('1-60', mixes, 1, '1-60', mixes, 1), planMove('1-60', mixes, 1, '1-60', mixes, 2), planMove('1-60', mixes, 9, '1-20', [], 0)], [null, null, null], 'where it is');
  assert.equal(planMove('1-60', mixes, 1, '1-20', mixes, Infinity), 'MOVE 1-60 PLAN 3 6 COUNT 2 TO 1-20');
  assert.equal(planMove('1-60', mixes, 2, '1-20', [], 0), 'MOVE 1-60 PLAN 5 1 TO 1-20');
  assert.deepEqual([planTake('1-60', mixes, 1), planTake('1-60', mixes, 2)], ['CLEAR 1-60 PLAN 3 COUNT 2', 'CLEAR 1-60 PLAN 5']);
  assert.deepEqual([planAdd('goals/my song', '1-60', mixes, 0), planAdd('a', '1-60', mixes, 2), planAdd('a', '1-60', [], Infinity)], ['LOADBG 1-60 "goals/my song" PLAN 1', 'LOADBG 1-60 a PLAN 5', 'LOADBG 1-60 a PLAN 1']);
  // what plays is not touched; what is left of its mix comes first, and the one after it is next
  const on = { ...lane, played: [], foreground: e('a'), background: e('b', auto), waiting: [e('c'), e('d')] };
  assert.equal(says(on), 'pab nc wd');
  assert.deepEqual([planTake('1-60', laneMixes(on), 0), planMove('1-60', laneMixes(on), 0, '1-20', [], 0)], [null, null]);
  // by their places when it plays in another order; a preview, or one played once, is no song of the lane
  assert.equal(says({ played: [e('b', { place: 2 })], background: e('c', { place: 3 }), waiting: [e('a', { place: 1 })] }), 'wa xb nc');
  assert.equal(says({ ...on, foreground: e('z', { once: true }), suspended: null, background: e('c'), waiting: [] }), 'nc');
}
// RW-68: what was asked to be paired with is asked again with the same ID until there is an answer (#1024)
{
  const Asking = createRequire(import.meta.url)('../asking.js'), kept = {}, sent = [];
  const store = { getItem: k => kept[k] || null, setItem: (k, v) => { kept[k] = v; }, removeItem: k => { delete kept[k]; } };
  let now = 0;
  const made = () => new Asking((cmd, id) => new Promise((yes, no) => sent.push({ cmd, id, yes, no })), 55000, store, () => now);
  const PIN = 'PAIR 123456 Phone', LINK = 'PAIR K7QM2XWD9RTB4HNC iPhone', bad = { code: 403 }, good = { code: 201 };
  let a = made();
  // a press and the connection that is back, at once: one line, and both hear of it
  const both = [a.ask(PIN), a.ask(PIN)];
  await null;
  assert.equal(sent.length, 1);
  sent[0].yes(bad);
  assert.deepEqual(await Promise.all(both), [bad, bad]);
  assert.deepEqual([a.late, Object.keys(kept)], ['', []], 'answered');
  // the connection ends, and the page is loaded anew: the same ID. After an answer it is another
  const lost = a.ask(PIN);
  sent[1].no(new Error('gone'));
  await assert.rejects(lost);
  a = made();
  assert.equal(a.late, PIN);
  const again = a.ask(a.late);
  assert.equal(sent[2].id, sent[1].id);
  assert.notEqual(sent[1].id, sent[0].id);
  assert.match(sent[1].id, /^[0-9a-f]{32}$/);
  // another PIN waits for the one under way, and is not sent when that one let it in
  const other = a.ask('PAIR 654321 Phone');
  sent[2].yes(good);
  assert.deepEqual([await again, await other, sent.length], [good, good, 3]);
  // no answer for a minute: a PIN is given up, and a QR code's may still be good
  for (const [cmd, code] of [[PIN, ''], [LINK, 'K7QM2XWD9RTB4HNC']]) {
    now = 0;
    const p = a.ask(cmd);
    sent.at(-1).no(new Error('gone'));
    await assert.rejects(p);
    now = 54999; assert.equal(a.late, cmd);
    now = 55000; assert.deepEqual([a.late, a.forget(), a.forget()], ['', code, '']);
  }
}
// RW-50: a kit's network (#641)
assert.deepEqual([wrongOwn('Rink', 'goal-horn-27'), wrongOwn('', 'goal-horn-27'), wrongOwn('å'.repeat(17), 'goal-horn-27'), wrongOwn('a;b', 'goal-horn-27'), wrongOwn('Rink', 'short'), wrongOwn('Rink', 'lösenord1')].map(w => w.split(' ')[1] || ''),
  ['', 'name', 'name', 'name', 'password', 'password']);
assert.equal(networkCommand('OWN', 'Norrvik Music', 'goal-horn-27', 'SE'), 'NETWORK OWN "Norrvik Music" goal-horn-27 COUNTRY SE');
assert.equal(networkCommand('JOIN', 'Guest', '', ''), 'NETWORK JOIN Guest');
// RW-56: Setup › Spotify (#733)
{
  const box = { state: 'ready', user: 'Robin', device: 'Bench tablet', keep: false, app: 'x' }, says = (s, me) => { const x = spotifySays(s, me); return [x.now, x.more, x.mine, x.holds, x.login]; };
  assert.deepEqual(says(box, 'Bench tablet'), ["Spotify: Robin's account", "This device's Spotify", true, true, false]);
  assert.deepEqual(says(box, 'Desk'), ["Spotify: Robin's account", 'Logged in from Bench tablet', false, true, false]);
  assert.equal(says(box, null)[2], false, 'not paired: nobody\'s');
  assert.deepEqual(says({ ...box, keep: null, device: null }, null), ["Spotify: Robin's account", '', true, true, false], 'a laptop: everybody\'s');
  assert.deepEqual(says({ state: 'out', device: null, keep: false, text: 'Logged out: Bench tablet was away for 4 hours.' }, 'Desk'), ['Not logged in', 'Logged out: Bench tablet was away for 4 hours.', false, false, true]);
  assert.deepEqual(says({ state: 'out', device: 'Bench tablet', keep: true }, 'Bench tablet').slice(2), [true, true, true], 'kept, and waits');
  assert.deepEqual(says({ state: 'login', device: 'Bench tablet', keep: false }, 'Desk'), ['Bench tablet is logging in to Spotify', '', false, false, true]);
  assert.deepEqual([accountOf('spotify:track:1', box), accountOf('goals/a', box), accountOf('spotify:track:1', { state: 'out', user: null }), accountOf('spotify:track:1', null)], ["Robin's account", '', '', '']);
}
// RW-63: what the arena hears (#844), as OV DJ Desktop's tst_landscape.cpp has it
{
  const { Landscape, Meter, BANDS, LOW } = createRequire(import.meta.url)('../sound.js');
  const tone = (band, v) => Array.from({ length: BANDS }, (_, i) => i === band ? v : 0), flat = v => Array(BANDS).fill(v);
  const l = new Landscape();
  l.hear(1, tone(10, 80)); l.hear(2, tone(20, 50));
  assert.equal(l.step(), true);
  assert.deepEqual([l.rows[0][10], l.rows[0][20]], [80, 50], 'the channels are one');
  l.hear(1, tone(10, 30)); l.step();
  assert.deepEqual([l.rows[0][10], l.rows[1][10], l.rows.length], [30, 80, 44], 'the newest is in front');
  l.hear(1, [1, 2, 3]); l.step();
  assert.equal(l.rows[0][10], 30, 'another number of bands: not ours');
  let n = 0;
  while (l.step() && ++n < 200);
  assert.ok(n > 40 && n < 60 && !l.moving, 'flat when nothing comes: ' + n);
  const reds = (v, light) => {
    const s = new Landscape(), W = 300, H = 120, px = new Uint8ClampedArray(W * H * 4); let red = 0;
    s.hear(1, flat(v)); s.step(); s.picture(px, W, H, 1, light);
    for (let i = 0; i < px.length; i += 4) if (px[i + 3] > 100 && px[i] > 180 && px[i + 1] < 120) red++;
    return red;
  };
  for (const light of [false, true]) { assert.ok(reds(95, light) > 100, 'loud is red'); assert.equal(reds(40, light), 0, 'soft is not'); }
  const m = new Meter();
  assert.equal(m.text, '–');
  m.hear(-13.84, -4, 0);
  assert.deepEqual([m.text, m.peak, m.top], ['−13.8', -4, -4]);
  m.hear(-14, -20, 1000); m.tick(1000);
  assert.deepEqual([m.peak, m.top], [-20, -4], 'the highest is held');
  m.hear(-14, -20, 2500); m.tick(2500);
  assert.equal(m.top, -12, 'a second after the hold: 8 dB lower');
  m.hear(-14, -20, 3500); m.tick(3500);
  assert.equal(m.top, -20, 'never under the peak now');
  m.tick(3900);
  assert.deepEqual([m.text, m.peak], ['–', LOW], 'not renewed: over');
  m.tick(10000);
  assert.deepEqual([m.top, m.moving], [LOW, false]);
}
// RW-67: where the source is (#991)
{
  const F = createRequire(import.meta.url)('../free.js'), own = 'packaging/kit/YOUR-OWN.md';
  assert.deepEqual(F.says(null), { box: false, source: F.ours, own: '' }, 'no box: the project');
  assert.deepEqual(F.says({ running: '1.0.1', source: 'https://github.com/a/b/tree/v1.0.1' }), { box: true, source: 'https://github.com/a/b/tree/v1.0.1', own: `https://github.com/a/b/blob/v1.0.1/${own}` });
  assert.deepEqual(F.says({ source: 'https://example.org/mine.tar' }), { box: true, source: 'https://example.org/mine.tar', own: `${F.ours}/blob/main/${own}` }, 'another place than GitHub');
  for (const source of [undefined, '', 'javascript:alert(1)', 'https://a b']) assert.equal(F.says({ source }).source, '', String(source));
}
// RW-53: how Engine is (#737), as OV DJ Desktop's tst_enginehealth.cpp has it
{
  const H = createRequire(import.meta.url)('../health.js'), T0 = Date.UTC(2026, 11, 30, 20, 5), clock = ms => new Date(ms).toISOString().slice(11, 16);
  const fill = (s, v = {}) => s.replace(/\{(\w+)\}/g, (all, k) => k in v ? v[k] : all), view = (m, game = false) => H.view(m, { game, tr: fill, site: s => ({ profixio: 'Profixio' })[s], clock });
  const now = (more = {}) => ({ is: 'ok', says: [{ text: 'Everything is fine' }], memory_mb: 3792, disk_mb: [21400, 29000], power: 'ok', outputs: [{ channel: 1, name: 'Play! 3', state: 'ok' }, { channel: 2, name: 'Play! 3', state: 'ok' }, { channel: 'PFL', name: 'USB', state: 'ok' }],
    devices: [{ name: 'Desk', by: 'cable', signal: null, delay: .6 }, { name: 'Phone', by: 'wifi', signal: -78, delay: 48.2 }], ...more });
  assert.equal(H.take(null, { at: 1, now: now(), point: {} }, T0), null, 'what is new says nothing without what was');
  let m = H.take(null, { at: 7200000, limits: { temp: [70, 80], site: [60] }, now: now({ wifi: { is: 'own', name: 'OV DJ' }, site: 'profixio' }), marks: [{ at: 5000000, for: 40000, what: 'output', name: 'Play! 3' }],
    hour: { every: 10000, temp: [54.8, 55.2], cpu: [20, 31], cpu_engine: [7, 7], memory: [50, 55], dropouts: [0, 0], site: [3, 11] }, game: { every: 60000, temp: [50, 51, 52], dropouts: [0, 1, 0] } }, T0);
  let v = view(m);
  const graph = is => v.graphs.find(g => g.is === is), use = is => v.uses.find(u => u.is === is);
  assert.deepEqual([v.top.title, v.top.text], ['Everything is fine', '55 °C, no dropouts in the last hour, 2 devices, the live data is 11 s old']);
  assert.deepEqual(v.times, ['19:05', '19:20', '19:35', '19:50', '20:05']);
  assert.deepEqual([graph('temp').value, graph('temp').ticks, graph('temp').limits[1].text, graph('site').unit, graph('press').empty], ['55', [40, 60, 90], 'Slows down, 80 °C', 's · Profixio', 'No song started by a press in the last hour']);
  assert.deepEqual([use('memory').unit, use('disk').name, use('disk').value, use('power').value, use('fan'), use('cpu_spotify')], ['% of 4 GB', 'Card', '21', 'Good', undefined, undefined]);
  assert.deepEqual([v.outputNote, v.outputs[1].name, v.outputs[0].gaps.length], ['Play! 3 was lost 19:28, back after 40 s', 'Headphones', 1]);
  assert.deepEqual([v.devices.map(d => d.text), v.devices[1].value, v.wifi.rows[1].value], [['Cable', 'Wi-Fi · weak'], '49', '1']);
  v = view(m, true);
  assert.deepEqual([graph('temp').points.length, v.times[0], graph('dropouts').points], [3, '19:55', [0, 1, 0]], 'ten minutes at the least');
  // what is new is added, with the marks that end, and no longer than an hour
  m = H.take(m, { at: 7210000, limits: {}, now: now({ is: 'warn', says: [{ text: 'Hot: 72 °C', do: 'Give Engine more air.' }, { text: '2 dropouts in the last minute' }] }), point: { temp: 72.4, press: 46, dropouts: 2 }, marks: [{ at: 7205000, for: null, what: 'output', name: 'Play! 3' }] }, T0);
  v = view(m);
  assert.deepEqual([v.top.title, v.top.text, graph('press').points, graph('dropouts').value], ['Hot: 72 °C · 2 dropouts in the last minute', 'Give Engine more air.', [null, null, 46], '2']);
  assert.match(v.outputNote, /has been lost since/);
  assert.equal(m.hour.site.at(-1), null, 'not known now');
  m = H.take(m, { at: 7220000, limits: {}, now: now(), point: { temp: 60 }, marks: [{ at: 7205000, for: 9000, what: 'output', name: 'Play! 3' }] }, T0);
  assert.deepEqual([m.marks.length, view(m).outputNote.endsWith('back after 9 s'), H.old(m)], [2, true, false]);
  for (let i = 1; i < 400; i++) m = H.take(m, { at: 7220000 + i * 10000, limits: {}, now: now(), point: { temp: 60 } }, T0);
  v = view(m);
  assert.deepEqual([graph('temp').points.length, graph('dropouts').points.length, H.old(m)], [360, 60, true]);
  // two channels on one sound card are one row (#744)
  m.now.outputs[1].state = 'lost';
  assert.deepEqual(view(m).outputs.map(o => [o.name, o.value]), [['Play! 3', 'Lost'], ['Headphones', 'Ready']]);
  // names are text, never markup
  m.now.devices[0].name = '<img src=x>';
  assert.ok(!H.html(view(m), 300, fill).includes('<img'));
  const g = graph('temp');
  assert.deepEqual([H.nearest(g, v, 300, 292), H.nearest(g, v, 300, -500)], [359, -1]);
  assert.match(H.said(g, v, 300, 359, clock), /20:05 · 60 °C/);
  // a device may be called anything, also what JavaScript has on every object (#779)
  const odd = ['constructor', 'toString', '__proto__'], calls = delay => now({ devices: odd.map(name => ({ name, by: 'cable', signal: null, delay })) });
  let o = H.take(null, { at: 1, now: calls(3), hour: { every: 10000 } }, T0);
  o = H.take(o, { at: 10001, now: calls(5), point: {} }, T0);
  assert.deepEqual(view(o).devices.map(d => [d.name, d.value, d.points.slice(-2)]), odd.map(name => [name, '5', [3, 5]]));
  // a laptop on a venue's Wi-Fi
  v = view(H.take(null, { at: 7200000, limits: {}, now: { is: 'ok', says: [{ text: 'Everything is fine' }], disk_mb: [100000, 500000], outputs: [], devices: [], wifi: { is: 'venue', name: 'Arena' } }, hour: { every: 10000, cpu: [12], dropouts: [0], signal: [-55] }, game: { every: 60000 },
    marks: [{ at: 6500000, for: 50000, what: 'network', name: 'Arena' }] }, T0));
  assert.deepEqual([graph('temp'), graph('site'), use('disk').name, use('power'), v.wifi.rows[0].unit, v.wifi.rows[1].value, v.wifi.note], [undefined, undefined, 'Disk', undefined, 'drop', 'Good', 'Last dropped 19:53, back after 50 s']);
}
// RW-51: who scored? (#688)
const list = [{ number: 17, clip: 'a' }, { number: 1, clip: 'b' }, { number: 9, clip: 'c' }];
const goal = (params, more = {}) => [{ script: 'hand-over', on: true }, { script: 'goal-song', on: true, params: { home: '1-60', home_players: list, ...params }, ...more }];
const asked = whoScored(goal({}), {}, {}, '1-60');
assert.deepEqual([asked.wait, asked.side, asked.players.map(p => p.number)], [5000, 'home', [1, 9, 17]]);
assert.deepEqual([12, 0, 99].map(choose => whoScored(goal({ choose }), {}, {}, '1-60').wait).map(w => w >= 1000 && w <= 15000), [true, true, true]);
assert.equal(whoScored(goal({ choose: 12 }), {}, {}, '1-60').wait, 12000);
assert.equal(whoScored(goal({}), {}, {}, '1-50'), null, 'another shortcut');
assert.equal(whoScored(goal({}, { on: false }), {}, {}, '1-60'), null, 'off');
assert.equal(whoScored(goal({ home_players: [] }), {}, {}, '1-60'), null, 'nobody has a song');
assert.equal(whoScored(undefined, {}, {}, '1-60'), null);
const from = (adapter, state) => !!whoScored(goal({}), { matchdata: { adapter, state } }, {}, '1-60');
assert.deepEqual([from('ovr', 'ok'), from('genius', 'ok'), from('ovr', 'stale'), from('ovr', 'waiting'), from(null, null)], [false, false, true, true, true], 'a site that answers tells who');
assert.deepEqual([whoTyped(list, '1'), whoTyped(list, '17'), whoTyped(list, '9'), whoTyped(list, '2')], [{ number: 1, done: false }, { number: 17, done: true }, { number: 9, done: true }, null]);

// RW-29: what feeds the game time and the match data (#191), said by the server or, by an older one, not.
// RW-36: only an address that is one goes into the page's style.
assert.equal(coverLayer('https://i.scdn.co/image/ab12'), 'url("https://i.scdn.co/image/ab12") center/cover,');
for (const bad of [undefined, null, '', 'http://a/b', 'javascript:alert(1)', 'https://a/b") red;x:url("', 'https://a/b c', "https://a/'x"]) assert.equal(coverLayer(bad), '', String(bad));
assert.equal(coverLayer('data:image/jpeg;base64,AAAA/+=='), 'url("data:image/jpeg;base64,AAAA/+==") center/cover,');

const said = (adapter, state) => feedText(feedOf({ gametime: { adapter, state } }, {}, 'gametime'));
assert.deepEqual([said(null, null), said('ovr', 'ok'), said('ovr', 'waiting'), said('ovr', 'stale')],
  ['By hand', 'OVR', 'Waiting for OVR', 'No answer from OVR']);
// RW-48: the other sites (#467)
assert.deepEqual([said('profixio', 'ok'), said('genius', 'waiting'), said('genius', 'stale')], ['Profixio', 'Waiting for Genius Sports', 'No answer from Genius Sports']);
// RP-210
assert.deepEqual([said('gpio', 'ok'), said('gpio', 'waiting'), said('gpio', 'stale')], ['Scoreboard', 'No signal from the scoreboard', 'No signal from the scoreboard']);
assert.equal(feedOf({}, { on: true, connected: false }, 'gametime').adapter, 'off');
assert.deepEqual(feedOf({}, { on: true, connected: false }, 'matchdata'), { adapter: 'ovr', state: 'waiting' });
assert.equal(feedOf({}, {}, 'matchdata').adapter, 'off');

// As ovcp/src/line.rs splitting_quotes_and_escapes.
assert.deepEqual(split('PLAY 1-60  goals/x'), ['PLAY', '1-60', 'goals/x']);
assert.deepEqual(split('HELLO 0.1 "bench tablet"'), ['HELLO', '0.1', 'bench tablet']);
assert.deepEqual(split('X "a \\"b\\" \\\\ c\\nd"'), ['X', 'a "b" \\ c\nd']);
assert.deepEqual(split('X ""'), ['X', '']);
assert.equal(split('X "open'), null);
for (const p of ['goals/a', 'a b', 'say "hi"', 'back\\slash', '', 'two\nlines']) assert.deepEqual(split('X ' + quote(p)), ['X', p]);

const replies = [], events = [];
const f = new Framer(r => replies.push(r), (n, b) => events.push([n, b]));
// One message may hold several replies and events; a list ends with an empty line, even an empty list.
f.feed('RES w1 201 HELLO OK\r\n{"server":"OV DJ 0.1"}\r\n101 PLAY\r\n{"layer":"1-60"}\r\nRES w2 200 CLS OK\r\ngoals/a 10000\r\ngoals/b 1\r\n\r\n');
f.feed('RES w3 200 CLS OK\r\n\r\nRES w4 202 PLAY OK\r\nRES w5 404 MATCH ERROR\r\nRES w6 400 ERROR\r\nFOO bar\r\n');
// A line split over two messages.
f.feed('101 MAT'); f.feed('CH\r\n{"id":"x","read":true}\r\n');
assert.deepEqual(replies.map(r => [r.req, r.code, r.ok]), [['w1', 201, true], ['w2', 200, true], ['w3', 200, true], ['w4', 202, true], ['w5', 404, false], ['w6', 400, false]]);
assert.equal(replies[0].line, '{"server":"OV DJ 0.1"}');
assert.deepEqual(replies[1].list, ['goals/a 10000', 'goals/b 1']);
assert.deepEqual(replies[2].list, []);
assert.equal(replies[5].line, 'FOO bar');
assert.deepEqual(events, [['PLAY', { layer: '1-60' }], ['MATCH', { id: 'x', read: true }]]);
// Stop and Announce act on every channel, so a song on the Crowd SFX lane (channel 2) is stopped and ducked too.
// STOP takes one lane (#36): Fade out stops each sounding or covered lane, the lowest layer first, so a covered
// lane (the break music under a goal song) is gone before the goal song stops and never comes back in between.
const chans = { 1: { duck: 1 }, 2: { duck: 1 } };
assert.deepEqual(stopCommands(chans), [], 'nothing sounds: nothing to stop');
const fg = { clip: 'x', position: 0, paused: false };
const playing = { 1: { duck: 1, layers: {
  10: { foreground: null, suspended: null, background: { clip: 'i' } },
  20: { foreground: null, suspended: fg },
  60: { foreground: fg, suspended: null },
  100: { foreground: { ...fg, paused: true }, suspended: null } } },
  2: { duck: 1, layers: { 10: { foreground: fg, suspended: null }, 20: { foreground: { ...fg, alongside: true }, suspended: null } } } };
assert.deepEqual(stoppableLanes(playing), ['1-20', '1-60', '1-100', '2-10', '2-20'], 'numeric order, covered, paused and alongside lanes too, not a cued one');
assert.deepEqual(stoppableLanes({ 1: { layers: { 60: { foreground: null, suspended: null, delay: 500 } } } }), ['1-60'], 'the pause before a song that starts by itself');
assert.deepEqual(stoppableLanes({ 1: { layers: { 60: { foreground: null, suspended: null, coming: 'spotify:track:x' } } } }), ['1-60'], 'a Spotify song on its way');
assert.deepEqual(stopNowCommands({ 1: { layers: { 10: { foreground: null }, 20: { foreground: null, started: true } } } }), ['STOP 1-20 MIX 0'], 'a song that has just begun, before the lanes are read again');
assert.deepEqual(stopCommands(playing), ['STOP 1-20 MIX 800', 'STOP 1-60 MIX 800', 'STOP 1-100 MIX 800', 'STOP 2-10 MIX 800', 'STOP 2-20 MIX 800']);
assert.equal(anyDucked(chans), false);
assert.deepEqual(announceCommands(chans, 20), ['MIXER 1 DUCK 0.20 300', 'MIXER 2 DUCK 0.20 300']);
assert.equal(anyDucked({ 1: { duck: 1 }, 2: { duck: 0.2 } }), true, 'one ducked channel counts');
assert.deepEqual(announceCommands({ 1: { duck: 1 }, 2: { duck: 0.2 } }, 20), ['MIXER 1 DUCK 1.0 800', 'MIXER 2 DUCK 1.0 800']);
// A tap on a playing pad stops it; on a covered, paused, cued or empty pad it plays.
assert.equal(padCommand('playing', '2-10'), 'STOP 2-10 MIX 800');
assert.equal(padCommand('playing', '1-60'), stopCommands(playing)[1], 'a tap stops as Fade out does');
for (const st of ['suspended', 'cued', 'empty']) assert.equal(padCommand(st, '1-60'), 'PLAY 1-60');
assert.equal(padCommand('cued', '2-10'), 'PLAY 2-10', 'RW-24 a sound effect is played as any other');
// RW-20: the second half of a double tap (#902)
for (const plays of [true, false]) assert.deepEqual([tappedTwice(undefined, 5), ...[0, 999, 1000].map(now => tappedTwice({ at: 0, plays }, now, 'cued'))], [false, true, true, false], 'stopped too (#965)');
// the connection was lost: what did not get through is pressed again at once, and what did is a double tap as ever (#980)
assert.deepEqual([[true, 'cued'], [true, 'playing'], [false, 'playing'], [false, 'cued']].map(([plays, st]) => tappedTwice({ at: 0, plays, lost: true }, 500, st)), [false, true, false, true]);

// RW-45: how a press would go over from what is heard, as OvcpGame::howOver on the desk.
{
  const on = foreground => ({ 1: { layers: { 20: { foreground }, 60: { foreground: null } } }, 2: { layers: { 10: { foreground: null } } } });
  const plays = on({ clip: 'x' }), beat = { kind: 'beat', beats: 8, lanes: ['1-60'] };
  assert.equal(howOver({ kind: 'cut' }, plays, '1-60', 'cued'), null);
  assert.equal(howOver(undefined, plays, '1-60', 'cued'), null);
  assert.equal(howOver({ kind: 'crossfade', length: 4000 }, plays, '1-60', 'cued'), 'crossfade');
  assert.equal(howOver(beat, plays, '1-60', 'cued'), 'beat');
  assert.equal(howOver({ ...beat, lanes: [] }, plays, '1-60', 'cued'), 'crossfade', 'where the songs cannot meet');
  for (const [addr, st] of [['1-20', 'playing'], ['1-60', 'empty'], ['2-10', 'cued']]) assert.equal(howOver(beat, plays, addr, st), null, addr + st);
  for (const f of [{ paused: true }, { alongside: true }, { preview: true }]) assert.equal(howOver(beat, on({ clip: 'x', ...f }), '1-60', 'cued'), null);
  assert.deepEqual(Object.values(ARMS), ['TRANSITION ARM CUT', 'TRANSITION ARM CROSSFADE 4000', 'TRANSITION ARM BEAT 8']);
}

// RW-34 Hand over (#220): which lane goes over to another at a press, and what is said of how.
{
  const set = (home, rest = { background: { clip: 'b' } }, away = {}) =>
    ({ 1: { layers: { 20: { name: 'Break music', ...rest }, 50: away, 60: { name: 'Home goal', foreground: { clip: 'a' }, ...home } } } });
  const beat = { then: { lane: '1-20', beat: 8 }, match: 'ON' }, cut = { then: { lane: '1-20', mix: 0 } };
  const h = handsOver(set(beat));
  assert.deepEqual([h.can, h.addr, h.to, h.name, h.onBeat, h.says], [true, '1-60', '1-20', 'Break music', true, 'To Break music, on the beat']);
  const says = home => handsOver(set(home)).says;
  assert.equal(says({ ...beat, match: 'TEMPO' }), 'To Break music, a crossfade: tempos too far apart');
  assert.equal(says({ ...beat, match: 'NO BEATS' }), 'To Break music, a crossfade: no beats known');
  assert.equal(says({ ...beat, match: 'SPOTIFY' }), 'To Break music, a crossfade: from Spotify');
  assert.equal(says({ then: beat.then }), 'To Break music, on the beat if the songs fit');
  assert.equal(says({ then: { lane: '1-20', mix: 4000 } }), 'To Break music, a crossfade');
  assert.equal(says(cut), 'To Break music, at once');
  assert.deepEqual([handsOver({}).can, handsOver({}).says], [false, 'Nothing plays']);
  assert.deepEqual([handsOver(set({})).can, says({})], [false, 'No hand-over set']);
  assert.deepEqual([handsOver(set(beat, {})).can, handsOver(set(beat, {})).says], [false, 'Break music has no song to play']);
  assert.equal(handsOver(set(beat, { background: { clip: 'b', missing: true } })).can, false);
  assert.equal(handsOver(set(beat, { suspended: { clip: 'b' } })).can, true);
  for (const f of [{ clip: 'a', paused: true }, { clip: 'a', preview: true }, null]) assert.equal(handsOver(set({ ...beat, foreground: f })).can, false);
  assert.equal(handsOver(set({ ...cut, foreground: null, delay: 500 })).can, true);
  assert.equal(handsOver(set(beat, undefined, { foreground: { clip: 'c' }, ...cut })).addr, '1-60', 'the one on top');
  assert.equal(handsOver(set({}, undefined, { foreground: { clip: 'c' }, ...cut })).addr, '1-50', 'one below it only when that has none');
  assert.equal(handOverOf('1-20', set(beat)), null);
}

// RW-21 No channels (no default.toml, #47) or no lanes: the screen says so instead of an empty page.
assert.equal(setupNote({}), 'No buses set up — see default.toml where Engine runs');
assert.equal(setupNote(undefined), 'No buses set up — see default.toml where Engine runs');
assert.equal(setupNote({ 1: { layers: {} }, 2: {} }), 'No shortcuts set up yet', 'operator words: shortcuts, not lanes');
assert.equal(setupNote({ 1: { layers: {} }, 3: { layers: { 10: {} } } }), null, 'a lane on channel 3 is enough');

// New game: the pads as they are, from the first song of each.
assert.equal(newGameCommand(), 'SESSION RESTART');
// Only read marks go again by themselves after a reconnect; music commands wait for the operator.
assert.ok(resendsItself('MATCH READ "3152-penalty-HAM"') && resendsItself('MATCH UNREAD x'));
// pressed again, a stop is a new press (#880); a song, a goal or an automation is the same one
for (const c of ['STOP 1-60 MIX 0', 'PAUSE 1-20', 'RESUME 1-20', 'MIXER 1 DUCK 0.20 300']) assert.ok(sentAnew(c), c);
for (const c of ['PLAY 1-60', 'AUTOMATION RUN 1', 'MATCH SET HOME 2', 'MIXER 1 OUTPUT 2 MUTE OFF', 'TRANSITION CUT']) assert.ok(!sentAnew(c), c);
assert.ok(stopLanded(undefined) && stopLanded({ foreground: null, suspended: null, background: { clip: 'a' } }));
assert.ok(!stopLanded({ foreground: { paused: false } }) && !stopLanded({ suspended: {} }) && !stopLanded({ delay: 2 }) && !stopLanded({ started: true }));
assert.ok(!stopLanded({ foreground: { paused: true } }), 'a paused song is still to be stopped');
assert.ok(stopLanded({ hold: true, foreground: { paused: true } }) && !stopLanded({ hold: true, foreground: { paused: false } }), 'it waits where it was stopped: a second stop would end it');
{
  const held = { hold: true, foreground: { paused: true } }, plays = { hold: true, foreground: { paused: false } }, empty = { foreground: null };
  assert.deepEqual([plays, held, empty, undefined].map(stopShows), ['stopped', 'gone', '', '']);
  assert.ok(stopShown('stopped', held) && stopShown('stopped', empty) && !stopShown('stopped', plays));
  assert.ok(stopShown('gone', empty) && !stopShown('gone', held), 'a stop of a song that waits has arrived when the song is gone');
  assert.ok(!stopShown('', empty), 'nothing to see: it stays to be pressed again');
}
for (const c of ['PLAY 1-60', 'STOP 1-60 MIX 0', 'STOP 1-60 MIX 800', 'PAUSE 1-20', 'MIXER 1 DUCK 0.20 300', 'MATCH SET HOME 2', 'SESSION NEW']) assert.ok(!resendsItself(c), c);
// Stop now cuts every sounding or covered lane, without a fade, the lowest first.
assert.deepEqual(stopNowCommands(playing), ['STOP 1-20 MIX 0', 'STOP 1-60 MIX 0', 'STOP 1-100 MIX 0', 'STOP 2-10 MIX 0', 'STOP 2-20 MIX 0']);
assert.deepEqual(stopNowCommands({ 1: {}, 2: {} }), []);
assert.deepEqual(stopNowCommands({ 1: { layers: {} }, 2: { layers: { 20: { foreground: null }, 10: { foreground: null } } } }), ['STOP 2-10 MIX 0'], 'what still fades out (#280)');

// RW-24 (#264): the channels are the groups; a new sound effect goes in the second, over the lanes there.
assert.deepEqual(groupsOf({ 10: {}, 2: { name: 'Effects' }, 1: { name: 'Music' } }), [{ ch: 1, name: 'Music' }, { ch: 2, name: 'Effects' }, { ch: 10, name: 'Bus 10' }]);
assert.equal(groupsOf({ 3: { name: 'Channel 3' } })[0].name, 'Bus 3', 'as the server calls one without a name of its own (#314)');
assert.deepEqual(groupsOf(undefined), []);
assert.equal(groupsOf({ 3: { name: 'Channel 3' } })[0].name, 'Bus 3', 'as the server calls one without a name of its own (#314)');
assert.equal(nextEffectAddr({ 1: { layers: { 60: {} } }, 2: { layers: { 10: {}, 40: {} } } }), '2-50');
assert.equal(nextEffectAddr({ 1: {}, 3: {} }), '3-10');
assert.equal(nextEffectAddr({ 1: { layers: { 10: {} } } }), null, 'one group: no place for them');

// RW-22 Game types (#49): the preview from the server's GAMETYPE CHECK answer, a file name to save as, a refusal's reason.
const gt = { name: 'F10 poolspel', description: 'Pool play', lanes: [{ lane: '1-20', name: 'Match music', icon: 'music', color: '#a99cf0' }, { lane: '1-40', name: 'Signal'}] };
const plan = { name: 'F10 poolspel', description: 'Pool play', added: [{ lane: '1-40', name: 'Signal' }], replaced: [{ lane: '1-20', name: 'Match music', was: 'Break music' }],
  removed: [{ lane: '1-60', name: 'Home goal' }], missing: [{ lane: '1-20', clip: 'pause/organ' }], playing: [] };
assert.deepEqual(gameTypePreview(gt, plan), { name: 'F10 poolspel', description: 'Pool play',
  after: [{ name: 'Match music', icon: 'music', color: '#a99cf0' }, { name: 'Signal', icon: null, color: null}],
  gone: ['1-60', '1-20'], missing: ['Match music: pause/organ'], mustStop: false });
assert.equal(gameTypePreview(gt, { ...plan, playing: ['1-60'] }).mustStop, true, 'the music must stop first');
assert.deepEqual(gameTypePreview(gt, { ...plan, replaced: [{ lane: '1-20', name: 'Match music', was: 'Match music' }] }).gone, ['1-60'], 'the same pad again is not gone');
assert.equal(gameTypeFile('F10 poolspel – Höst'), 'f10-poolspel-host.json');
assert.equal(gameTypeFile('  '), 'game-type.json');
// #453, #910: every game type has Swedish names, and one for each of its lanes
for (const g of JSON.parse(text('clients/ovcp-web/gametypes/index.json'))) {
  const file = JSON.parse(text('clients/ovcp-web/gametypes/' + g.file)), sv = gameTypeIn(file, g, 'sv');
  assert.ok(g.sv, g.file);
  assert.deepEqual(Object.keys(g.sv.lanes).sort(), file.lanes.map(l => l.lane).sort(), g.file);
  assert.ok(g.sv.name && g.sv.description && g.sv.about, g.file);
  assert.deepEqual(sv.lanes.map(l => l.name), file.lanes.map(l => g.sv.lanes[l.lane]));
  assert.deepEqual(gameTypeIn(file, g, 'en'), file);
}
assert.equal(refusalReason({ code: 403, text: 'GAMETYPE ERROR lane 1-20 ("Break music"): "color" must be a colour like #4a7bd0, not "red"' }),
  'lane 1-20 ("Break music"): "color" must be a colour like #4a7bd0, not "red"');
assert.equal(refusalReason({ code: 401, text: 'GAMETYPE ERROR channel 3 is not in this server\'s setup (default.toml)' }), 'channel 3 is not in this server\'s setup (default.toml)');
// RW-07 The sound of a sound effect: its cue, else the last it played (Played is newest first), else what plays.
assert.equal(laneSound({ background: { clip: 'sfx/goal-horn' }, played: [{ clip: 'sfx/a' }] }), 'sfx/goal-horn');
assert.equal(laneSound({ background: null, played: [{ clip: 'sfx/air horn' }, { clip: 'sfx/a' }] }), 'sfx/air horn');
assert.equal(laneSound({ foreground: { clip: 'sfx/a' } }), 'sfx/a');
assert.equal(laneSound(null), null);
// RW-08: every lane operation in one place.
// #36: LOADBG adds to a lane (no QUEUE); CLEAR lane n takes entry n off (1 is the cue); REPLACE swaps the cue.
assert.equal(addToLane('1-60', 'goals/a b'), 'LOADBG 1-60 "goals/a b"');
assert.equal(removeFromLane('1-60', 2), 'CLEAR 1-60 2');
assert.equal(cueOnLane('2-20', 'sfx/x'), 'LOADBG 2-20 sfx/x REPLACE');
// RW-05: the pads get 44 to 245 px a row, on a phone at least 84; low ones are drawn on a line.
// RW-65: a link in the Queue's library, and all its songs on a shortcut (#922)
assert.deepEqual(['https://open.spotify.com/playlist/x', ' spotify:album:x', 'HTTP://x', 'spotify', 'http'].map(isLink), [true, true, true, false, false]);
assert.deepEqual(planAddAll(['spotify:track:a', 'b c'], '1-50', [], Infinity), ['LOADBG 1-50 spotify:track:a PLAN 1', 'LOADBG 1-50 "b c" PLAN 2']);
assert.deepEqual(planAddAll(['a', 'b'], '1-50', [{ first: 0, songs: [1, 2] }, { first: 2, songs: [3] }], 1), ['LOADBG 1-50 a PLAN 3', 'LOADBG 1-50 b PLAN 4']);
assert.equal(linkSays({ code: 404, text: 'STREAMING ERROR only yours', refusal: 'refused.spotify_not_yours' }, { state: 'ready' }), 'Only yours.');
assert.equal(linkSays({ code: 503, text: 'STREAMING FAILED x' }, { state: 'out' }), 'Log in to Spotify first, in Setup › Spotify.');
assert.equal(linkSays({ code: 503, text: 'STREAMING FAILED x' }, { state: 'ready' }), 'Spotify does not answer now. Try again.');
assert.equal(linkSays({ code: 503, text: 'STREAMING FAILED x' }, { state: 'off' }), 'This OV DJ Engine has no Spotify.');
assert.deepEqual(padLayout(300, 2), { height: 300, low: false, mid: false });
assert.deepEqual(padLayout(1000, 2), { height: 2 * 245 + 12, low: false, mid: false });
assert.deepEqual(padLayout(300, 4), { height: 300, low: true, mid: false });
assert.deepEqual(padLayout(100, 5), { height: 5 * 44 + 4 * 8, low: true, mid: false }, 'no lower: they scroll');
assert.deepEqual(padLayout(100, 5, true), { height: 5 * 87 + 4 * 12, low: false, mid: false });
// #852: between low and whole the cover is smaller; Large text needs more height everywhere
assert.deepEqual([99, 100, 124, 125].map(h => padLayout(h, 1)).map(l => l.low ? 'low' : l.mid ? 'mid' : 'whole'), ['low', 'mid', 'mid', 'whole']);
assert.deepEqual([102, 103, 131, 132].map(h => padLayout(h, 1, false, 27, 17)).map(l => l.low ? 'low' : l.mid ? 'mid' : 'whole'), ['low', 'mid', 'mid', 'whole']);
assert.equal(padLayout(10, 1, false, 27, 17).height, 49);
assert.equal(padLayout(10, 1, true, 27, 17).height, 94);
// Remove in Media: the entry that was pressed, where it is now (#884)
assert.deepEqual(comingUp({ background: { clip: 'a' }, waiting: [{ clip: 'b' }] }), ['a', 'b']);
assert.deepEqual(comingUp({ background: null }), []);
for (const [was, now, n, is, why] of [['abc', 'abc', 2, 2, 'nothing changed'], ['abc', 'bc', 3, 2, 'the first has started'], ['abc', 'bc', 1, 0, 'it has started itself'],
  ['abc', 'abcb', 2, 2, 'the same song was added'], ['abcb', 'bcb', 2, 1, 'the first of two'], ['abcb', 'bcb', 4, 3, 'the last of two'], ['abc', 'bcd', 3, 2, 'started, and one added'],
  ['abc', 'cab', 3, 1, 'put in another order'], ['abcb', 'bacb', 2, 0, 'another order, and nobody can tell which'], ['abc', 'x', 2, 0, 'gone']])
  assert.equal(entryNow([...was], [...now], n), is, why);
// RW-10: the Game sheet's default: 5 event rows, 4 under 800 px.
assert.equal(sheetDefaultHeight(832), 300);
assert.equal(sheetDefaultHeight(816), 254);
assert.equal(sheetDefaultHeight(768), 208);
// RW-12: line-ups in read-out order (goalies, lines, coaches last), forwards before defence, keys by number.
const P = (number, position, line) => ({ number, first: 'A', last: 'B' + number, position, line });
const order = readoutOrder({ players: [P(5, 'D', 1), P(19, 'F', 1), P(30, 'G', null), P(14, 'F', 2), P(1, 'G', null), P(8, 'F', 1)],
  coaches: [{ role: 'Head coach', name: 'Tränarsson, Kalle' }] });
assert.deepEqual(order.map(g => g.label), ['GOALIES', 'LINE 1', 'LINE 2', 'COACHES']);
assert.deepEqual(order[0].rows.map(r => r.number), [30, 1]);
assert.deepEqual(order[1].rows.map(r => r.number), [19, 8, 5]);
assert.deepEqual(order[3].rows[0], { key: 'c0', number: null, name: 'Kalle Tränarsson', pos: 'Head coach' });
assert.equal(order[1].rows[0].key, '#19');
assert.deepEqual(readoutOrder(null), []);
assert.equal(personName('Domarsson, Anna'), 'Anna Domarsson');
assert.equal(personName('Anna Domarsson'), 'Anna Domarsson');
// RW-13: not published early; missing from 10 min before the start.
const now = new Date(2026, 11, 20, 18, 22).getTime();
const start = startOf('18:30', now);
assert.equal(start - now, 8 * 60000);
assert.equal(startOf('', now), null);
assert.equal(lineupState(null, start, now), 'missing');
assert.equal(lineupState({ players: [] }, startOf('18:40', now), now), 'pending');
assert.equal(lineupState(null, null, now), 'pending', 'no start time: never "missing"');
assert.equal(lineupState({ players: [P(1, 'G', null)] }, start, now), 'ready');
// The waveform is the same for the same song.
assert.deepEqual(waveBars('goals/a', 10), waveBars('goals/a', 10));
assert.ok(waveBars('goals/a', 50).every(h => h >= 18 && h <= 90));
// RW-25 The standby output (#60). Output 1 is the main one, the others standbys.
{
  const O = (output, name, state, muted) => ({ output, name, state, muted, error: state === 'ok' ? null : 'gone' });
  const SC = 'Scarlett 2i2 USB', PC = 'System default (Built-in Audio)';
  const chs = (a, b) => ({ 1: { outputs: [O(1, SC, a[0], a[1]), O(2, PC, b[0], b[1])] }, 2: { outputs: [O(1, SC, a[0], a[1]), O(2, PC, b[0], b[1])] } });
  assert.deepEqual(standbyPlan(chs(['ok', false], ['ok', true])), { lost: null, standby: null }, 'all well: nothing to say');
  assert.deepEqual(standbyPlan({ 1: { output: { state: 'lost' } } }), { lost: null, standby: null }, 'a server before #58: nothing offered');
  // The Scarlett is lost and the standby is ok: offered, both channels together, unmute first, then mute the lost one.
  const lost = standbyPlan(chs(['lost', false], ['ok', true])).lost;
  assert.deepEqual(lost, { from: SC, state: 'lost', error: 'gone', to: PC,
    cmds: ['MIXER 1 OUTPUT 2 MUTE OFF', 'MIXER 1 OUTPUT 1 MUTE ON', 'MIXER 2 OUTPUT 2 MUTE OFF', 'MIXER 2 OUTPUT 1 MUTE ON'] });
  // A standby that is missing or lost is not offered: the usual lost banner.
  for (const st of ['missing', 'lost', 'off']) {
    const p = standbyPlan(chs(['lost', false], [st, true])).lost;
    assert.equal(p.to, null, `a ${st} standby is not offered`); assert.deepEqual(p.cmds, []);
  }
  // No standby at all.
  assert.equal(standbyPlan({ 1: { outputs: [O(1, SC, 'lost', false)] } }).lost.to, null);
  // what is said of it (#915)
  const { gone: soundGone } = createRequire(import.meta.url)('../sound.js');
  const bus = (state, name, error) => ({ output: { state, error }, outputs: [O(1, name, state, false), O(2, 'Other', 'lost', true)] });
  assert.equal(soundGone({ 1: bus('ok', SC) }), null);
  assert.equal(soundGone({ 1: bus('off', SC) }), null, 'switched off is not gone');
  assert.deepEqual(soundGone({ 1: bus('lost', SC, 'unplugged'), 2: bus('lost', SC) }), { all: true, names: [SC], why: 'unplugged' }, 'a muted output is not named');
  assert.deepEqual(soundGone({ 1: bus('ok', SC), 2: bus('missing', 'HDMI') }), { all: false, names: ['HDMI'], why: '' }, 'another bus is heard');
  assert.deepEqual(soundGone({ 1: bus('lost', SC), 2: bus('missing', 'HDMI') }).names, [SC, 'HDMI']);
  for (const n of ['default', 'Desks on the network', 'System default (an output)', '', undefined]) assert.deepEqual(soundGone({ 1: bus('missing', n) }).names, [], `${n}: not a name to look for`);
  assert.deepEqual(soundGone({ 1: bus('lost', 'System default (Built-in Audio (HDMI))') }).names, ['Built-in Audio (HDMI)'], 'as Engine names a default that it opened');
  assert.deepEqual(soundGone({ 1: { output: { state: 'lost' } } }), { all: true, names: [], why: '' }, 'an old server');
  // On standby while the Scarlett is still lost: said, nothing to press.
  assert.deepEqual(standbyPlan(chs(['lost', true], ['ok', false])).standby, { main: SC, mainState: 'lost', on: PC, back: false, cmds: [] });
  // The Scarlett is back: nothing changes by itself, switching back is offered (unmute it, then mute the standby).
  const back = standbyPlan(chs(['ok', true], ['ok', false]));
  assert.equal(back.lost, null, 'the channel is heard: no alarm');
  assert.deepEqual(back.standby.cmds, ['MIXER 1 OUTPUT 1 MUTE OFF', 'MIXER 1 OUTPUT 2 MUTE ON', 'MIXER 2 OUTPUT 1 MUTE OFF', 'MIXER 2 OUTPUT 2 MUTE ON']);
  // The standby is lost while the Scarlett is back (muted): the Scarlett is offered.
  assert.deepEqual(standbyPlan(chs(['ok', true], ['lost', false])).lost.cmds.slice(0, 2), ['MIXER 1 OUTPUT 1 MUTE OFF', 'MIXER 1 OUTPUT 2 MUTE ON']);
  // A mute is idempotent, so it is sent again after a reconnect.
  assert.ok(resendsItself('MIXER 1 OUTPUT 2 MUTE OFF')); assert.ok(!resendsItself('MIXER 1 DUCK 0.20 300'));
}
// RW-27: the teams by hand (#77), both names; an empty short form is left out (the server makes one).
assert.equal(teamsCommand(' Testby HC ', 'tby', 'Provstads IF', ''), 'MATCH SET HOMENAME "Testby HC" HOMECODE TBY AWAYNAME "Provstads IF"');
// #620: a format is named by its shape, and its tooltip says the break.
const format = (name, periods, length, intermission, more) => ({ name, periods, length, intermission, ...more });
assert.deepEqual([format('3×20', 3, '20:00', '15:00'), format('2 x 20', 2, '20:00', '04:00'), format('U12 cup', 2, '08:00', '02:00')].map(formatLabel), ['3×20', '2×20', 'U12 cup 2×8']);
assert.deepEqual([format('2×20', 2, '20:00', '04:00'), format('3×15', 3, '15:00', '15:00', { first_intermission: '04:00' }), format('2×8', 2, '08:00', '02:00', { running_clock: true }),
  format('1×15', 1, '15:00', '00:00', { running_clock: true }), format('U12', 2, '15:00', '02:30')].map(formatBreak),
['4 min break', 'First break 4 min, then 15 min', '2 min break, running clock', 'No break, running clock', '2:30 min break']);
assert.equal(teamsCommand('', '', 'Norrby', 'nor'), 'MATCH SET HOMENAME "" AWAYNAME Norrby AWAYCODE NOR');
// RW-49: the clock by hand (#687), written within the period and sent as the total time
{
  const handball = { periods: 2, length: '30:00', overtime: 'none' }, cup = { periods: 2, length: '20:00', overtime: '05:00' };
  for (const [typed, period, format, cmd] of [['28:55', 1, handball, 'CLOCK 28:55'], ['8:55', 2, handball, 'CLOCK 38:55'], ['855', 2, handball, 'CLOCK 38:55'],
    [' 30.00 ', 2, handball, 'CLOCK 60:00'], ['30:01', 1, handball, null], ['5:00', 0, handball, 'PERIOD 1 CLOCK 05:00'], ['5:00', null, undefined, 'PERIOD 1 CLOCK 05:00'],
    ['19:55', 2, undefined, 'CLOCK 39:55'], ['1:10', 'OT', cup, 'CLOCK 41:10'], ['5:01', 'OT', cup, null], ['25:00', 'OT', { ...cup, overtime: 'open' }, 'CLOCK 65:00'],
    ['1:75', 1, cup, null], ['12', 1, cup, null], ['', 1, cup, null], ['x', 1, cup, null]]) assert.equal(clockCommand(typed, period, format), cmd && `MATCH SET ${cmd}`, `${typed} in ${period}`);
  // the site's periods are shorter than the format's (#870)
  const second = { from: '25:00', length: '25:00' };
  assert.deepEqual(['3:00', '25:01'].map(t => clockCommand(t, 2, handball, second)), ['MATCH SET CLOCK 28:00', null]);
}
// RW-54: the next period (#766), as the desk's nextPeriod() has it
{
  const handball = { periods: 2, length: '30:00', overtime: 'none' }, basket = { periods: 4, length: '10:00', overtime: '05:00' };
  for (const [period, format, sport, n, text] of [[null, undefined, 'hockey', 1, 'Next period'], [0, undefined, 'hockey', 1, 'Next period'], [2, undefined, 'hockey', 3, 'Next period'],
    [3, undefined, 'hockey', 4, 'Overtime'], ['OT', undefined, 'hockey', null, ''], [1, handball, 'handball', 2, 'Next half'], [2, handball, 'handball', null, ''],
    [3, basket, 'basketball', 4, 'Next quarter'], [4, basket, 'basketball', 5, 'Overtime'], [4, { ...basket, overtime: 'open' }, 'basketball', 5, 'Overtime']])
    assert.deepEqual([nextPeriod(period, format), nextPeriodText(period, format, sport)], [n, text], `${period} in ${sport}`);
}
// RW-28: how long a lane is and what is left (#135), as the server says it.
const timed = (time, more) => ({ foreground: null, suspended: null, background: { clip: 'b' }, waiting: [{ clip: 'c' }], played: [{ clip: 'a' }], time, ...more });
assert.equal(laneTime(timed({ total: 340000, left: 135000 })), '3 songs · 5:40 · 2:15 left');
assert.equal(laneTime(timed({ total: 340000, left: 135000 }), 15000), '3 songs · 5:40 · 2:00 left', 'counted down since the state was read');
assert.equal(laneTime(timed({ total: 340000, left: 340000 }, { played: [] })), '2 songs · 5:40', 'nothing of it has played');
assert.equal(laneTime(timed({ total: 340000, left: null, about: true })), '3 songs · ≈ 5:40 · loops');
assert.equal(laneTime(timed({ total: 340000, left: 1000 }), 5000), '3 songs · 5:40 · 0:00 left');
assert.equal(laneTime(timed(undefined)), '', 'an older server');
assert.equal(laneTime({ background: null, waiting: [], played: [], time: { total: 0, left: 0 } }), '');
assert.equal(laneTime(timed({ total: 60000, left: 60000 }, { foreground: { clip: 'x', preview: true } })), '3 songs · 1:00', 'one only listened to is not one more');
assert.deepEqual([{ clip: 'x' }, { clip: 'x', paused: true }, { clip: 'x', preview: true }].map(foreground => laneRuns({ foreground })), [true, false, false]);
assert.deepEqual([laneRuns({ foreground: null, delay: 500 }), laneRuns({ foreground: null, delay: null }), laneRuns({ foreground: null })], [true, false, false]);

// ---------- the language (#259) ----------
assert.deepEqual([languageOf(null, ['sv-SE', 'en']), languageOf(null, ['fi', 'en-GB', 'sv']), languageOf(null, ['fi']), languageOf(null, undefined), languageOf('en', ['sv']), languageOf('xx', ['sv'])],
  ['sv', 'en', 'en', 'en', 'en', 'sv']);
assert.equal(tr('To {name}, {how}', { name: '{how}', how: 'at once' }), 'To {how}, at once', 'a value is never filled in again');
// every text of the screen is in every language's file, with the same values, and nothing else is
const places = s => (s.match(/\{\w+\}/g) || []).sort().join();
for (const lang of ['sv']) {
  const words = JSON.parse(text(`clients/ovcp-web/lang/web.${lang}.json`)), all = texts();
  assert.ok(all.length > 300, 'the texts are found: ' + all.length);
  assert.deepEqual(all.filter(t => !words[t]), [], 'not translated: write them in web.' + lang + '.json');
  assert.deepEqual(Object.keys(words).filter(t => !all.includes(t)), [], 'no longer used');
  assert.deepEqual(Object.keys(words).filter(t => places(t) !== places(words[t])), [], 'other values than in English');
}
const engineSv = JSON.parse(text('clients/ovcp-web/lang/engine.sv.json')), webSv = JSON.parse(text('clients/ovcp-web/lang/web.sv.json'));
// what plays the music is OV DJ Engine, in every language (#528)
const engineEn = JSON.parse(text('clients/ovcp-web/lang/engine.en.json'));
// what Spotify may be used for is said in the same words everywhere (#588, docs/decisions/0013): the check before a game, which both
// apps show, Setup in OV DJ Desktop, the README and the decision itself. The site has them too: acceptance test A32
const spotifyEn = engineEn['check.spotify.rules'], spotifySv = engineSv['check.spotify.rules'];
assert.deepEqual([spotifyEn, spotifySv], ['Spotify is for private listening. Use your own files at games.', 'Spotify är för privat lyssning. Använd dina egna filer på matcher.']);
assert.ok(text('clients/qt/qml/SpotifyPanel.qml').includes(`qsTr("${spotifyEn}")`), 'Setup › Spotify in OV DJ Desktop');
assert.ok(text('clients/qt/i18n/ovdj_sv.ts').includes(`<source>${spotifyEn}</source>\n        <translation>${spotifySv}</translation>`), 'and in Swedish');
for (const f of ['README.md', 'docs/decisions/0013-spotify-is-not-for-games.md']) assert.ok(text(f).includes(spotifyEn), f);
// Setup › Spotify says "box" in English, in the words that the owner approved: there it is the thing that is lent out (#733)
const lent = ['Keep me logged in on this box', 'Once for each box.', 'Off: you are logged out when the box restarts, after 6 hours without a Spotify song, and when this device has been away for 4 hours.'];
assert.deepEqual([...Object.keys(webSv).filter(t => !lent.includes(t)), ...Object.values(webSv), ...Object.values(engineEn), ...Object.values(engineSv), text('clients/ovcp-web/app.webmanifest')]
  .filter(t => /\b(box|server)|låd(a|or)/i.test(t)), [], 'call it OV DJ Engine');
const ended = { message: 'Listening ended: no headphones', id: 'pfl.ended', values: { why: { id: 'pfl.none', values: {}, text: 'no headphones' } } };
const refused = { ok: false, code: 403, text: '403 X'.slice(4) + ' ERROR {"id":"gametype.stop_music","values":{"lanes":"1-60"},"text":"stop the music first"}' };
assert.equal(told(ended), ended, 'in English what the engine wrote');
assert.equal(toldRefusal(refused).text, 'X ERROR stop the music first');
setLanguage('sv', webSv, engineSv);
assert.equal(told(ended).message, engineSv['pfl.ended'].replace('{why}', engineSv['pfl.none']));
assert.equal(told({ warning: 'new words', warning_id: 'from.tomorrow', warning_values: {} }).warning, 'new words', 'an unknown message stays in words');
assert.deepEqual(told({ id: 'g1', channels: { 1: { outputs: [{ error: 'x', error_id: 'output.gone', error_values: {} }] } } }).channels[1].outputs[0].error, engineSv['output.gone']);
assert.deepEqual([toldRefusal(refused).text, toldRefusal(refused).refusal], ['X ERROR ' + engineSv['gametype.stop_music'].replace('{lanes}', '1-60'), 'gametype.stop_music']);
// #910: the two buses of default.toml in Swedish, in the check's words too; the venue's own name as it is
assert.deepEqual(groupsOf({ 1: { name: 'Music' }, 2: { name: 'Effects' }, 3: { name: 'Foyer' } }).map(g => g.name), ['Musik', 'Effekter', 'Foyer']);
assert.equal(messageText({ id: 'check.sound.bus_muted', values: { bus: 'Music' } }), engineSv['check.sound.bus_muted'].replace('{bus}', 'Musik'));
assert.equal(setupNote({}), webSv['No buses set up — see default.toml where Engine runs']);
setLanguage('en');
// RW-47: the check before a game (#401): the clock left standing yesterday is no game, one that moves is
const still = gameOn(null, { clock: '45:10', running: false }, true);
assert.equal(still.on, false);
assert.equal(gameOn(still, { clock: '45:10', score: [0, 1] }, false).on, false);
const plays = gameOn(still, { clock: '00:01' }, false);
assert.equal(plays.on, true);
assert.equal(gameOn(plays, { clock: '00:01', running: false }, true).on, true, 'a stop in the game, also after a reconnect');
assert.equal(gameOn(plays, { clock: null }, true).on, false, 'another game');
assert.equal(gameOn(null, { clock: '00:00', running: true }, true).on, true);
const found = { is: 'bad', checks: [{ check: 'sound', is: 'ok' }, { check: 'ovr', is: 'off' }, { check: 'spotify', is: 'warn' }, { check: 'songs', is: 'bad' }, { check: 'engine', is: 'ok' }] };
const names = l => l.map(c => c.check).join(' ');
assert.deepEqual([names(beforeGame(found, true).trouble), names(beforeGame(found, true).fine)], ['songs spotify', 'sound engine ovr']);
assert.equal(beforeGame(null, true).is, 'wait');
// RW-60: the closed line comes back for something new alone (#823)
{
  const say = (...checks) => ({ is: checks.some(c => c.is === 'bad') ? 'bad' : checks.some(c => c.is === 'wait') ? 'wait' : checks.length ? 'warn' : 'ok', checks });
  const songs = (is, ...clips) => ({ check: 'songs', is, missing: clips.map(clip => ({ clip })) }), sp = { check: 'spotify', is: 'warn' };
  const shut = troubleKeys(say(songs('warn', 'a'), sp)), stays = c => !!stillClosed(shut, c);
  assert.deepEqual([stays(say(songs('warn', 'a'), sp)), stays(say(sp)), stays(say()), stays(null)], [true, true, true, true]);
  assert.deepEqual([stays(say(songs('warn', 'a', 'b'), sp)), stays(say(songs('bad', 'a'))), stays(say({ check: 'ovr', is: 'warn' }))], [false, false, false]);
  assert.equal(stillClosed(stillClosed(shut, say(sp)), say(songs('warn', 'a'), sp)), null, 'gone and back again is new');
  const empty = (...lanes) => say({ check: 'songs', is: 'warn', missing: [], empty: lanes.map(lane => ({ lane })) });
  assert.deepEqual([empty('1-40'), empty('1-40', '1-50')].map(c => !!stillClosed(troubleKeys(empty('1-40')), c)), [true, false], 'one more without a song is new (#906)');
  assert.equal(stillClosed(shut, { is: 'wait', checks: [] }), shut, 'nothing is known yet');
  assert.ok(stillClosed(troubleKeys(say()), say()), 'the green one stays closed too');
}
assert.deepEqual([beforeGame(found, false).is, beforeGame(found, false).fine.every(c => c.is === 'unknown')], ['bad', true], 'nothing is guessed without the engine');
console.log('ovcp-web: parser, framing, stop, announce, pad taps, operator rules, groups, pad layout, line-ups, standby output, teams, languages ok');
