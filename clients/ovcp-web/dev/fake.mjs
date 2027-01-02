// A fake OV DJ server for working on the screen without ovdj-engine: it serves clients/ovcp-web/ and speaks enough
// OVCP on ws://HOST:PORT/ovcp to drive every state of the screen (lanes, what they hold, duck, sound output, the match from
// OVR with read marks, corrections, running penalties and the game list). No dependencies.
//
//   node dev/fake.mjs [--port 8080] [--proxy 127.0.0.1:5271] [--pair] [--tcp 5270]
//
// With --tcp it also speaks OVCP over TCP on that port (as ovdj-engine's 5270), for the desktop app's OVCP screen.
//
// With --pair every screen is taken as one on another computer: it must pair with the PIN 123456 first.
//
// With --proxy it serves the files only and passes /ovcp through to a real ovdj-engine WebSocket.
// Test hooks (GET): /fake/nolanes (lanes gone, as on a fresh server; ?back=1), /fake/drop (close every connection; refuse new ones for ?ms=), /fake/output?state=lost&error=…[&output=1|&count=1],
// /fake/play?lane=1-60&at=86000[&clip=…], /fake/goal (a new home goal from OVR), /fake/assist?id= (an assist added to a goal, else the last one), /fake/ovr?connected=false,
// /fake/ovr?on=false (OVR feeds nothing, as MATCH GAMETIME OFF and MATCH MATCHDATA OFF from another screen; on=true: both),
// /fake/ovr?report=true (OVR's next report: its own score again, unless the score is kept by hand),
// /fake/silence?ms= (a pulled cable: connections stay open but nothing is answered or sent, new ones hang; ms=0 ends it),
// /fake/encrypted (a box on the venue's network, #664: plain http only leads on to https; ?back=1 ends it),
// /fake/waits?lane=1-60&on=1 (a stop of that lane leaves its song waiting, `HOLD`), /fake/pinrole?role=dj (what the PIN gives), /fake/hold?cmd=PLAY (commands starting so run but their reply is lost; cmd= ends it), /fake/lose?cmd=PLAY (they are lost on the way here, and do not run),
// /fake/lag?ms=1500 (replies and events reach the screens that much later, as over a slow network; ms=0 ends it), /fake/log (JSON: the commands received and run),
// /fake/roster?away=none (a line-up not published yet), /fake/pregame?mins=8 (the game starts in 8 min, 0–0),
// /fake/update?state=waiting&version=1.1[&by=stick][&why=…] (a kit's update, #490: Setup › OV DJ Engine; POST /update takes a file),
// /fake/spotify?box=1[&state=out][&device=NAME][&keep=1][&app=ID][&user=][&text=] (Setup › Spotify, #733: a status of its own; none=1: an engine without it),
// /fake/check?songs=missing|silent|empty&ovr=none&spotify=out (what CHECK finds wrong, #401; without them all is in order),
// /fake/health?how=hot (how the engine is, #737: also laptop, old; &point=1: what comes 10 s later),
// /fake/level?is=mic|fails=1 (a box's output level, #736, changed by another; or the card does not take it),
// /fake/devices (four that are let in, #770), /fake/kit[?venue=NAME[&joining=1]][?new=1] (new: nobody has set it up, #641; a portable kit's network, #147, on its own or on the venue's: Setup › Network; the password venue1234 lets it join), /fake/pause?lane=1-60, /fake/goeson?lane=1-60&clip= (a paused song goes on there), /fake/timeout (a new event), /fake/storm?ms=50&for=10000&keep=1-20 (redraws every 50 ms), /fake/fader?ms=10&for=5000 (a controller's fader is moved, #809).
// As the real server, the reply to a REQ id is remembered for 60 s per HELLO name: a resend runs once.
// The players are invented.
import http from 'node:http';
import net from 'node:net';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const opt = (k, d) => { const i = args.indexOf(k); return i >= 0 ? args[i + 1] : d; };
const PORT = +opt('--port', 8080);
const PROXY = opt('--proxy', null);
let PAIRING = args.includes('--pair');   // or /fake/pairing?on=1: who comes from then on has to pair
const TCP = opt('--tcp', null);
const PIN = '123456';
let devices = [];   // others that are let in (/fake/devices, #770)
let kit = null, update = null, level = 'line-10', levelFails = false;
const tokens = new Map();   // token → {name, role}
// what each role may not do (#846), roughly: the real table is in ovcp/src/line.rs
const ROLES = ['viewer', 'volunteer', 'dj', 'admin'];
const needs = (cmd, p) => ['PAIRED', 'KEEP', 'UNPAIR', 'ROLE', 'PASSWORD', 'NETWORK', 'PLAYLOG'].includes(cmd) || cmd === 'PAIR' && (p.length === 1 || /^(ROLE|LINK)$/i.test(p[1])) ? 'admin'
  : ['PLAY', 'STOP'].includes(cmd) || cmd === 'MATCH' && /^(SET|READ|UNREAD)$/i.test(p[1]) || cmd === 'MIXER' && /^DUCK$/i.test(p[2]) ? 'volunteer'
    : ['PAUSE', 'RESUME', 'TRANSITION', 'SESSION', 'GAMETYPE', 'LOADBG', 'OUTPUTLEVEL'].includes(cmd) && p.length > 1 && !/^(LIST|INFO|GET)$/i.test(p[1]) || /^HEALTH$/i.test(p[1] || '') ? 'dj' : 'viewer';
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.svg': 'image/svg+xml', '.jpg': 'image/jpeg', '.ttf': 'font/ttf', '.json': 'application/json', '.webmanifest': 'application/manifest+json' };

// ---------- the fake state ----------
const t0 = Date.now();
let rev = 10;
const clips = {
  'goals/rock-the-rink': 198000, 'goals/glory-days': 150000, 'goals/unstoppable': 170000, 'pause/breathe-instrumental': 240000,
  'pause/organ-loop': 60000, 'penalty/pressure-drop': 120000, 'pp/power-play': 140000, 'intermission/warm-up-mix': 600000,
  'sfx/crowd-eruption': 6000, 'sfx/make-some-noise': 4000,
  'sfx/goal-horn': 6000, 'sfx/drumline': 8000, 'sfx/cheer': 8000, 'sfx/charge': 5000, 'sfx/lets-go': 4000, 'sfx/buzzer': 2000,
  'sfx/air-horn': 2000, 'sfx/clap-clap': 3000, 'sfx/chant': 10000, 'sfx/siren': 5000,
};
// The Spotify songs known here, with their covers' addresses, and the files with a cover in them (#83).
const tracks = [{ clip: 'spotify:track:fake1', title: 'Skate "Faster" (Live)', artist: 'The Inventions', length: 201000, art: 'https://i.scdn.co/image/fake1' }];
clips['spotify:track:fake1'] = 201000;
const PICTURE = 'iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAEklEQVR4nGO44mAARAwQCkgBACekBHkqEJRvAAAAAElFTkSuQmCC';
const pictures = new Set(['goals/rock-the-rink']);
const lane = (name, resume, bg, auto = false) => ({ name, resume, auto, mix: auto ? 2000 : 0, volume: 1.0, foreground: null, suspended: null, background: bg ? { clip: bg, seek: 0 } : null, waiting: [], played: [] });
// Each channel has two outputs (#58): the Scarlett, and the computer's own output as a muted standby (#60).
const outs = () => [{ output: 1, name: 'Scarlett 2i2 USB', state: 'ok', muted: false, error: null },
  { output: 2, name: 'System default (Built-in Audio)', state: 'ok', muted: true, error: null }];
const channels = {
  1: { name: 'Music', mastervolume: 1.0, duck: 1.0, curve: 'SQUARE', output: { state: 'ok', error: null }, outputs: outs(), layers: {
    10: lane('Intermission', true, 'intermission/warm-up-mix', true), 20: lane('Break music', true, 'pause/breathe-instrumental', true),
    30: lane('Power play', false, 'pp/power-play'), 40: lane('Penalty', false, 'penalty/pressure-drop'),
    50: lane('Away goal', false, 'goals/unstoppable'), 60: lane('Home goal', false, 'goals/rock-the-rink') } },
  2: { name: 'Effects', mastervolume: 1.0, duck: 1.0, curve: 'SQUARE', output: { state: 'ok', error: null }, outputs: outs(), layers: { 10: { ...lane('Crowd SFX', false, 'sfx/crowd-eruption'), loop: true } } },
};
// The sound effects (#264): lanes 2-20 and up, one sound each that is there again after it was played.
[['Goal horn', 'sfx/goal-horn'], ['Drumline', 'sfx/drumline'], ['Cheer', 'sfx/cheer'], ['Charge!', 'sfx/charge'], ['Let\'s go', 'sfx/lets-go'],
  ['Buzzer', 'sfx/buzzer'], ['Air horn', 'sfx/air-horn'], ['Clap clap', 'sfx/clap-clap'], ['Chant', 'sfx/chant']]
  .forEach(([n, c], i) => { channels[2].layers[20 + 10 * i] = { ...lane(n, false, c), loop: true }; });
channels[1].layers[60].waiting.push({ clip: 'goals/glory-days', seek: 0 });
const started = {};   // "1-60" → ms when its position was 0
let session = { name: 'Saturday', modified: false };
let alerts = [];   // what the scripts tell (/fake/alert)
let wrong = {};    // what CHECK finds (/fake/check)
let automation = [];   // the automations (/fake/goalsongs)
// real codes (#764): the pairing link HTTP://OVDJ.LOCAL/P/K7QM2XWD9RTB4HNC (the same picture on a venue's network), and the kit's Wi-Fi OV DJ
const CODE = 'K7QM2XWD9RTB4HNC', QR_LINK = '1111111010001000001111111 1000001011001010001000001 1011101010011011101011101 1011101000001110101011101 1011101010110001101011101 1000001000100010001000001 1111111010101010101111111 0000000001000000100000000 1001111111110001110010111 0110110110010011000011100 0110111010011100001100001 0011000001100101101111010 1110111101011101111100010 1001010100100111111110100 1100101100111000101100100 1010010011110110110011011 1011011010001011111110111 0000000011011010100011000 1111111011111010101010111 1000001010110110100010000 1011101010111101111110001 1011101011111111101101011 1011101001011001100110011 1000001000111000100000010 1111111010100100001111111'.split(' ');
const QR_WIFI = '11111110001001001011001111111 10000010000101110000101000001 10111010011101001110001011101 10111010011011110011001011101 10111010010011101010001011101 10000010100101100101101000001 11111110101010101010101111111 00000000001100100111000000000 10010110111100011001110100000 11111000010110110100001101110 11001011110100000001101100110 00011100101000110001111001111 00100111011100001110011111011 01110101000000011110111000111 00001010011010000010110000111 11111100000111100100001110000 01000010100001111110010100101 00110001100100000010100000110 10011110111011000110111110111 00100100100101001111010100000 10001110101000110011111111111 00000000100101000111100011100 11111110010101100001101011010 10000010101101001000100010100 10111010000110101110111111101 10111010101110100110011101010 10111010000101000101000011101 10000010011011111111010100010 11111110101110000100100010110'.split(' ');
let link = null;   // {by, role}: made, and not used yet
let encrypted = false;   // plain http has only the way to https (/fake/encrypted)
let noChannels = null, noLanes = null;   // the channels while /fake/nochannels has them gone

const P = (number, first, last) => ({ number, first, last });
let events = [
  { id: '1240-goal-HAM', type: 'goal', period: 1, clock: '12:40', team: 'HAM', read: true,
    details: { score: [0, 1], situation: 'EQ', scorer: P(23, 'Petter', 'Lund'), assists: [P(4, 'Axel', 'Berg'), P(11, 'Omar', 'Saleh')] } },
  { id: '2405-penalty-NOR', type: 'penalty', period: 2, clock: '24:05', team: 'NOR', read: true,
    details: { penalty: '2 min', minutes: 2, player: P(5, 'Albin', 'Forsgård'), reason: 'Tripping', from: '24:05', to: '26:05' } },
  { id: '2610-goal-NOR', type: 'goal', period: 2, clock: '26:10', team: 'NOR', read: true,
    details: { score: [1, 1], situation: 'EQ', scorer: P(19, 'Elias', 'Norrby'), assists: [P(8, 'Viktor', 'Hallén')] } },
  { id: '2830-timeout-NOR', type: 'timeout', period: 2, clock: '28:30', team: 'NOR', read: true, details: {} },
  { id: '3152-penalty-HAM', type: 'penalty', period: 2, clock: '31:52', team: 'HAM', read: false,
    details: { penalty: '2 min', minutes: 2, player: P(44, 'Jonas', 'Brandell'), reason: 'Hooking', from: '31:52', to: '33:52' } },
  { id: '3247-goal-NOR', type: 'goal', period: 2, clock: '32:47', team: 'NOR', read: false,
    details: { score: [2, 1], situation: 'PP1', scorer: P(19, 'Elias', 'Norrby'), assists: [P(8, 'Viktor', 'Hallén'), P(27, 'Oskar', 'Lidman')] } },
];
const stamp = d => { const p = n => String(n).padStart(2, '0'); return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`; };
// The game formats there are (#289): the server's own and one of the venue's.
const formats = [['3×20', 3, '20:00', '15:00'], ['3×15', 3, '15:00', '15:00', { first_intermission: '04:00' }], ['2×20', 2, '20:00', '04:00'],
  ['2×15', 2, '15:00', '05:00'], ...[['3×8', 3, '08:00', '02:00'], ['2×12', 2, '12:00', '02:00'], ['2×8', 2, '08:00', '02:00'], ['1×16', 1, '16:00', '00:00'], ['1×15', 1, '15:00', '00:00']]
    .map(f => [...f, { running_clock: true, overtime: 'none', shootout: false }]), ['U12 cup', 1, '40:00', '15:00']]
  .map(([name, periods, length, intermission, more]) => ({ name, periods, length, intermission, overtime: 'open', shootout: true, ...more }));
const match = {
  format: formats[0], formats: formats.map((o, i) => ({ ...o, built_in: i < 9 })),
  on: true, game: '1195846', ovr: true, home: { name: 'Norrtuna HC', code: 'NOR' }, away: { name: 'Hamreby IK', code: 'HAM' },
  score: [2, 1], period: 2, clock: '32:47', final: false, updated: stamp(new Date(Date.now() - 9000)), stats: null,
  polling: true, connected: true, last_update: stamp(new Date(Date.now() - 9000)),
  penalties: [{ team: 'HAM', side: 'away', number: '44', minutes: 2, start: '31:52', end: '33:52' }],
};
// The line-ups (MATCH ROSTER); null for a team that has not published it. Invented names.
const L = (number, first, last, position, line) => ({ number, first, last, position, line });
const rosterFull = () => ({
  home: { name: 'Norrtuna HC', players: [L(1, 'Hugo', 'Ekström', 'G', null), L(30, 'Liam', 'Bergkvist', 'G', null),
    L(5, 'Albin', 'Forsgård', 'D', 1), L(3, 'Kalle', 'Påhittad', 'D', 1), L(19, 'Elias', 'Norrby', 'F', 1), L(8, 'Viktor', 'Hallén', 'F', 1), L(27, 'Oskar', 'Lidman', 'F', 1),
    L(14, 'Nils', 'Åkerlund', 'F', 2), L(22, 'Theo', 'Sandvik', 'F', 2), L(11, 'Leo', 'Brandt', 'F', 2), L(4, 'Isak', 'Holmqvist', 'D', 2), L(6, 'Arvid', 'Lönn', 'D', 2),
    L(17, 'Filip', 'Ståhl', 'F', 3), L(21, 'Melvin', 'Roos', 'F', 3), L(10, 'Ludvig', 'Tamm', 'F', 3), L(2, 'Sixten', 'Vall', 'D', 3), L(7, 'Edvin', 'Krantz', 'D', 3),
    L(16, 'Love', 'Ahlgren', 'F', 4), L(23, 'Valter', 'Nyby', 'F', 4), L(12, 'Alvin', 'Rask', 'F', 4)],
    coaches: [{ role: 'Head coach', name: 'Ekdahl, Mats' }, { role: 'Assistant', name: 'Lindqvist, Petra' }] },
  away: { name: 'Hamreby IK', players: [L(35, 'Oliver', 'Grahn', 'G', null), L(44, 'Jonas', 'Brandell', 'D', 1), L(23, 'Petter', 'Lund', 'F', 1),
    L(4, 'Axel', 'Berg', 'D', 1), L(11, 'Omar', 'Saleh', 'F', 1), L(9, 'Ruben', 'Falk', 'F', 1)],
    coaches: [{ role: 'Head coach', name: 'Tränarsson, Kalle' }] },
  referees: ['Domarsson, Anna'], linesmen: ['Linjesson, Bo', 'Flaggström, Eva'],
});
let roster = rosterFull();

// Each game's own events and match values: another game starts from nothing (MATCHGAME).
const fresh = game => ({ on: false, game, ovr: false, home: null, away: null, score: [0, 0], period: 0, clock: null, final: false, updated: null,
  stats: null, polling: game !== null, connected: false, last_update: null, penalties: [] });
const byGame = {};
const games = [
  { id: '1195840', time: '08:00', home: 'Testby HC', away: 'Provstads IF', league: 'U12 Grupp A', arena: 'Övningshallen', status: 'final' },
  { id: '1195846', time: '10:30', home: 'Norrtuna HC', away: 'Hamreby IK', league: 'U16 Grupp B', arena: 'Rinkvallen', status: 'live' },
  { id: '1195851', time: '13:15', home: 'Låtsasby IF', away: 'Exempelvik HK', league: 'U14F Grupp B', arena: 'Rinkvallen', status: 'later' },
];

// ---------- the check before a game (#401), as ovcp/src/check.rs ----------
const engineWords = JSON.parse(fs.readFileSync(new URL('../lang/engine.en.json', import.meta.url), 'utf8'));
const said = (id, values = {}) => ({ text: engineWords[id].replace(/\{(\w+)\}/g, (_, k) => values[k]), text_id: id, text_values: values });
function check() {
  const outputs = Object.entries(channels).flatMap(([c, ch]) => ch.outputs.map(o => ({ channel: +c, output: o.output, bus: ch.name, name: o.name, state: o.state, muted: o.muted })));
  const silent = Object.values(channels).filter(ch => !ch.outputs.some(o => !o.muted && o.state === 'ok')), heard = outputs.filter(o => !o.muted && o.state === 'ok').length;
  const gone = [{ lane: '1-40', name: 'Penalty', clip: 'penalty/two-minutes.mp3', of: 1, silent: true, why: 'file' }, { lane: '1-10', name: 'Intermission', clip: 'intermission/neutral-zone.mp3', of: 9, silent: false, why: 'file' }];
  const missing = wrong.songs === 'silent' ? gone : wrong.songs === 'missing' ? gone.slice(1) : [];
  const on = match.on;
  const line = (check, is, says, more) => ({ check, is, says: [].concat(says), ...more });
  const checks = [
    silent.length ? line('sound', 'bad', silent.map(ch => said('check.sound.none', { bus: ch.name })), { outputs }) : line('sound', 'ok', said('check.sound.ok', { n: heard }), { outputs }),
    wrong.songs === 'empty' ? line('songs', 'warn', said('check.songs.empty', { n: 2, lanes: 'Away goal, Penalty' }), { songs: 46, lanes: 4, missing, empty: [{ lane: '1-50', name: 'Away goal' }, { lane: '1-40', name: 'Penalty' }] })
      : line('songs', !missing.length ? 'ok' : wrong.songs === 'silent' ? 'bad' : 'warn', !missing.length ? said('check.songs.ok', { n: 46, lanes: 6 })
      : [missing.length === 1 ? said('check.songs.missing_one', { of: 46 }) : said('check.songs.missing', { n: missing.length, of: 46 })].concat(wrong.songs === 'silent' ? said('check.songs.silent', { lanes: 'Penalty' }) : []), { songs: 46, lanes: 6, missing, empty: [] }),
    wrong.spotify === 'out' ? line('spotify', 'warn', [said('check.spotify.out'), said('check.spotify.songs', { n: 4 })]) : line('spotify', 'ok', said('check.spotify.ok')),
    !on ? line('ovr', 'off', said('check.ovr.off')) : wrong.ovr === 'none' ? line('ovr', 'warn', said('check.ovr.no_game')) : line('ovr', 'ok', match.home && match.away ? said('check.ovr.ok', { home: match.home.name, away: match.away.name }) : said('check.ovr.found')),
    line('automations', 'ok', said('check.automations.ok', { n: 2 })), line('engine', 'ok', said('check.engine', { version: '0.1.0' }))];
  const rank = ['off', 'wait', 'ok', 'warn', 'bad'];
  return { is: checks.map(c => c.is).sort((a, b) => rank.indexOf(b) - rank.indexOf(a))[0], checks };
}

// ---------- OVCP ----------
const clients = new Set();
let refuseUntil = 0;
function split(line) {
  const out = []; let cur = '', q = false, have = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (c === '\\') { i++; cur += line[i] === 'n' ? '\n' : (line[i] ?? '\\'); have = true; }
    else if (c === '"') { q = !q; have = true; }
    else if (/\s/.test(c) && !q) { if (have) { out.push(cur); cur = ''; have = false; } }
    else { cur += c; have = true; }
  }
  if (have) out.push(cur);
  return out;
}
const pos = a => started[a] !== undefined ? Date.now() - started[a] : 0;
function snapshot() {
  const ch = JSON.parse(JSON.stringify(channels));
  for (const [c, x] of Object.entries(ch)) for (const [l, ln] of Object.entries(x.layers)) {
    if (ln.foreground && !ln.foreground.paused) ln.foreground.position = pos(`${c}-${l}`);
  }
  return ch;
}
let spotify = null;   // Setup › Spotify (#733)
const setSpotify = more => { Object.assign(spotify, more); event('STREAMING', spotify); };
function state(c) {
  return { seq: c.seq, rev, sport, ...(show ? { show } : {}), transition, channels: snapshot(), match: { ...match, ...sections(), events }, session, ...(alerts.length ? { alerts } : {}), automation, outputlevel: kit && { level }, network: kit && { ...kit, password: undefined }, update, ...(spotify ? { streaming: { spotify } } : {}) };
}
// The channel as a whole, as ovcp/src/core.rs outputs_json: ok while an unmuted output is ok, else the worst unmuted
// state (lost, missing, off) with its error named, or muted when every output is.
function outputSum(ch) {
  const heard = ch.outputs.filter(o => !o.muted);
  const rank = s => { const i = ['ok', 'lost', 'missing', 'off'].indexOf(s); return i < 0 ? 4 : i; };
  const o = heard.slice().sort((a, b) => rank(a.state) - rank(b.state))[0];
  if (!o) return { state: 'muted', error: null };
  if (o.state === 'ok') return { state: 'ok', error: null };
  return { state: o.state, error: o.error ? (ch.outputs.length > 1 ? `${o.name}: ${o.error}` : o.error) : null };
}
function outputEvent(c) {
  const ch = channels[c];
  ch.output = outputSum(ch);
  event('OUTPUT', { channel: +c, output: ch.output.state, error: ch.output.error, outputs: ch.outputs });
}
// How the engine is (#737), made up: an hour of a warm box, or of a laptop that can say little.
let health = madeUp('fine');
function madeUp(how) {
  let seed = 7;
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647 - .5, walk = (f, n = 1, N = 360) => Array.from({ length: N }, (_, i) => Math.round((f(i / (N - 1)) + rnd() * n) * 10) / 10);
  const at = 7200000, hot = how === 'hot', box = how !== 'laptop', says = (text, id, values, act, dov = {}) => ({ text, text_id: id, text_values: values, ...(act ? { do: act, do_id: id + '.do', do_values: dov } : {}) });
  const lists = N => {
    const spotify = walk(t => t < .3 ? 1 : 17, 1.6, N), engine = walk(() => 6.5, 1.4, N), temp = walk(t => (hot ? 58 : 48) + 9 * Math.sin(t * 2.2) + (hot ? 6.2 * Math.max(0, t - .72) / .28 : 0), 1.2, N);
    temp[N - 1] = hot ? 72 : 55;
    return { cpu: spotify.map((x, i) => Math.round((x + engine[i] + 8) * 10) / 10), cpu_engine: engine, cpu_spotify: spotify, cpu_sound: walk(() => 3, .8, N), memory: walk(t => 38 + (t > .3 ? 14 : 0) + 3 * t, .6, N),
      dropouts: Array.from({ length: N }, (_, i) => hot && i === N - 2 ? 2 : 0), press: Array.from({ length: N }, (_, i) => i % 9 ? null : 46), ...(box ? { temp, site: walk(t => 12 + (t > .44 && t < .475 ? 62 * Math.sin((t - .44) / .035 * 3.14) : 0), 7, N).map(x => Math.max(3, x)) } : {}) };
  };
  return { at, limits: box ? { temp: [70, 80], site: [60] } : {}, hour: { every: 10000, ...lists(360) }, game: { every: 60000, ...lists(48) },
    marks: box ? [{ at: at - 1600000, for: 40000, what: 'output', name: 'Play! 3' }] : [],
    now: { is: hot ? 'warn' : 'ok', says: hot ? [says('Hot: 72 °C', 'health.hot', { temp: 72 }, 'Give Engine more air. At 80 °C it slows down.', { limit: 80 }), says('2 dropouts in the last minute', 'health.dropouts', { n: 2 })] : [says('Everything is fine', 'health.ok', {})],
      memory_mb: 3792, disk_mb: [21000, 29000], outputs: [{ channel: 1, name: 'Play! 3', state: 'ok' }, { channel: 'PFL', name: 'USB', state: 'ok' }],
      devices: [{ name: 'Desk laptop', by: 'cable', signal: null, delay: 3.6 }, { name: 'Phone', by: 'wifi', signal: -78, delay: 47.6 }],
      ...(box ? { power: 'ok', wifi: { is: 'own', name: 'Norrvik Music' }, site: 'profixio' } : {}) } };
}
function event(name, body, topic = 'STATE') {
  rev++;
  if (silent()) return;
  for (const c of clients) if (c.topics.has(topic)) { c.seq++; c.send(`101 ${name}\r\n${JSON.stringify({ seq: c.seq, rev, ...(name === 'MATCHINFO' ? sections() : {}), ...body })}\r\n`); }
}
// The site that the game is on (#467): another one drops the game chosen, and both sections go along.
const SITES = ['ovr', 'profixio', 'genius'];
let source = 'ovr';
const siteGames = { profixio: [
  { id: '7000001', time: '13:15', home: 'IK Testhof', away: 'Provstads HK', league: 'Herrar', arena: 'Testhallen 1', status: 'live' },
  { id: '7000002', time: '15:00', home: 'HK Exempel', away: 'IF Attrapp', league: 'Damer', arena: 'Testhallen 1', status: 'later' }],
genius: [{ id: '8000001', time: '19:04', home: 'Testby Basket', away: 'BC Provstad', league: 'SBL Herr', arena: 'Testhallen 1', status: 'live' }] };
// What the followed games of the other sites have, a moment after they are chosen: invented names.
const siteMatch = {
  7000001: { home: { name: 'IK Testhof', code: 'TES' }, away: { name: 'Provstads HK', code: 'PRO' }, score: [9, 5], period: 1, clock: '18:10', penalties: [{ team: 'PRO', side: 'away', number: '8', minutes: 2, start: '16:27', end: '18:27' }],
    events: [
      { id: 'p1', type: 'goal', period: 1, clock: '15:17', team: 'TES', read: true, details: { score: [8, 5], situation: '', scorer: P(15, 'Elsa', 'Provare'), assists: [] } },
      { id: 'p2', type: 'penalty', period: 1, clock: '16:27', team: 'PRO', details: { penalty: '2 min', minutes: 2, player: P(8, 'Greta', 'Skissgren'), reason: 'Utvisning', from: '16:27', to: '18:27' } },
      { id: 'p3', type: 'goal', period: 1, clock: '16:47', team: 'TES', details: { score: [9, 5], situation: '7M', scorer: P(7, 'Mira', 'Testlund'), assists: [] } },
      { id: 'p4', type: 'timeout', period: 1, clock: '18:10', team: 'PRO', details: {} }] },
  8000001: { home: { name: 'Testby Basket', code: 'TES' }, away: { name: 'BC Provstad', code: 'PRO' }, score: [11, 13], period: 1, clock: '06:05', penalties: [],
    events: [
      { id: 'g1', type: 'goal', period: 1, clock: '05:02', team: 'TES', read: true, details: { score: [10, 10], points: 2, situation: '2P', scorer: P(11, 'Alva', 'Exempel'), assists: [P(4, 'Nora', 'Prov')] } },
      { id: 'g2', type: 'foul', period: 1, clock: '05:31', team: 'PRO', details: { player: P(23, 'Ines', 'Mallare'), reason: 'personal' } },
      { id: 'g3', type: 'goal', period: 1, clock: '05:40', team: 'TES', details: { score: [11, 10], situation: 'FT', scorer: P(9, 'Saga', 'Testlund'), assists: [] } },
      { id: 'g4', type: 'goal', period: 1, clock: '06:05', team: 'PRO', details: { score: [11, 13], points: 3, situation: '3P', scorer: P(14, 'Tuva', 'Attrappsson'), assists: [] } }] },
};
function follow(g) {
  const onNow = match.on;   // the connection is the server's, not the game's
  if (match.game) byGame[match.game] = { match: { ...match }, events };
  const kept = byGame[g] || { match: fresh(g), events: [] };
  for (const k of Object.keys(match)) delete match[k];
  Object.assign(match, kept.match, { on: onNow, polling: onNow && g !== null });
  if (onNow && match.last_update) match.connected = match.ovr = true;   // its page is read again
  events = kept.events;
  const { events: read, ...more } = siteMatch[g] || {};
  if (read) { Object.assign(match, more, { connected: true, last_update: stamp(new Date()) }); events = read; }
  setTimeout(() => { event('MATCHGAME', { ...match, ...sections(), events }, 'MATCH'); event('OVR', ovrBody(), 'MATCH'); });
}
function takeFrom(section, site, both) {
  if (both) follow(null);
  const other = section === 'gametime' ? 'matchdata' : 'gametime';
  setFeeds({ [section]: site, ...(both && feeds[other] ? { [other]: site } : {}) });
}
const ovrBody = () => ({ on: match.on, source, game: match.game, polling: match.polling, connected: match.connected, last_update: match.last_update });
// What feeds the game time and the match data (#191), and OVR's own score: the last goal's.
const feeds = { gametime: 'ovr', matchdata: 'ovr' };
function sections() {
  const state = a => !a ? null : match.connected ? 'ok' : match.last_update ? 'stale' : 'waiting';
  const goal = events.filter(e => e.type === 'goal').at(-1);
  const [home, away] = goal ? goal.details.score : [0, 0];
  const score = SITES.includes(feeds.matchdata) && match.last_update ? { home, away } : null;
  return { gametime: { adapter: feeds.gametime, state: state(feeds.gametime) }, matchdata: { adapter: feeds.matchdata, state: state(feeds.matchdata), score },
    mismatch: !!score && (home !== match.score[0] || away !== match.score[1]) };
}
const matchInfo = () => event('MATCHINFO', { score: match.score, period: match.period, clock: match.clock, span: match.span || null, final: match.final, home: match.home, away: match.away, penalties: match.penalties }, 'MATCH');
// MATCH GAMETIME, MATCH MATCHDATA, MATCH OVR ON|OFF: with OVR nowhere polling stops and OVR is no longer connected, the game
// stays chosen; with it somewhere the game chosen is "read" again a moment later.
function setFeeds(f) {
  Object.assign(feeds, f);
  const on = SITES.includes(feeds.gametime) || SITES.includes(feeds.matchdata), was = match.on;
  Object.assign(match, { on, polling: on && match.game !== null });
  if (!on) Object.assign(match, { connected: false, ovr: false });
  if (SITES.includes(feeds.gametime) && match.connected) match.score = Object.values(sections().matchdata.score || { h: match.score[0], a: match.score[1] });
  if (on !== was) event('OVR', ovrBody(), 'MATCH');
  matchInfo();
  if (on && !was && match.game) setTimeout(() => {
    if (!match.on || match.connected) return;
    Object.assign(match, { connected: true, ovr: true, last_update: match.last_update || stamp(new Date()) });
    event('OVR', ovrBody(), 'MATCH');
    matchInfo();
  }, 600);
}
const setOvr = on => setFeeds(on ? { gametime: 'ovr', matchdata: 'ovr' } : { gametime: null, matchdata: null });   // of both, for /fake/ovr?on=

/** A lane's songs in the order of its plan (RP-102), and that order put back: what comes after the one that plays or was played is next. */
const planOf = ln => [...[...ln.played].reverse().map(e => ({ e, st: 'x' })), ...[ln.foreground || ln.suspended].filter(Boolean).map(e => ({ e, st: 'p' })), ...[ln.background, ...ln.waiting].filter(Boolean).map(e => ({ e, st: 'w' }))];
function setPlan(a, ln, all) {
  const now = all.findIndex(s => s.st === 'p'), last = now >= 0 ? now : all.map(s => s.st).lastIndexOf('x');
  const e = s => s.e;
  ln.played = all.slice(0, now >= 0 ? now : last + 1).map(e).reverse();
  [ln.background = null, ...ln.waiting] = all.slice(last + 1).map(e);
  setTimeout(() => { event('LOADBG', ln.background ? { layer: a, ...ln.background, hot: true } : { layer: a, clip: null }); event('WAITING', { layer: a, waiting: ln.waiting, played: ln.played }); });
}
function endLane(a, reason, fade = 0) {
  const [c, l] = a.split('-'); const ln = channels[c].layers[l];
  if (!ln.foreground) return;
  event('END', { layer: a, clip: ln.foreground.clip, reason, ...(fade > 0 && !ln.foreground.paused ? { fade } : {}) });
  ln.played.unshift({ clip: ln.foreground.clip }); ln.foreground = null; delete started[a];
  if (ln.loop && !ln.background) { ln.background = { clip: ln.played.pop().clip, seek: 0 }; event('LOADBG', { layer: a, ...ln.background, hot: true }); }
  event('WAITING', { layer: a, waiting: ln.waiting, played: ln.played });
  // A covered lane comes back.
  for (const [ll, low] of Object.entries(channels[c].layers)) {
    if (low.suspended && +ll < +l && !Object.entries(channels[c].layers).some(([h, x]) => +h > +ll && x.foreground)) {
      low.foreground = low.suspended; low.suspended = null; started[`${c}-${ll}`] = Date.now() - low.foreground.position;
      event('RESUME', { layer: `${c}-${ll}`, clip: low.foreground.clip, position: low.foreground.position });
    }
  }
}

// ---------- game types (#49), as ovcp/src/gametype.rs does them (the checks the screen meets) ----------
const ICON_NAMES = ['music', 'crowd', 'mic', 'puck', 'net', 'pause', 'whistle', 'bolt', 'burst', 'horn', 'drum', 'bell', 'loop', 'trophy', 'swap', 'flag', 'star', 'clock'];
const iconOk = i => ICON_NAMES.includes(i) || /^[Mm][MmLlHhVvCcSsQqTtAaZz0-9.,+\-eE ]{1,1999}$/.test(i);
function readGameType(json) {
  let g;
  try { g = JSON.parse(json); } catch (e) { return { err: `not a game type file: ${e.message}` }; }
  if (!g || g.format !== 'rinkdj-game-type') return { err: 'not a game type file: "format" must be "rinkdj-game-type"' };
  if (g.version !== 1) return { err: '"version" must be 1' };
  for (const [i, l] of (g.lanes || []).entries()) {
    if (!/^\d+-\d+$/.test(l.lane || '')) return { err: `lane ${i + 1} in the file: "lane" must be an address like 1-20, not ${JSON.stringify(l.lane)}` };
    const who = `lane ${l.lane} (${JSON.stringify(l.name)})`;
    if (l.color != null && !/^#[0-9a-fA-F]{6}$/.test(l.color)) return { err: `${who}: "color" must be a colour like #4a7bd0, not ${JSON.stringify(l.color)}` };
    if (l.icon != null && !iconOk(l.icon)) return { err: `${who}: "icon" must be a built-in icon (${ICON_NAMES.join(', ')}) or SVG path data, not ${JSON.stringify(String(l.icon).slice(0, 40))}` };
  }
  return { g };
}
let sport = null; // #441
let show = null;  // #920
let transition = { kind: 'cut' }; // #419
function gameType(c, op, rawJson) {
  if (op === 'GET') {
    const lanesOut = [];
    for (const [ch, x] of Object.entries(channels)) for (const [l, ln] of Object.entries(x.layers)) {
      const clipsOf = [...(ln.played || []).slice().reverse(), ...(ln.foreground ? [ln.foreground] : []), ...(ln.background ? [ln.background] : []), ...(ln.waiting || [])].map(q => q.clip);
      lanesOut.push({ lane: `${ch}-${l}`, name: ln.name, ...(ln.color ? { color: ln.color } : {}), ...(ln.icon ? { icon: ln.icon } : {}), resume: !!ln.resume, auto: !!ln.auto, mix: ln.mix || 0, loop: !!ln.loop, clips: [...new Set(clipsOf)] });
    }
    return ['201 GAMETYPE OK', JSON.stringify({ format: 'rinkdj-game-type', version: 1, name: rawJson || 'My game type', lanes: lanesOut })];
  }
  const { g, err } = readGameType(c.raw || '');
  if (err) return [`403 GAMETYPE ERROR ${err}`];
  const lacking = [...new Set(g.lanes.map(l => +l.lane.split('-')[0]).filter(ch => !channels[ch]))];
  if (lacking.length) return [`401 GAMETYPE ERROR channel ${lacking[0]} is not in Engine's setup (default.toml)`];
  const missing = g.lanes.flatMap(l => (l.clips || []).map(x => typeof x === 'string' ? x : x.clip).filter(x => !(x in clips)).map(clip => ({ lane: l.lane, clip })));
  const now = Object.entries(channels).flatMap(([ch, x]) => Object.entries(x.layers).map(([l, ln]) => ({ lane: `${ch}-${l}`, name: ln.name, ln })));
  const playing = now.filter(x => x.ln.foreground || x.ln.suspended).map(x => x.lane);
  if (op === 'CHECK') {
    const has = a => now.some(x => x.lane === a);
    return ['201 GAMETYPE OK', JSON.stringify({ name: g.name, description: g.description ?? null,
      added: g.lanes.filter(l => !has(l.lane)).map(l => ({ lane: l.lane, name: l.name })),
      replaced: g.lanes.filter(l => has(l.lane)).map(l => ({ lane: l.lane, name: l.name, was: now.find(x => x.lane === l.lane).name })),
      removed: now.filter(x => !g.lanes.some(l => l.lane === x.lane)).map(x => ({ lane: x.lane, name: x.name })), missing, playing })];
  }
  if (op !== 'LOAD') return ['403 GAMETYPE ERROR'];
  if (playing.length) {
    const text = `stop the music first: ${playing.join(', ')} is playing, paused or covered`;
    return ['403 GAMETYPE ERROR ' + (c.ids ? JSON.stringify({ id: 'gametype.stop_music', values: { lanes: playing.join(', ') }, text }) : text)];
  }
  const had = Object.values(channels).some(x => Object.keys(x.layers).length);
  for (const x of Object.values(channels)) x.layers = {};
  for (const l of g.lanes) {
    const [ch, n] = l.lane.split('-');
    const list = (l.clips || []).map(x => typeof x === 'string' ? { clip: x, seek: 0 } : { clip: x.clip, seek: x.seek || 0 })
      .map(q => missing.some(m => m.lane === l.lane && m.clip === q.clip) ? { ...q, missing: true } : q);
    channels[ch].layers[n] = { ...lane(l.name, !!l.resume, null, !!l.auto), mix: l.mix ?? (l.auto ? 2000 : 0), loop: !!l.loop,
      ...(l.color ? { color: l.color.toLowerCase() } : {}), ...(l.icon ? { icon: l.icon } : {}), background: list[0] || null, waiting: list.slice(1) };
  }
  sport = g.sport ?? null;
  show = g.show ?? null;
  if (had) {
    if (match.game) byGame[match.game] = { match: { ...match }, events };   // for /fake/follow
    newMatch();
  }
  setTimeout(() => tellNew({ sport, show }));
  return ['201 GAMETYPE OK', JSON.stringify({ name: g.name, lanes: g.lanes.length, missing })];
}

/** Another game, from 0–0: nothing followed. Another game type is one too (#682). */
function newMatch() {
  Object.assign(match, { score: [0, 0], period: 0, clock: null, final: false, penalties: [], game: null, polling: false, connected: false, ovr: false });
  events = [];
}
function tellNew(more) {
  event('STATE', { ...more, channels: snapshot(), match: { ...match, ...sections(), events } });
  event('MATCHINFO', { score: match.score, period: match.period, clock: match.clock, final: match.final, penalties: match.penalties }, 'MATCH');
  event('OVR', ovrBody(), 'MATCH');
}

let pinRole = 'admin', oldEngine = false;   // the first one that pairs is the Admin
let pinBy = null;
/** The device has the role now, and whoever it is hears it. */
function setRole(name, role) {
  for (const d of [...devices, ...tokens.values()]) if (d.name === name) { d.role = role; if (role === 'dj' || role === 'admin') d.left = null; }
  for (const o of clients) if (o.screen === name) { o.role = role; o.access = role === 'viewer' ? 'readonly' : 'full'; }
  setTimeout(() => event('ROLE', { name, role }), 20);
}

function run(c, p) {
  const cmd = (p[0] || '').toUpperCase();
  const ok = code => `${code} ${cmd} OK`;
  if (!c.access) { c.access = PAIRING ? 'none' : 'full'; c.role = PAIRING ? '' : 'admin'; }
  const is = role => { c.role = role; c.access = role === 'viewer' ? 'readonly' : 'full'; };
  const before = ['HELLO', 'PAIR', 'PING', 'VERSION', 'BYE'];
  if ((c.access === 'none' && !before.includes(cmd))) return [`503 ${cmd} FAILED`];
  const least = cmd === 'UNPAIR' && p[1] === c.screen ? 'viewer' : needs(cmd, p);   // each may forget itself
  if (c.role && ROLES.indexOf(c.role) < ROLES.indexOf(least)) return [`403 ${cmd} ERROR ${JSON.stringify({ id: `refused.role.${least}`, text: "only an Admin may do that", values: {} })}`];
  switch (cmd) {
    case 'HELLO': {
      const i = p.findIndex(w => w.toUpperCase() === 'TOKEN');
      if (i > 0) {
        const t = tokens.get(p[i + 1]);
        if (!t || t.name !== p[2]) return [`503 ${cmd} FAILED`];
        is(t.role); c.name = c.screen = t.name;
      }
      return [ok(201), JSON.stringify({ server: 'OV DJ 0.1 (fake)', protocol: '0.1', access: c.access, ...(c.role && !oldEngine && { role: c.role }) })];
    }
    case 'PAIR': {
      if (p.length === 1 || p[1].toUpperCase() === 'ROLE') {
        if (oldEngine && p.length > 1) return ['403 PAIR ERROR'];   // a wrong PIN
        pinRole = (p[2] || 'volunteer').toLowerCase(); pinBy = c.screen || null;
        return [ok(201), JSON.stringify({ pin: PIN, seconds: 300, role: pinRole })];
      }
      if (p[1].toUpperCase() === 'LINK') {
        if (!kit) return ['501 PAIR FAILED'];
        link = { by: c.screen || null, role: (p[3] || 'volunteer').toLowerCase() };
        return [ok(201), JSON.stringify({ code: CODE, url: `${kit.wifi === 'venue' ? 'HTTPS://' + kit.address : 'HTTP://OVDJ.LOCAL'}/P/${CODE}`, seconds: 300, role: link.role, qr: QR_LINK })];
      }
      if (p[1].length === 16) {
        if (p[1] !== CODE || !link) return ['403 PAIR ERROR'];
        const { by, role } = link, token = crypto.randomBytes(32).toString('hex'), taken = n => [...tokens.values()].some(t => t.name === n);
        let name = p[2] || 'Device';
        for (let i = 2; taken(name); i++) name = `${p[2]} ${i}`;
        link = null; tokens.set(token, { name, role }); c.name = c.screen = name; is(role);
        setTimeout(() => event('PAIRED', { name, role, by }), 20);
        return [ok(201), JSON.stringify({ name, token, role, by })];
      }
      if (p[1] !== PIN || !p[2]) return ['403 PAIR ERROR'];
      const token = crypto.randomBytes(32).toString('hex'), role = (p[3] || '').toUpperCase() === 'READONLY' ? 'viewer' : pinRole;
      tokens.set(token, { name: p[2], role });
      is(role); c.name = c.screen = p[2];
      setTimeout(() => event('PAIRED', { name: p[2], role, by: pinBy }), 20);
      return [ok(201), JSON.stringify({ name: p[2], token, role })];
    }
    case 'UPDATE': {
      if (!update) return ['501 UPDATE FAILED'];
      if (p[1]) setTimeout(() => setUpdate({ state: p[1].toUpperCase() === 'LATER' ? 'ready' : 'waiting', version: update.version }), 50);
      return p[1] ? [ok(202)] : [ok(201), JSON.stringify(update)];
    }
    case 'OUTPUTLEVEL': {
      if (!kit) return ['501 OUTPUTLEVEL FAILED'];
      if (!p[1]) return [ok(201), JSON.stringify({ level })];
      if (levelFails) return ['500 OUTPUTLEVEL FAILED'];
      level = p[1].toLowerCase(); setTimeout(() => event('OUTPUTLEVEL', { level }), 20);
      return [ok(202)];
    }
    case 'NETWORK': {
      if (!kit) return ['501 NETWORK FAILED'];
      const op = (p[1] || '').toUpperCase();
      if (!op) return [ok(201), JSON.stringify({ ...kit, qr: kit.wifi === 'own' ? QR_WIFI : null })];
      if (op === 'SCAN') return [ok(201), JSON.stringify([{ name: 'Norrvik Arena', signal: 88, needs: 'password' }, { name: 'Norrvik Guest', signal: 71, needs: 'nothing' }, { name: 'Staff', signal: 50, needs: 'login' }, { name: 'Kiosk', signal: 22, needs: 'password' }])];
      if (op === 'OWN' && p[3] === 'password1') return ['403 NETWORK ERROR one of the first passwords that are guessed: choose another'];
      const wrong = op === 'JOIN' && p[3] && p[3] !== 'COUNTRY' && p[3] !== 'venue1234';
      if (op === 'OWN') Object.assign(kit, { wifi: 'own', venue: null, address: '10.42.0.1', error: null, error_id: null }, p[2] && p[2] !== 'COUNTRY' ? { own: p[2], password: p[3], new: false } : {});
      else if (!wrong) Object.assign(kit, { wifi: 'venue', venue: p[2], address: '192.168.7.31', new: false, error: null, error_id: null });
      const at = p.indexOf('COUNTRY', 3); if (at > 0) kit.country = p[at + 1];
      if (wrong) Object.assign(kit, { error: `could not join ${p[2]}, so Engine makes its own network again: check the password`, error_id: 'network.join', error_values: { name: p[2] } });
      setTimeout(() => { refuseUntil = Date.now() + 2500; for (const c of clients) c.sock.destroy(); }, 300);
      return [ok(202)];
    }
    case 'PAIRED': return [ok(200), ...[...devices, ...[...tokens.values()].map(t => ({ ...t, connected: [...clients].some(o => o.name === t.name), ...(kit ? { left: t.left === undefined ? 21600 : t.left, way: t.way || 'pin' } : {}) }))].map(d => JSON.stringify(d)), ''];
    case 'ROLE': {
      if (p[1] === 'Bench laptop') return ['403 ROLE ERROR {"id":"refused.last_admin","text":"this is the only Admin: make another device an Admin first","values":{}}'];
      setRole(p[1], p[2].toLowerCase());
      return [ok(202)];
    }
    case 'KEEP': {
      if (!kit) return ['501 KEEP FAILED'];
      const d = [...devices, ...tokens.values()].find(d => d.name === p[1]);
      if (!d) return ['404 KEEP ERROR'];
      d.left = p[2].toUpperCase() === 'ON' ? null : 21600;
      setTimeout(() => event('KEEP', { name: d.name, left: d.left }), 20);
      return [ok(202)];
    }
    case 'UNPAIR': {
      for (const [t, v] of tokens) if (v.name === p[1]) tokens.delete(t);
      devices = devices.filter(d => d.name !== p[1]);
      setTimeout(() => event('UNPAIRED', { name: p[1], why: 'forgotten' }), 20);
      return [ok(202)];
    }
    case 'SUBSCRIBE':
      if (p.some(t => t.toUpperCase() === 'HEALTH')) {
        if (!health) return ['400 SUBSCRIBE ERROR'];   // an older engine
        setTimeout(() => { if (clients.has(c)) c.send(`101 HEALTH\r\n${JSON.stringify({ seq: ++c.seq, ...health })}\r\n`); }, 5);
      }
      for (const t of (p.length > 1 ? p.slice(1) : ['STATE', 'TIME', 'MATCH'])) c.topics.add(t.toUpperCase());
      return [ok(201), JSON.stringify(state(c))];
    case 'UNSUBSCRIBE': if (p.length > 1) for (const t of p.slice(1)) c.topics.delete(t.toUpperCase()); else c.topics.clear(); return [ok(202)];
    case 'MESSAGES': c.ids = (p[1] || '').toUpperCase() === 'IDS'; return [ok(202)];
    case 'INFO': return [ok(201), JSON.stringify({ channels: snapshot(), match: { ...match, ...sections(), events } })];
    case 'CHECK': return [ok(201), JSON.stringify(check())];
    case 'PING': return [ok(201), 'PONG'];
    case 'PAUSE': case 'RESUME': {
      // Explicit, as the real server: pausing a paused lane (or resuming a playing one) is OK and changes nothing.
      const a = p[1] || ''; const [ch, l] = a.split('-'); const ln = channels[ch]?.layers[l];
      if (!ln) return ['401 ' + cmd + ' ERROR'];
      if (!ln.foreground) return ['403 ' + cmd + ' ERROR'];
      const want = cmd === 'PAUSE';
      if (ln.foreground.paused !== want) {
        if (want) { ln.foreground.position = pos(a); delete started[a]; } else started[a] = Date.now() - ln.foreground.position;
        ln.foreground.paused = want;
        setTimeout(() => event(cmd, { layer: a, clip: ln.foreground.clip, position: ln.foreground.position }));
      }
      return [ok(202)];
    }
    case 'SESSION': {
      const op = (p[1] || '').toUpperCase();
      if (op !== 'NEW' && op !== 'LOAD' && op !== 'RESTART') return ['400 ERROR', p.join(' ')];
      if (Object.values(channels).some(c => Object.values(c.layers).some(l => l.foreground || l.suspended))) return ['403 SESSION ERROR'];
      if (op === 'LOAD' && p[2] !== session.name) return ['404 SESSION ERROR'];
      for (const c of Object.values(channels)) for (const l of Object.values(c.layers)) { if (op === 'RESTART' && l.played?.length) { const all = [...l.played].reverse().concat(l.background || [], l.waiting || []); l.background = all.shift(); l.waiting = all; } l.played = []; if (op === 'NEW') { l.background = null; l.waiting = []; } }
      newMatch();
      if (op === 'NEW') session = { name: null, modified: false };
      setTimeout(() => tellNew({}));
      return [ok(202)];
    }
    case 'STREAMING': {
      const op = (p[2] || '').toUpperCase(), box = spotify && spotify.keep !== null, to = more => setTimeout(() => setSpotify(more), 20);
      if (p[1]?.toUpperCase() === 'TRACKS') return [ok(200), ...tracks.map(t => JSON.stringify(t)), ''];
      if (!spotify) return ['501 STREAMING ERROR'];
      // a playlist's or an album's link (#922): as many songs as its ID says last, NNN; ID 0000… is somebody else's, 0002… needs a new login
      if (p[1]?.toUpperCase() === 'LINK') {
        const [, kind, id] = /(track|album|playlist)[/:](\w{22})/.exec(p[2] || '') || [];
        if (!kind) return ['403 STREAMING ERROR not a Spotify track, album or playlist'];
        if (spotify.state !== 'ready') return ['503 STREAMING FAILED Log in to Spotify first'];
        if (id.startsWith('0000')) return [`404 STREAMING ERROR ${JSON.stringify({ id: 'refused.spotify_not_yours', text: engineWords['refused.spotify_not_yours'] })}`];
        if (id.startsWith('0002')) return [`503 STREAMING FAILED ${JSON.stringify({ id: 'refused.spotify_ask_again', text: engineWords['refused.spotify_ask_again'] })}`];
        const n = kind === 'track' ? 1 : +id.slice(-3) || 3, [A, B] = [['Midnight', 'Sugar', 'Rooftop', 'Slow', 'Borrowed', 'Velvet', 'Paper'], ['Ferry', 'Static', 'Weather', 'Motion', 'Car']];
        const of = Array.from({ length: n }, (_, i) => ({ clip: `spotify:track:${id.slice(0, 18)}${String(i).padStart(4, '0')}`, title: `${A[i % 7]} ${B[i % 5]}`, artist: 'Made Up', length: 180000 + i * 1000 }));
        for (const t of of) { clips[t.clip] = t.length; if (!tracks.some(x => x.clip === t.clip)) tracks.push(t); }
        return [ok(201), JSON.stringify(of)];
      }
      if (op === 'LOGIN') { to({ state: 'login', url: 'https://accounts.spotify.com/authorize?client_id=made-up', device: box ? c.name : null, keep: box ? false : null, text: null }); return [ok(201), 'https://accounts.spotify.com/authorize?client_id=made-up']; }
      if (op === 'CODE') { if (!/code=good/.test(p[3] || '')) return ['403 STREAMING ERROR another login']; to({ state: 'ready', user: 'Robin', url: null }); return [ok(202)]; }
      if (op === 'LOGOUT') { to({ state: 'out', user: null, url: null, device: null, keep: box ? false : null, text: null }); return [ok(202)]; }
      if (op === 'APP') { to({ state: 'out', user: null, url: null, device: null, keep: box ? false : null, app: p[3] }); return [ok(202)]; }
      if (op === 'KEEP') { if (c.name !== spotify.device) return ['403 STREAMING ERROR another device\'s']; to({ keep: p[3].toUpperCase() === 'ON' }); return [ok(202)]; }
      return ['501 STREAMING ERROR'];
    }
    case 'THUMBNAIL': return pictures.has(p[2]) ? [ok(201), PICTURE] : ['404 THUMBNAIL ERROR'];
    case 'CLS': return [ok(200), ...Object.entries(clips).filter(([k]) => !k.startsWith('spotify:')).map(([k, v]) => `${k} ${v}`), ''];
    case 'PLAY': {
      const a = p[1] || ''; const [ch, l] = a.split('-'); const ln = channels[ch]?.layers[l];
      if (!ln) return ['404 PLAY ERROR'];
      // over to the lane it is set to go to (#220), in half a second here
      if ((p[2] || '').toUpperCase() === 'THEN') {
        if (!ln.then || !ln.foreground) return ['403 PLAY ERROR'];
        const to = channels[ln.then.lane.split('-')[0]].layers[ln.then.lane.split('-')[1]];
        if (!to.background && !to.suspended) return ['404 PLAY ERROR'];
        setTimeout(() => {
          event('HANDOVER', { layer: a, to: ln.then.lane, mix: ln.then.mix ?? 4000 });
          endLane(a, 'STOPPED');
          to.foreground = to.suspended || { ...to.background, position: 0, length: clips[to.background.clip] || 120000, paused: false };
          if (!to.suspended) to.background = null;
          to.suspended = null; started[ln.then.lane] = Date.now();
          event('PLAY', { layer: ln.then.lane, clip: to.foreground.clip, position: to.foreground.position, length: to.foreground.length, in: 400 });
        });
        return [ok(202)];
      }
      // PLAY lane clip plays that clip and leaves the cue as it is.
      const named = p[2] && !/^(SEEK|MIX)$/i.test(p[2]) ? p[2] : null;
      if (named && !(named in clips)) return ['404 PLAY ERROR'];
      if (!named && !ln.background) return ['404 PLAY ERROR'];
      // Cover the lower lanes of the channel: resume lanes are suspended, the others end.
      const out = [ok(202)];
      setTimeout(() => {
        for (const [ll, low] of Object.entries(channels[ch].layers)) {
          if (+ll < +l && low.foreground) {
            if (low.resume) { low.foreground.position = pos(`${ch}-${ll}`); low.suspended = low.foreground; low.foreground = null; delete started[`${ch}-${ll}`]; event('SUSPEND', { layer: `${ch}-${ll}`, clip: low.suspended.clip, position: low.suspended.position }); }
            else endLane(`${ch}-${ll}`, 'COVERED');
          }
        }
        // two taps at once: the first took the cue, the second has nothing left to play
        if (!named && !ln.background) return;
        if (ln.foreground) endLane(a, 'STOPPED');
        const clip = named || ln.background.clip;
        ln.foreground = { clip, position: 0, length: clips[clip] || 120000, paused: false }; if (!named) ln.background = null; started[a] = Date.now();
        event('PLAY', { layer: a, clip, position: 0, length: ln.foreground.length });
        // The next one moves up to the cue.
        if (!named && ln.waiting.length) { ln.background = ln.waiting.shift(); event('LOADBG', { layer: a, ...ln.background, hot: true }); event('WAITING', { layer: a, waiting: ln.waiting, played: ln.played }); }
      });
      return out;
    }
    case 'TRANSITION': {
      if (!p[1]) return [ok(201), JSON.stringify(transition)];
      const [kind, n] = [String(p[2]).toLowerCase(), +p[3]];
      transition = kind === 'cut' ? { kind } : kind === 'crossfade' ? { kind, length: n || 4000 } : { kind, beats: n || 8, lanes: ['1-60'] };
      setTimeout(() => event('TRANSITION', transition));
      return [ok(202)];
    }
    case 'STOP': {
      // One lane, as the real server (a bare channel is 401): the song goes to Played, the cue stays.
      const a = p[1] || ''; const [ch, l] = a.split('-'); const ln = channels[ch]?.layers[l];
      if (!ln) return ['401 STOP ERROR'];
      lastStop = p.join(' ');
      setTimeout(() => {
        if (ln.suspended) { event('END', { layer: a, clip: ln.suspended.clip, reason: 'STOPPED' }); ln.played.unshift({ clip: ln.suspended.clip }); ln.suspended = null; event('WAITING', { layer: a, waiting: ln.waiting, played: ln.played }); }
        else if (ln.hold && ln.foreground && !ln.foreground.paused) { ln.foreground.paused = true; event('PAUSE', { layer: a }); }   // it waits there; the next one ends it
        else endLane(a, 'STOPPED', p[2] === 'MIX' ? +p[3] : 0);
        if (!Object.values(channels).some(c => Object.values(c.layers).some(x => x.foreground && !x.foreground.paused))) event('HUSH', { fade: p[2] === 'MIX' ? +p[3] : 0 });
      });
      return [ok(202)];
    }
    case 'LOADBG': {
      // Adds to the lane: the first is the cue, later ones wait behind it. REPLACE takes the cue's place.
      const a = p[1] || ''; const [ch, l] = a.split('-'); const ln = channels[ch]?.layers[l];
      if (!ln) return ['401 LOADBG ERROR'];
      if (!(p[2] in clips)) return ['404 LOADBG ERROR'];
      if (/^PLAN$/i.test(p[3] || '')) {   // LOADBG lane clip PLAN n (RP-102)
        const all = planOf(ln);
        if (!(+p[4] >= 1 && +p[4] <= all.length + 1)) return ['403 LOADBG ERROR'];
        all.splice(+p[4] - 1, 0, { e: { clip: p[2], seek: 0 }, st: 'w' }); setPlan(a, ln, all);
        return [ok(202)];
      }
      if (!ln.background || /^REPLACE$/i.test(p[3] || '')) { ln.background = { clip: p[2], seek: 0 }; setTimeout(() => event('LOADBG', { layer: a, clip: p[2], seek: 0, hot: true })); }
      else { ln.waiting.push({ clip: p[2], seek: 0 }); setTimeout(() => event('WAITING', { layer: a, waiting: ln.waiting, played: ln.played })); }
      return [ok(202)];
    }
    case 'MOVE': {   // MOVE lane PLAN from to [COUNT k] [TO lane]; `to` is counted without what is moved
      const at = a => { const [ch, l] = String(a).split('-'); return channels[ch]?.layers[l]; };
      const k = +p[p.indexOf('COUNT') + 1] && p.includes('COUNT') ? +p[p.indexOf('COUNT') + 1] : 1, b = p.includes('TO') ? p[p.indexOf('TO') + 1] : p[1], ln = at(p[1]), to = at(b);
      if (!ln || !to || p[2] !== 'PLAN') return ['401 MOVE ERROR'];
      const all = planOf(ln), go = all.splice(+p[3] - 1, k), dest = to === ln ? all : planOf(to);
      if (go.length !== k || go.some(s => s.st === 'p') || !(+p[4] >= 1 && +p[4] <= dest.length + 1)) return ['403 MOVE ERROR'];
      dest.splice(+p[4] - 1, 0, ...(to === ln ? go : go.map(s => ({ ...s, st: 'w' }))));
      if (to !== ln) setPlan(p[1], ln, all);
      setPlan(b, to, dest);
      return [ok(202)];
    }
    case 'CLEAR': {
      // CLEAR lane n: entry n goes (1 is the cue, the next moves up).
      const a = p[1] || ''; const [ch, l] = a.split('-'); const ln = channels[ch]?.layers[l]; if (!ln) return ['401 CLEAR ERROR'];
      if (/^PLAN$/i.test(p[2] || '')) {   // CLEAR lane PLAN n [COUNT k]
        const all = planOf(ln), k = +p[5] || 1, go = all.slice(+p[3] - 1, +p[3] - 1 + k);
        if (go.length !== k || go.some(s => s.st === 'p')) return ['403 CLEAR ERROR'];
        all.splice(+p[3] - 1, k); setPlan(a, ln, all);
        return [ok(202)];
      }
      const list = [ln.background, ...ln.waiting].filter(Boolean); const n = +p[2];
      if (!(n >= 1 && n <= list.length)) return ['403 CLEAR ERROR'];
      list.splice(n - 1, 1); ln.background = list.shift() || null; ln.waiting = list;
      setTimeout(() => { if (n === 1) event('LOADBG', ln.background ? { layer: a, ...ln.background, hot: true } : { layer: a, clip: null }); event('WAITING', { layer: a, waiting: ln.waiting, played: ln.played }); });
      return [ok(202)];
    }
    case 'LANE': {
      const op = (p[1] || '').toUpperCase(), a = p[2] || ''; const [ch, l] = a.split('-');
      if (!channels[ch]) return ['401 LANE ERROR'];
      if (op === 'ADD') {
        if (!(+l > 0) || channels[ch].layers[l] || !p[3]) return ['403 LANE ERROR'];
        const loop = p.slice(4).join(' ').toUpperCase().includes('LOOP ON');
        channels[ch].layers[l] = { ...lane(p[3], false, null), loop };
        setTimeout(() => event('LANE', { layer: a, name: p[3], resume: false, auto: false, mix: 0, volume: 1.0, loop }));
        return [ok(202)];
      }
      if (op === 'REMOVE') {
        const ln = channels[ch].layers[l]; if (!ln) return ['404 LANE ERROR'];
        if (ln.foreground || ln.suspended) return ['403 LANE ERROR'];
        delete channels[ch].layers[l];
        setTimeout(() => event('LANE', { layer: a, removed: true }));
        return [ok(202)];
      }
      // how it plays (#822): LANE SET ch-layer AUTO|SHUFFLE|LOOP ON|OFF
      if (op === 'SET' && /^(AUTO|SHUFFLE|LOOP)$/i.test(p[3] || '') && /^(ON|OFF)$/i.test(p[4] || '')) {
        const ln = channels[ch].layers[l]; if (!ln) return ['404 LANE ERROR'];
        ln[p[3].toLowerCase()] = p[4].toUpperCase() === 'ON';
        setTimeout(() => event('LANE', { layer: a, name: ln.name, auto: !!ln.auto, shuffle: !!ln.shuffle, loop: !!ln.loop }));
        return [ok(202)];
      }
      return ['400 ERROR', p.join(' ')];
    }
    case 'GAMETYPE': return gameType(c, (p[1] || '').toUpperCase(), p[2]);
    case 'MIXER': {
      const ch = channels[p[1]]; if (!ch) return ['404 MIXER ERROR'];
      // MIXER ch OUTPUT [n MUTE [ON|OFF]] (#58)
      if ((p[2] || '').toUpperCase() === 'OUTPUT') {
        if (!p[3]) return [ok(200), ...ch.outputs.map(o => `${o.output} ${JSON.stringify(o.name)} ${o.state} MUTE ${o.muted ? 'ON' : 'OFF'}`), ''];
        const o = ch.outputs[+p[3] - 1];
        if (o && (p[4] || '').toUpperCase() === 'TEST') return [Object.values(ch.layers).some(l => l.foreground && !l.foreground.paused) ? '403 MIXER ERROR' : ok(202)];
        if (!o || (p[4] || '').toUpperCase() !== 'MUTE') return ['403 MIXER ERROR'];
        if (!p[5]) return ['201 MIXER OK', o.muted ? 'ON' : 'OFF'];
        const m = p[5].toUpperCase() === 'ON';
        if (o.muted !== m) { o.muted = m; setTimeout(() => outputEvent(p[1])); }
        return [ok(202)];
      }
      if ((p[2] || '').toUpperCase() === 'DUCK') { ch.duck = +p[3]; setTimeout(() => event('MIXER', { channel: +p[1], property: 'DUCK', level: ch.duck, duration: +p[4] || 0 })); return [ok(202)]; }
      return ['403 MIXER ERROR'];
    }
    case 'MATCH': {
      const op = (p[1] || '').toUpperCase();
      if (op === 'INFO') return [ok(201), JSON.stringify({ ...match, ...sections(), events })];
      if (op === 'SET') {
        // By hand always works, until OVR's next report (/fake/ovr?report=true, #191).
        // The teams by hand (#77): HOMENAME "x" HOMECODE x AWAYNAME "x" AWAYCODE x, as the server cleans them.
        if (/^(HOME|AWAY)(NAME|CODE)$/i.test(p[2] || '')) {
          for (let i = 2; i + 1 < p.length; i += 2) {
            const k = p[i].toUpperCase(), side = k.startsWith('HOME') ? 'home' : 'away', v = p[i + 1].trim();
            if (k.endsWith('NAME')) match[side] = v ? { name: v.slice(0, 40), code: v.replace(/[^\p{L}\p{N}]/gu, '').slice(0, 3).toUpperCase() } : null;
            else if (match[side] && v) match[side].code = v.slice(0, 4).toUpperCase();
          }
          setTimeout(() => event('MATCHINFO', { score: match.score, period: match.period, clock: match.clock, final: match.final, home: match.home, away: match.away, penalties: match.penalties }, 'MATCH'));
          return [ok(202)];
        }
        // the time by hand (#687), as the engine reads it: PERIOD n CLOCK mm:ss RUN ON
        if (/^(PERIOD|CLOCK|RUN)$/i.test(p[2] || '')) {
          for (let i = 2; i + 1 < p.length; i += 2) {
            const k = p[i].toLowerCase();
            if (k === 'clock' && !/^\d+:[0-5]\d$/.test(p[i + 1])) return ['403 MATCH ERROR'];
            match[k === 'run' ? 'running' : k] = k === 'period' ? +p[i + 1] : k === 'run' ? p[i + 1].toUpperCase() === 'ON' : p[i + 1];
          }
          // a period alone begins at its start, and its clock stands (#766)
          if (/ PERIOD /i.test(` ${p.join(' ')} `) && !p.some(x => /^CLOCK$/i.test(x))) {
            const [min] = match.format.length.split(':');
            if (match.period > match.format.periods) match.period = 'OT';
            match.clock = `${String((match.period === 'OT' ? match.format.periods : match.period - 1) * +min).padStart(2, '0')}:00`;
            match.running = false;
          }
          setTimeout(() => event('MATCHINFO', { period: match.period, clock: match.clock, running: match.running ?? null }, 'MATCH'));
          return [ok(202)];
        }
        const side = (p[2] || '').toUpperCase(), n = +p[3];
        if (!['HOME', 'AWAY'].includes(side) || !(n >= 0)) return ['403 MATCH ERROR'];
        const sc = [...match.score]; sc[side === 'HOME' ? 0 : 1] = n;
        if (sc[0] !== match.score[0] || sc[1] !== match.score[1]) {
          match.score = sc;
          setTimeout(() => event('MATCHINFO', { score: match.score, period: match.period, clock: match.clock, final: match.final, penalties: match.penalties }, 'MATCH'));
        }
        return [ok(202)];
      }
      if (op === 'FORMAT') {
        const to = formats.find(o => o.name.toLowerCase() === (p[3] || '').toLowerCase());
        if ((p[2] || '').toUpperCase() !== 'USE' || !to) return ['404 MATCH ERROR'];
        match.format = to;
        setTimeout(() => event('MATCHINFO', { format: to, period: match.period, clock: match.clock }, 'MATCH'));
        return [ok(202)];
      }
      if (op === 'LOG') return [ok(200), ...events.map(e => JSON.stringify(e)), ''];
      if (op === 'GAMES') return [ok(201), JSON.stringify(siteGames[source] || games)];
      if (op === 'ROSTER') return roster && match.game === '1195846' ? [ok(201), JSON.stringify(roster)] : ['404 MATCH ERROR'];   // the one game with a line-up
      if (op === 'READ' || op === 'UNREAD') {
        const e = events.find(x => x.id === p[2]); if (!e) return ['404 MATCH ERROR'];
        e.read = op === 'READ'; if (op === 'READ') delete e.changed;
        setTimeout(() => event('MATCH', e, 'MATCH'));
        return [ok(202)];
      }
      if (op === 'GAMETIME' || op === 'MATCHDATA') {
        const v = (p[2] || '').toUpperCase();
        if (!v) return ['402 MATCH ERROR'];
        if (v !== 'OFF' && !SITES.includes(v.toLowerCase())) return ['403 MATCH ERROR'];
        const site = v === 'OFF' ? null : v.toLowerCase(), both = !!site && site !== source;
        if (both) source = site;   // at once: MATCH GAMES may be the next line
        setTimeout(() => takeFrom(op.toLowerCase(), site, both));
        return [ok(202)];
      }
      if (op === 'OVR') {
        const v = (p[2] || '').toUpperCase();
        if (!v) return ['402 MATCH ERROR'];
        if (v !== 'ON' && v !== 'OFF') return ['400 MATCH ERROR'];
        setTimeout(() => setFeeds({ matchdata: v === 'ON' ? 'ovr' : null }));
        return [ok(202)];
      }
      if (op === 'GAME') {
        const g = (p[2] || '').toUpperCase() === 'OFF' ? null : p[2];
        if (g === match.game) return [ok(202)];
        follow(g);
        return [ok(202)];
      }
      return ['400 ERROR', p.join(' ')];
    }
    case 'BYE': return [ok(202)];
    default: return ['400 ERROR', p.join(' ')];
  }
}

let storm = null;
let silentUntil = 0, hold = '', lose = '', lastStop = null, lagMs = 0;
const received = [], ran = [];
const remembered = new Map();   // HELLO name (else the connection) → Map(REQ id → {reply, at})
const lately = new Map();       // who has just paired, by the whole line → {reply, at, as}
const silent = () => Date.now() < silentUntil;

function onLine(c, line) {
  if (!line.trim() || silent()) return;
  let p = split(line), req = null;
  if ((p[0] || '').toUpperCase() === 'REQ') { req = p[1]; p = p.slice(2); }
  // A game type is JSON, the rest of the line as it is.
  const gt = /^(?:REQ \S+ )?GAMETYPE (?:LOAD|CHECK) (.*)$/i.exec(line.trim());
  c.raw = gt ? gt[1] : null;
  received.push({ req, cmd: p.join(' ') });
  if (lose && p.join(' ').toUpperCase().startsWith(lose)) return;
  if ((p[0] || '').toUpperCase() === 'HELLO') {
    c.name = p[2] || null;
    // The same screen again: the older connection is closed.
    for (const o of clients) if (o !== c && o.name && o.name === c.name) o.sock.destroy();
  }
  const key = c.name ? '@' + c.name : c;
  const mem = remembered.get(key) || new Map(); remembered.set(key, mem);
  const was = req && mem.get(req);
  if (was && Date.now() - was.at < 60000) { c.send(was.reply); return; }   // a resend: the same reply, not run again
  const pair = /^PAIR (?=\d{6} |\w{16} )/i.test(p.join(' ')) && req && `${req} ${p.join(' ')}`, told = pair && lately.get(pair);
  if (told && Date.now() - told.at < 60000) { Object.assign(c, told.as); c.send(told.reply); return; }   // paired a moment ago, and did not hear of it (#1024)
  const reply = run(c, p);
  ran.push(p.join(' '));
  if (req) reply[0] = `RES ${req} ${reply[0]}`;
  const text = reply.map(l => l + '\r\n').join('');
  if (req) mem.set(req, { reply: text, at: Date.now() });
  if (pair && /^RES \S+ 201/.test(text)) lately.set(pair, { reply: text, at: Date.now(), as: { role: c.role, access: c.access, screen: c.screen } });
  if (hold && p.join(' ').toUpperCase().startsWith(hold)) return;   // run, but the reply is lost on the way
  c.send(text);
}

// TIME once a second, and songs that end.
setInterval(() => {
  for (const [a, s] of Object.entries(started)) {
    const [c, l] = a.split('-'); const fg = channels[c].layers[l].foreground;
    if (!fg) continue;
    if (Date.now() - s >= fg.length) { endLane(a, 'FINISHED'); continue; }
    if (!silent()) for (const cl of clients) if (cl.topics.has('TIME')) { cl.seq++; cl.send(`101 TIME\r\n${JSON.stringify({ seq: cl.seq, layer: a, position: Date.now() - s })}\r\n`); }
  }
}, 1000);

// SPECTRUM (RP-97, RP-107): what a file sounds like, made up; nothing for Spotify, and zeros once when a channel goes silent.
// /fake/loud?lufs=-9&peak=-2: just that loud, until /fake/loud without them; &quiet=1: it comes no more.
let loud = {};
const sounded = new Set();
setInterval(() => {
  const to = [...clients].filter(c => c.topics.has('SPECTRUM'));
  if (silent() || loud.quiet) return;
  for (const ch of new Set([...Object.keys(channels), ...sounded])) {
    const on = Object.entries(channels[ch]?.layers || {}).some(([l, x]) => x.foreground && !x.foreground.paused && !x.foreground.clip.startsWith('spotify:') && started[`${ch}-${l}`]);
    if (!on && !sounded.delete(ch)) continue;
    if (on) sounded.add(ch);
    const t = Date.now() / 1000, beat = Math.exp(-5 * (t * 2 % 1)), hill = (k, at, wide) => Math.exp(-(((k - at) / wide) ** 2));
    const bands = Array.from({ length: 56 }, (_, k) => !on ? 0 : Math.max(0, Math.min(99, Math.round((loud.lufs ? 40 : 22) + 62 * beat * hill(k, 9, 4) + 46 * hill(k, 24 + 5 * Math.sin(t * 1.3), 3) * (.6 + .4 * Math.sin(t * 7)) + 40 * hill(k, 39 + 3 * Math.sin(t * 2.1), 2) * (.5 + .5 * Math.sin(t * 11)) - k * .2))));
    const body = { channel: +ch, bands, lufs: !on ? null : loud.lufs ? +loud.lufs : Math.round(-140 + 8 * Math.sin(t / 3)) / 10, peak: !on ? null : loud.peak ? +loud.peak : Math.round(-120 + 80 * beat) / 10 };
    for (const c of to) { c.seq++; c.send(`101 SPECTRUM\r\n${JSON.stringify({ seq: c.seq, ...body })}\r\n`); }
  }
}, 40);

// ---------- a minimal WebSocket (RFC 6455: text frames, close, ping) ----------
function upgrade(req, sock) {
  const key = req.headers['sec-websocket-key'];
  const accept = crypto.createHash('sha1').update(key + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  sock.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  const frame = text => {
    const b = Buffer.from(text); let h;
    if (b.length < 126) h = Buffer.from([0x81, b.length]);
    else if (b.length < 65536) { h = Buffer.alloc(4); h[0] = 0x81; h[1] = 126; h.writeUInt16BE(b.length, 2); }
    else { h = Buffer.alloc(10); h[0] = 0x81; h[1] = 127; h.writeBigUInt64BE(BigInt(b.length), 2); }
    if (!sock.destroyed) sock.write(Buffer.concat([h, b]));
  };
  // /fake/lag: everything to this screen goes out that much later, in order (nothing overtakes when the lag ends).
  let lastAt = 0;
  const c = { topics: new Set(), seq: 0, sock, send: text => {
    const now = Date.now(), at = Math.max(now + lagMs, lastAt);
    lastAt = at;
    if (at <= now) frame(text); else setTimeout(() => frame(text), at - now);
  } };
  clients.add(c);
  let buf = Buffer.alloc(0);
  sock.on('data', d => {
    buf = Buffer.concat([buf, d]);
    for (;;) {
      if (buf.length < 2) return;
      const op = buf[0] & 15; let len = buf[1] & 127, o = 2;
      if (len === 126) { if (buf.length < 4) return; len = buf.readUInt16BE(2); o = 4; }
      else if (len === 127) { if (buf.length < 10) return; len = Number(buf.readBigUInt64BE(2)); o = 10; }
      const masked = buf[1] & 128; const mask = masked ? buf.subarray(o, o + 4) : null; if (masked) o += 4;
      if (buf.length < o + len) return;
      const data = Buffer.from(buf.subarray(o, o + len)); buf = buf.subarray(o + len);
      if (mask) for (let i = 0; i < data.length; i++) data[i] ^= mask[i & 3];
      if (op === 8) { sock.end(Buffer.from([0x88, 0])); return; }
      if (op === 9) { if (silent()) continue; sock.write(Buffer.concat([Buffer.from([0x8a, data.length]), data])); continue; }
      if (op === 1) for (const l of data.toString().split(/\r?\n/)) onLine(c, l);
    }
  });
  const gone = () => clients.delete(c);
  sock.on('close', gone); sock.on('error', gone);
}

// ---------- HTTP ----------
function setUpdate(u) { update = { running: '1.0', arch: 'aarch64', at: Date.now(), ...u }; event('UPDATE', update, 'STATE'); }
const server = http.createServer((req, res) => {
  const u = new URL(req.url, 'http://x');
  // a kit's update (#490): the bytes are counted; one that begins with "bad" is refused as the kit does it, "slow" is never done
  if (u.pathname === '/update' && req.method === 'POST') {
    let n = 0, first = null;
    req.on('data', d => { first ??= d.toString('latin1', 0, 4); n += d.length; });
    req.on('close', () => ran.push(`sent ${n}`));
    req.on('end', () => {
      if (first === 'slow') return;
      const bad = first.startsWith('bad');
      setUpdate(bad ? { state: 'refused', why: 'signature', by: 'screen' } : { state: 'waiting', version: '1.1', by: 'screen' });
      res.writeHead(bad ? 400 : 200, { 'content-type': 'application/json' });
      res.end(JSON.stringify(bad ? { error: 'signature' } : { ok: true }));
    });
    return;
  }
  const code = /^\/p\/([0-9a-z]{16})$/i.exec(u.pathname);
  if (code) { res.writeHead(303, { location: `/#pair=${code[1].toUpperCase()}` }); return res.end(); }
  // a box on a network that is not its own (#664), after /fake/encrypted
  if (encrypted && u.pathname === '/') { res.writeHead(307, { 'x-ovdj-only-encrypted': 'yes', location: `http://localhost:${req.socket.localPort}/fake/https` }); return res.end(); }
  if (u.pathname === '/fake/https') { res.setHeader('content-type', 'text/html'); return res.end('<title>The encrypted page</title>'); }
  if (u.pathname.startsWith('/fake/')) {
    // /fake/picture?clip=goals/glory-days: that file has a cover from now on, and MEDIA says it changed.
    if (u.pathname === '/fake/picture') { pictures.add(u.searchParams.get('clip')); event('MEDIA', { added: [u.searchParams.get('clip')], removed: [], renamed: [] }, 'STATE'); return res.end('ok'); }
    const q = Object.fromEntries(u.searchParams);
    switch (u.pathname) {
      case '/fake/silence': silentUntil = Date.now() + (+q.ms || 0); break;
      case '/fake/waits': { const [c, l] = q.lane.split('-'); channels[c].layers[l].hold = q.on === '1'; event('LANE', { layer: q.lane, name: channels[c].layers[l].name }); break; }
      case '/fake/pinrole': pinRole = q.role; pinBy = null; break;
      case '/fake/hold': hold = (q.cmd || '').toUpperCase(); break;
      case '/fake/lose': lose = (q.cmd || '').toUpperCase(); break;
      case '/fake/encrypted': encrypted = !q.back; refuseUntil = encrypted ? Infinity : 0; if (encrypted) for (const c of clients) c.sock.destroy(); break;
      case '/fake/lag': lagMs = +q.ms || 0; break;
      case '/fake/log': res.end(JSON.stringify({ received, ran, lastStop, score: match.score, session })); return;
      case '/fake/drop': refuseUntil = Date.now() + (+q.ms || 0); for (const c of clients) c.sock.destroy(); break;
      // A server with channels and no lanes (#47: a fresh one, before a game type is loaded), and back (?back=1).
      case '/fake/nolanes': {
        if (q.back) { Object.assign(channels, JSON.parse(noLanes || '{}')); noLanes = null; }
        else { noLanes = noLanes || JSON.stringify(channels); for (const x of Object.values(channels)) x.layers = {}; }
        event('STATE', { channels: snapshot(), match: { ...match, ...sections(), events } });
        break;
      }
      // A server with no channels set up (no default.toml, #47), and back (?back=1).
      case '/fake/nochannels': {
        if (q.back) { Object.assign(channels, JSON.parse(noChannels || '{}')); noChannels = null; }
        else { noChannels = noChannels || JSON.stringify(channels); for (const c of Object.keys(channels)) delete channels[c]; }
        event('STATE', { channels: snapshot(), match: { ...match, ...sections(), events } });
        break;
      }
      // ?state=lost&error=…: every output of both channels (no standby left); with &output=1 only that output.
      // ?count=1: each channel has its main output only (no standby), ?count=2 back (both as at start).
      case '/fake/output': for (const c of [1, 2]) {
        if (q.count) channels[c].outputs = outs().slice(0, +q.count);
        else for (const o of channels[c].outputs) if (!q.output || o.output === +q.output) { o.state = q.state || 'ok'; o.error = q.error || null; }
        outputEvent(c);
      } break;
      // ?home=none|missing&away=none&officials=none: a line-up not published (MATCH ROSTER 404 when all are), else all.
      case '/fake/roster': {
        roster = rosterFull();
        for (const k of ['home', 'away']) if (q[k] === 'none') roster[k] = null;
        if (q.officials === 'none') { roster.referees = []; roster.linesmen = []; }
        if (!roster.home && !roster.away && !roster.referees.length) roster = null;
        break;
      }
      // Before puck drop: the game followed starts in ?mins= minutes, nothing played yet.
      case '/fake/pregame': {
        const d = new Date(Date.now() + (+q.mins || 8) * 60000), p2 = n => String(n).padStart(2, '0');
        const g = games.find(x => x.id === match.game); if (g) { g.time = `${p2(d.getHours())}:${p2(d.getMinutes())}`; g.status = 'later'; }
        Object.assign(match, { score: [0, 0], period: 0, clock: null, penalties: [], connected: true, last_update: stamp(new Date()),
          home: match.home || { name: 'Norrtuna HC', code: 'NOR' }, away: match.away || { name: 'Hamreby IK', code: 'HAM' } });
        event('OVR', ovrBody(), 'MATCH');
        event('MATCHINFO', { score: match.score, period: 0, clock: null, final: false, penalties: [], home: match.home, away: match.away }, 'MATCH');
        break;
      }
      case '/fake/loud': loud = q; break;
      // /fake/show?score=off&clock=off: what In-game shows of the match (#920); without any, all of it
      case '/fake/show': show = Object.keys(q).length ? { score: q.score !== 'off', clock: q.clock !== 'off' } : null; event('GAMETYPE', { sport, show: show || { score: true, clock: true } }); break;
      case '/fake/check': wrong = q; event('SESSION', session); break;
      // /fake/goalsongs?home=17,1&choose=5: home players with a goal song of their own (#688); without home= none
      case '/fake/goalsongs': {
        const songs = ['sfx/air-horn', 'goals/unstoppable'];
        automation = !q.home ? [] : [{ id: 1, script: 'goal-song', on: true, params: { home: '1-60', ...(q.choose ? { choose: +q.choose } : {}), home_players: q.home.split(',').map((n, i) => ({ number: +n, clip: q.gone ? 'goals/gone' : songs[i % 2] })) } }];
        Object.assign(channels[1].layers[60], { background: { clip: 'goals/rock-the-rink', seek: 0 }, waiting: Array.from({ length: 8 }, () => ({ clip: 'goals/glory-days', seek: 0 })), played: [] });   // enough of the team's
        event('AUTOMATION', { instances: automation }, 'STATE');
        break;
      }
      case '/fake/follow': follow(q.game); break;   // ?game=ID, as if chosen
      case '/fake/ovr':
        if ('on' in q) { setOvr(q.on !== 'false'); break; }
        if ('report' in q) { const r = sections().matchdata.score; if (r && feeds.gametime === 'ovr') match.score = [r.home, r.away]; matchInfo(); break; }
        match.connected = q.connected !== 'false'; event('OVR', ovrBody(), 'MATCH'); matchInfo(); break;
      case '/fake/read': { const e = events.find(x => x.id === q.id); if (e) { e.read = q.read !== 'false'; event('MATCH', e, 'MATCH'); } break; }
      // /fake/then?lane=1-60&to=1-20&match=ON: a hand-over (#220), on the beat with match, else a crossfade; no `to` ends it
      case '/fake/then': {
        const [ch, l] = q.lane.split('-'), ln = channels[ch].layers[l];
        delete ln.then; delete ln.match;
        if (q.to) { ln.then = q.match ? { lane: q.to, beat: 8 } : { lane: q.to, mix: 4000 }; if (q.match) ln.match = q.match; const to = channels[q.to.split('-')[0]].layers[q.to.split('-')[1]]; to.background ||= { clip: 'pause/breathe-instrumental', seek: 0 }; }
        event('LANE', { layer: q.lane });
        if (q.match) event('BEATS', { layer: q.lane, match: q.match });
        break;
      }
      // /fake/score?home=3&away=1: by hand, whatever the site says
      case '/fake/score': match.score = [+q.home, +q.away]; matchInfo(); break;
      // /fake/clock?period=2&clock=32:47: the game time (OT for overtime); no clock= takes it away. from=25:00&length=25:00: the period as the site has it
      case '/fake/clock': match.period = q.period === 'OT' ? 'OT' : +q.period || 0; match.clock = q.clock || null; match.span = q.from ? { from: q.from, length: q.length } : null; matchInfo(); break;
      // /fake/alert?id=a&text=…[&sv=…][&left=ms][&over=1]: what a script tells (#414)
      case '/fake/alert': {
        alerts = alerts.filter(a => a.id !== q.id);
        const a = { id: q.id, by: 1, text: q.sv ? { en: q.text, sv: q.sv } : q.text, deck: false, chime: false, ...(q.left ? { left: +q.left } : {}) };
        if (!q.over) alerts.push(a);
        event('ALERT', q.over ? { id: q.id, over: true } : a);
        break;
      }
      // /fake/unlink?lane=1-40: what a link put on a lane goes again
      case '/fake/unlink': { const ln = channels[q.lane.split('-')[0]].layers[q.lane.split('-')[1]]; setPlan(q.lane, ln, planOf(ln).filter(s => !s.e.clip.startsWith('spotify:track:7abc'))); break; }
      case '/fake/warn': event('WARNING', { message: q.say, ...(q.id ? { id: q.id, values: JSON.parse(q.values || '{}') } : {}) }); break;
      case '/fake/update': setUpdate(q); break;
      case '/fake/spotify': {
        const box = q.box === '1';
        spotify = q.none ? null : { service: 'spotify', state: 'out', user: null, text: null, url: null, redirect: 'http://127.0.0.1:8898/login', app: null, device: null, keep: box ? false : null };
        if (spotify) setSpotify({ ...(q.state && { state: q.state }), ...(q.user && { user: q.user }), ...(q.text && { text: q.text }), ...(q.app && { app: q.app }), ...(box && q.device && { device: q.device }), ...(box && { keep: q.keep === '1' }) });
        break;
      }
      case '/fake/level': { if (q.fails !== undefined) levelFails = q.fails === '1'; if (q.is) { level = q.is; event('OUTPUTLEVEL', { level }); } break; }
      case '/fake/pairing': PAIRING = !!q.on; if (q.role) pinRole = q.role; break;
      case '/fake/role': setRole(q.name, q.is); break;
      case '/fake/old': oldEngine = q.on === '1'; break;   // an Engine from before the roles
      case '/fake/devices': devices = [{ name: 'Bench laptop', role: 'admin', connected: true, left: null, way: 'password' }, { name: 'Hall phone', role: 'volunteer', connected: true, left: 0, way: 'pin' },
        { name: 'iPhone', role: 'volunteer', connected: true, left: 15000, way: 'code', by: 'Bench laptop' }, { name: 'Scoreboard tablet', role: 'viewer', connected: false, left: 3900, way: 'pin', away: 1190 }]; break;
      case '/fake/kit': { const venue = q.venue || null; kit = { wifi: venue ? 'venue' : 'own', own: 'OV DJ', venue, password: 'abcd2345ef', address: !venue ? '10.42.0.1' : q.joining ? null : '192.168.7.31', country: 'SE', new: !!q.new, error: null }; break; }
      case '/fake/health': {   // ?how=hot, laptop or old (an engine that has never heard of it); &point=1: ten seconds more of it
        if (q.point) {
          const { hour, game, marks, ...rest } = health;
          rest.at = health.at += 10000;
          event('HEALTH', { ...rest, point: { temp: 81, cpu: 40, dropouts: 0 }, marks: [] }, 'HEALTH');
        } else health = q.how === 'old' ? null : madeUp(q.how || 'fine');
        break;
      }
      case '/fake/goal': {
        const e = { id: '3405-goal-NOR', type: 'goal', period: 2, clock: '34:05', team: 'NOR', read: false,
          details: { score: [3, 1], situation: 'EQ', scorer: P(14, 'Måns', 'Exempelsson'), assists: [] } };
        events.push(e); match.score = [3, 1]; match.clock = '34:05'; match.last_update = stamp(new Date());
        event('MATCH', e, 'MATCH'); event('MATCHINFO', { score: match.score, period: 2, clock: match.clock, final: false, penalties: match.penalties }, 'MATCH');
        break;
      }
      case '/fake/play': {
        // Start a lane as a screen would (?clip= cued first, &now=1 in place of what is cued), then move it to ?at= ms.
        if (q.clip) run({ topics: new Set(), seq: 0, send() {} }, ['LOADBG', q.lane, q.clip, ...(q.now ? ['REPLACE'] : [])]);
        run({ topics: new Set(), seq: 0, send() {} }, ['PLAY', q.lane]);
        setTimeout(() => { if (q.at) started[q.lane] = Date.now() - +q.at; }, 5);
        break;
      }
      case '/fake/lane': run({ topics: new Set(), seq: 0, send() {} }, ['LANE', ...(q.name ? ['ADD', q.at, q.name] : ['REMOVE', q.at])]); break;   // ?at=1-72[&name=…]: added, or taken away
      case '/fake/cue': run({ topics: new Set(), seq: 0, send() {} }, ['LOADBG', q.lane, q.clip]); break;
      // nothing is cued or waits on the lane any more
      case '/fake/empty': { const [c, l] = q.lane.split('-'), ln = channels[c].layers[l]; for (let n = ln.waiting.length + !!ln.background; n > 0; n--) run({ topics: new Set(), seq: 0, send() {} }, ['CLEAR', q.lane, '1']); break; }
      case '/fake/stop': run({ topics: new Set(), seq: 0, send() {} }, ['STOP', q.lane]); break;
      case '/fake/pause': case '/fake/resume': run({ topics: new Set(), seq: 0, send() {} }, [u.pathname.slice(6).toUpperCase(), q.lane]); break;
      // a lane that carries on where it was, paused, goes on with ?clip=
      case '/fake/goeson': { const [c, l] = q.lane.split('-'); channels[c].layers[l].foreground = { clip: q.clip, position: 0, length: 60000, paused: true }; run({ topics: new Set(), seq: 0, send() {} }, ['RESUME', q.lane]); break; }
      // another device presses Announce, or ends it
      case '/fake/announce': for (const c of Object.keys(channels)) run({ topics: new Set(), seq: 0, send() {} }, ['MIXER', c, 'DUCK', q.on === 'true' ? '0.2' : '1', '100']); break;
      case '/fake/timeout': {
        const n = events.filter(x => x.type === 'timeout').length;
        const e = { id: `35${String(n).padStart(2, '0')}-timeout-HAM`, type: 'timeout', period: 2, clock: `35:${String(n).padStart(2, '0')}`, team: 'HAM', read: false, details: {} };
        events.push(e); event('MATCH', e, 'MATCH');
        break;
      }
      // A storm of redraws: every ?ms= (50) for ?for= ms (10000), a cue changes (LOADBG and the whole STATE), an
      // event changes (MATCH) and TIME goes out; ?keep=1-20 starts that lane again whenever it stops. ?for=0 ends it.
      case '/fake/storm': {
        clearInterval(storm);
        const until = Date.now() + (q.for === undefined ? 10000 : +q.for), keep = q.keep;
        let flip = false;
        if (+q.for !== 0) storm = setInterval(() => {
          if (Date.now() > until) { clearInterval(storm); return; }
          flip = !flip;
          const ln = channels[1].layers[10];
          ln.background = { clip: flip ? 'pause/organ-loop' : 'intermission/warm-up-mix', seek: 0 };
          event('LOADBG', { layer: '1-10', ...ln.background });
          if (events[0]) { events[0].changed = flip; event('MATCH', events[0], 'MATCH'); }
          if (keep) {
            const [c, l] = keep.split('-'), k = channels[c].layers[l];
            if (!k.foreground && !k.suspended) { if (!k.background) k.background = { clip: 'pause/breathe-instrumental', seek: 0 }; run({ topics: new Set(), seq: 0, send() {} }, ['PLAY', keep]); }
          }
          event('STATE', { channels: snapshot(), match: { ...match, ...sections(), events } });
          for (const [a, t] of Object.entries(started)) event('TIME', { layer: a, position: Date.now() - t }, 'TIME');
        }, +q.ms || 50);
        break;
      }
      case '/fake/fader': {
        clearInterval(storm);
        const until = Date.now() + (+q.for || 5000);
        storm = setInterval(() => { if (Date.now() > until) clearInterval(storm); else event('MIXER', { channel: 1, layer: 50, property: 'VOLUME', level: Math.random() }); }, +q.ms || 10);
        break;
      }
      case '/fake/assist': {
        const e = events.find(x => x.id === q.id) || [...events].reverse().find(x => x.type === 'goal');
        e.details.assists.push(P(3, 'Kalle', 'Påhittad')); if (e.read) e.changed = true;
        event('MATCH', e, 'MATCH'); break;
      }
    }
    res.end('ok\n');
    return;
  }
  let f = path.normalize(path.join(ROOT, decodeURIComponent(u.pathname === '/' ? '/index.html' : u.pathname)));
  if (!f.startsWith(ROOT)) { res.writeHead(403); res.end(); return; }
  fs.readFile(f, (err, data) => {
    if (err) { res.writeHead(404); res.end('not found'); return; }
    res.writeHead(200, { 'content-type': TYPES[path.extname(f)] || 'application/octet-stream', 'cache-control': 'no-store' });
    res.end(data);
  });
});
server.on('upgrade', (req, sock, head) => {
  if (!/^\/(ovcp|rcp)\b/.test(req.url)) { sock.destroy(); return; }
  if (PROXY) {
    // Pass the upgrade through to the real server as it is.
    const [h, p] = PROXY.split(':');
    const up = net.connect(+p, h, () => {
      up.write(`${req.method} ${req.url} HTTP/1.1\r\n` + Object.entries(req.headers).map(([k, v]) => `${k}: ${v}`).join('\r\n') + '\r\n\r\n');
      if (head && head.length) up.write(head);
      sock.pipe(up); up.pipe(sock);
    });
    up.on('error', () => sock.destroy()); sock.on('error', () => up.destroy());
    return;
  }
  if (Date.now() < refuseUntil) { sock.destroy(); return; }
  if (silent()) { sock.on('error', () => {}); return; }   // a pulled cable: the upgrade hangs
  upgrade(req, sock);
});
server.listen(PORT, () => console.log(`ovcp-web on http://127.0.0.1:${PORT}/ ${PROXY ? `(OVCP from ${PROXY})` : '(fake OVCP)'}`));
// OVCP over TCP: one line at a time, as ovdj-engine's TCP port.
if (TCP) {
  net.createServer(sock => {
    if (Date.now() < refuseUntil) { sock.destroy(); return; }
    const c = { topics: new Set(), seq: 0, sock, send: text => { if (!sock.destroyed) sock.write(text); } };
    clients.add(c);
    let buf = '';
    sock.on('data', d => {
      buf += d.toString();
      let i;
      while ((i = buf.indexOf('\n')) >= 0) { const l = buf.slice(0, i); buf = buf.slice(i + 1); onLine(c, l.replace(/\r$/, '')); }
    });
    const gone = () => clients.delete(c);
    sock.on('close', gone); sock.on('error', gone);
  }).listen(+TCP, '127.0.0.1', () => console.log(`fake OVCP on tcp 127.0.0.1:${TCP}`));
}
