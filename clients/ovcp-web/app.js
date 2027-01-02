// OV DJ Web: the in-game view and the OVR prompter. It speaks OVCP, as every screen does; a browser cannot
// open a TCP connection, so here the same lines travel in a WebSocket.
// It draws only from the server's state (SUBSCRIBE, INFO, MATCH LOG) and its events, never from its own presses.
'use strict';

// ---------- OVCP lines (as ovcp/src/line.rs) ----------

/** Split a line into parameters: whitespace separates, "…" quotes, \ escapes (\n is a newline). null: an open quote. */
function split(line) {
  const out = [];
  let cur = '', quoted = false, have = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (c === '\\') {
      i++;
      if (i >= line.length) cur += '\\';
      else cur += line[i] === 'n' ? '\n' : line[i];
      have = true;
    } else if (c === '"') { quoted = !quoted; have = true; }
    else if (/\s/.test(c) && !quoted) { if (have) { out.push(cur); cur = ''; have = false; } }
    else { cur += c; have = true; }
  }
  if (quoted) return null;
  if (have) out.push(cur);
  return out;
}

/** A parameter as it goes on a line: quoted when it has whitespace, quotes or backslashes, or is empty. */
function quote(p) {
  p = String(p);
  if (p !== '' && !/[\s"\\]/.test(p)) return p;
  return '"' + p.replace(/[\\"]/g, m => '\\' + m).replace(/\n/g, '\\n') + '"';
}

/**
 * Reply and event framing. Feed it text as it comes; it calls onReply({req, code, name, ok, line, list, text})
 * and onEvent(name, body). 101 is followed by one JSON line, 201 (and 400) by one line, 200 by lines up to an empty one.
 */
class Framer {
  constructor(onReply, onEvent) { this.buf = ''; this.want = null; this.onReply = onReply; this.onEvent = onEvent; }
  feed(text) {
    this.buf += text;
    let i;
    while ((i = this.buf.indexOf('\n')) >= 0) {
      const line = this.buf.slice(0, i).replace(/\r$/, '');
      this.buf = this.buf.slice(i + 1);
      this.line(line);
    }
  }
  line(line) {
    const w = this.want;
    if (w) {
      if (w.kind === 'event') {
        this.want = null;
        let body = null;
        try { body = JSON.parse(line); } catch (e) { console.warn('OVCP: bad event JSON', w.name, line); return; }
        this.onEvent(w.name, body);
      } else if (w.kind === 'one') {
        this.want = null; w.r.line = line; this.onReply(w.r);
      } else if (line === '') {
        this.want = null; this.onReply(w.r);
      } else w.r.list.push(line);
      return;
    }
    const m = /^(?:RES (\S+) )?(\d{3})(?: (.*))?$/.exec(line);
    if (!m) { console.warn('OVCP: unexpected line', line); return; }
    const code = +m[2], rest = m[3] || '';
    if (code === 101 && !m[1]) { this.want = { kind: 'event', name: rest.trim() }; return; }
    const r = { req: m[1] || null, code, name: rest.split(' ')[0], ok: code < 300, text: rest, line: null, list: [] };
    if (code === 201 || code === 400) this.want = { kind: 'one', r };
    else if (code === 200) this.want = { kind: 'list', r };
    else this.onReply(r);
  }
}

// ---------- the language (#259) ----------

/**
 * The texts are written in English in the code; `tr` gives one in the language chosen, `{name}` being a value. The other
 * languages are one file each, `lang/web.sv.json` (the English text → the same in that language), and what the engine tells
 * is in `lang/engine.sv.json` by its message ID, the file the desktop app has too. A text that is not there stays English.
 */
const LANGS = { en: 'English', sv: 'Svenska' };
let LANG = 'en', WORDS = {}, ENGINE = {};
const fillIn = (s, values, say = String) => s.replace(/\{(\w+)\}/g, (all, k) => values && k in values ? say(values[k]) : all);
function tr(text, values) { return fillIn(WORDS[text] || text.split('##')[0], values); } // 'Next##song': an English word with two meanings, two words in Swedish
/** The language: the one chosen on this screen, else the first of the browser's that there is, else English. */
function languageOf(chosen, browser) {
  if (chosen in LANGS) return chosen;
  return (browser || []).map(l => String(l).slice(0, 2).toLowerCase()).find(l => l in LANGS) || 'en';
}
function setLanguage(lang, words, engine) { LANG = lang; WORDS = words || {}; ENGINE = engine || {}; }

/** One message of the engine's, `{id, values, text}` (a value may be one too), in the language used. */
function messageText(m) {
  const words = ENGINE[m.id];
  const values = m.values || {};
  return words ? fillIn(words, values.bus ? { ...values, bus: busName(values.bus) } : values, v => v && typeof v === 'object' ? messageText(v) : String(v)) : m.text;
}
/** What the engine told, with each text that has an ID in the language used: `K` beside `K_id` and `K_values`, `message` beside `id` and `values`. */
function told(b) {
  if (LANG === 'en' || !b || typeof b !== 'object') return b;
  if (Array.isArray(b)) return b.map(told);
  const out = {};
  for (const [k, v] of Object.entries(b)) out[k] = k === 'values' || k.endsWith('_values') ? v : told(v);
  for (const k of Object.keys(b)) {
    const [text, id, values] = k === 'message' ? [k, 'id', 'values'] : k.endsWith('_id') ? [k.slice(0, -3), k, k.slice(0, -3) + '_values'] : [];
    if (text && typeof b[id] === 'string' && b[values]) out[text] = messageText({ id: b[id], values: b[values], text: b[text] });
  }
  return out;
}
/** A refusal after `MESSAGES IDS`, `403 PLAY ERROR {"id":…}`: its words in `text`, its ID in `refusal`. */
function toldRefusal(r) {
  const m = /^(\S+ (?:ERROR|FAILED) )(\{.*\})$/.exec(r.text || '');
  if (r.ok || !m) return r;
  try { const why = JSON.parse(m[2]); return { ...r, text: m[1] + messageText(why), refusal: why.id }; } catch (e) { return r; }
}

// ---------- operator rules, kept apart so the unit test can check them ----------

/** New game: every lane from the first song of its plan, 0–0, no OVR game. */
function newGameCommand() {
  return 'SESSION RESTART';
}

/** Where a game is followed (#467), and the site's name. */
const SITES = { ovr: 'OVR', profixio: 'Profixio', genius: 'Genius Sports' };

/**
 * What feeds a section of the match (#191), `gametime` or `matchdata`: its adapter, a site (`ovr`, `profixio` or `genius`, #467), `gpio` (the arena's scoreboard) or `off` (none: the score is by
 * hand, there is no match data), and its state: `ok`, `waiting` (nothing read yet) or `stale` (no answer: what was read
 * last stays). `ovr` is the server's OVR connection, for a server that does not say.
 */
function feedOf(match, ovr, section) {
  const f = match[section];
  if (f) return f.adapter ? f : { adapter: 'off', state: 'ok' };
  const on = section === 'gametime' ? ovr.connected : ovr.on;
  return { adapter: on ? 'ovr' : 'off', state: ovr.connected || !on ? 'ok' : 'waiting' };
}
const feedText = f => f.adapter === 'gpio' ? f.state === 'ok' ? tr('Scoreboard') : tr('No signal from the scoreboard') : !SITES[f.adapter] ? tr('By hand') : f.state === 'stale' ? tr('No answer from {site}', { site: SITES[f.adapter] }) : f.state === 'waiting' ? tr('Waiting for {site}', { site: SITES[f.adapter] }) : SITES[f.adapter];
/** The site that the game is on: what feeds a section, else the one the engine used last. */
function siteOf(match, ovr) {
  return ['matchdata', 'gametime'].map(s => feedOf(match, ovr, s).adapter).find(a => SITES[a]) || (SITES[ovr.source] ? ovr.source : 'ovr');
}

/**
 * The teams by hand (#77), for a game OVR does not report: MATCH SET with both names; a short form left empty is
 * left out, so the server makes one from the name.
 */
function teamsCommand(home, homeCode, away, awayCode) {
  const t = s => String(s || '').trim();
  return `MATCH SET HOMENAME ${quote(t(home))}${t(homeCode) ? ' HOMECODE ' + quote(t(homeCode).toUpperCase()) : ''}` +
    ` AWAYNAME ${quote(t(away))}${t(awayCode) ? ' AWAYCODE ' + quote(t(awayCode).toUpperCase()) : ''}`;
}

/**
 * How long the period is, in seconds (before the game the 1st one); null in an overtime of unknown length. `span`, here and below:
 * where the period begins and how long it is, when the site says so, whatever the format says (#870).
 */
function periodLength(period, format, span) {
  const s = t => { const m = /^(\d+):(\d\d)$/.exec(t || ''); return m ? +m[1] * 60 + +m[2] : null; };
  return span ? s(span.length) : !format ? (period === 'OT' ? null : 1200) : s(period === 'OT' ? format.overtime : format.length);
}
/** Where the period begins on the total clock, in seconds. */
function periodStart(period, format, span) {
  if (span) return periodLength(1, { length: span.from });
  return (period === 'OT' ? (format ? format.periods : 3) : Math.max(0, (period || 0) - 1)) * periodLength(1, format);
}
/**
 * The clock set by hand (#687): `typed` is the time within the period, "12:47" or "1247". The command has the total time, and
 * begins the 1st period when none has; null when it is no time, or one after the period's end.
 */
function clockCommand(typed, period, format, span) {
  const m = /^(\d{1,2})[:.]?([0-5]\d)$/.exec(String(typed || '').trim()), most = periodLength(period, format, span);
  if (!m || (most !== null && +m[1] * 60 + +m[2] > most)) return null;
  const t = periodStart(period, format, span) + +m[1] * 60 + +m[2], two = n => String(n).padStart(2, '0');
  return `MATCH SET ${period ? '' : 'PERIOD 1 '}CLOCK ${two(Math.floor(t / 60))}:${two(t % 60)}`;
}

/** The period after `period`, as the desk's nextPeriod() has it (#766): one more than the format has is the overtime; null when there is none. */
function nextPeriod(period, format) {
  const f = format || { periods: 3, overtime: 'open' }, next = (period || 0) + 1;
  return period === 'OT' || next > f.periods + (f.overtime === 'none' ? 0 : 1) ? null : next;
}
/** What the button to it says, by the sport; '' when there is none. */
function nextPeriodText(period, format, sport) {
  const next = nextPeriod(period, format);
  return !next ? '' : next > (format ? format.periods : 3) ? tr('Overtime') : sport === 'handball' ? tr('Next half') : sport === 'basketball' ? tr('Next quarter') : tr('Next period');
}

/** What a game format's button says: "2×20", and a name that is not its shape has the shape after it (#620). */
function formatLabel(f) {
  const shape = `${f.periods}×${parseInt(f.length, 10)}`;
  return f.name.toLowerCase().replace('x', '×').replaceAll(' ', '') === shape ? shape : `${f.name} ${shape}`;
}

/** Its break, for the tooltip: "4 min break", "2 min break, running clock". */
function formatBreak(f) {
  const min = t => { const [m, s] = String(t || '0:00').split(':'); return +s ? `${+m}:${s}` : String(+m); };
  const first = f.first_intermission, none = f.periods < 2 || (min(f.intermission) === '0' && min(first) === '0');
  const b = none ? tr('No break') : first ? tr('First break {first} min, then {n} min', { first: min(first), n: min(f.intermission) }) : tr('{n} min break', { n: min(f.intermission) });
  return f.running_clock ? tr('{what}, running clock', { what: b }) : b;
}

/**
 * Whether a command that was not delivered is sent again by itself after a reconnect. Only read marks: they are
 * idempotent and nothing goes wrong when they land late. Music commands (PLAY, STOP, PAUSE, DUCK…) are time-bound:
 * a goal song 20 s late is worse than none, so their button says "not delivered" and the operator presses again.
 */
function resendsItself(cmd) {
  return /^MATCH (UN)?READ /.test(cmd) || /^MIXER \d+ OUTPUT \d+ MUTE (ON|OFF)$/.test(cmd);
}

/**
 * Whether a command pressed again after "not delivered" is a new press, with a REQ id of its own (#880). With the old id, the
 * engine does nothing when the first did arrive, and music that was started since would play on. These say how it shall be,
 * and not "once more", so they may arrive twice. One case is the worse for it: on a lane that waits where it was stopped
 * (`HOLD`), two stops that both come late end its song. That a stop always stops goes before that.
 */
function sentAnew(cmd) {
  return /^(STOP|PAUSE|RESUME) |^MIXER \d+ DUCK /.test(cmd);
}

/** Does the lane sound, is it covered, or is something on its way? Then a stop has something to do there. */
const stoppable = lane => !!(lane.foreground || lane.suspended || 'delay' in lane || lane.coming || lane.started);

/**
 * A stop of this lane has arrived, its reply or not: nothing is left to stop, or the song waits where it was stopped (`HOLD`).
 * A second stop of that one would end it.
 */
const stopLanded = lane => !lane || !stoppable(lane) || !!(lane.hold && lane.foreground && lane.foreground.paused);

/** What the lane shows once a stop that is pressed now has arrived: 'stopped', 'gone' when it waits already, or '' when there is nothing to see. */
const stopShows = lane => !lane || !stoppable(lane) ? '' : stopLanded(lane) ? 'gone' : 'stopped';
const stopShown = (shows, lane) => shows === 'gone' ? !lane || !stoppable(lane) : shows === 'stopped' && stopLanded(lane);

/**
 * The lanes that sound or are covered, as `ch-layer`, the lowest layer first on each channel. Fade out and Stop
 * now stop them one by one in this order: a covered lane is gone before the lane above it stops, so it never comes
 * back for a moment in between (a STOP takes one lane, as in CasparCG).
 */
function stoppableLanes(channels) {
  const out = [];
  for (const c of Object.keys(channels).sort((a, b) => a - b)) {
    const layers = (channels[c] && channels[c].layers) || {};
    for (const l of Object.keys(layers).sort((a, b) => a - b)) if (stoppable(layers[l])) out.push(`${c}-${l}`);
  }
  return out;
}

/**
 * Setup › Spotify (#733): what it says for Engine's status `s` on the device `me` (its paired name). On a portable box (`keep` is there) a login
 * is the device's that made it.
 */
function spotifySays(s, me) {
  const box = s.keep !== undefined && s.keep !== null, mine = !box || (!!me && s.device === me);
  const sim = s.sim ? ' ' + tr('(simulated)') : '', st = s.state;
  const can = !['off', 'module', 'fetching'].includes(st);
  const holds = (['ready', 'connecting', 'error'].includes(st) && (!box || !!s.device)) || !!s.keep;
  const now = {
    ready: tr('Spotify: {user}\'s account', { user: s.user || '?' }) + sim,
    login: (mine ? tr('Sign in on Spotify\'s page') : tr('{device} is logging in to Spotify', s)) + sim,
    connecting: tr('Connecting to Spotify …') + sim, error: tr('Spotify failed') + sim, module: tr('Spotify needs Widevine'),
    fetching: tr('Fetching Widevine from Google …'), off: tr('No Spotify'), out: tr('Not logged in') + sim,
  }[st] || '';
  const more = st === 'ready' ? (!box || !s.device ? '' : mine ? tr('This device\'s Spotify') : tr('Logged in from {device}', s))
    : st === 'login' ? (mine ? tr('It opened in a new tab.') : '') : s.text || (st === 'out' ? tr('Engine plays Spotify itself and needs Spotify Premium.') : '');
  return { box, mine, can, holds, now, more, signs: st === 'login' && mine, login: can && !['ready', 'connecting'].includes(st) && !(st === 'login' && mine) };
}
/** Whose account plays a song of Spotify's; '' for another song, and while nobody is logged in. */
const accountOf = (clip, s) => String(clip || '').startsWith('spotify:') && s && s.state === 'ready' && s.user ? tr('{user}\'s account', s) : '';

/** What a device that comes by a QR code is called (#764): its kind; Engine gives it a number when there is one of that name. */
function kindOf(agent, touches) {
  const kinds = [[/iPhone|iPod/, 'iPhone'], [/iPad/, 'iPad'], [/Android/, 'Android'], [/Windows/, 'Windows'], [/Macintosh/, touches > 1 ? 'iPad' : 'Mac'], [/Linux|CrOS/, 'Linux']];
  return (kinds.find(([re]) => re.test(agent)) || [0, 'Device'])[1];
}
/** A QR code from Engine's rows of 0 and 1, with the light edge it must have. */
function qrSvg(rows) {
  const n = rows.length + 8, dark = rows.map((r, y) => [...r.matchAll(/1+/g)].map(m => `M${m.index + 4} ${y + 4}h${m[0].length}v1h-${m[0].length}z`).join('')).join('');
  return `<svg viewBox="0 0 ${n} ${n}" shape-rendering="crispEdges" role="img" aria-label="${tr('QR code')}"><path fill="#fff" d="M0 0h${n}v${n}h-${n}z"/><path fill="#000" d="${dark}"/></svg>`;
}
/** Why the kit cannot make a network with this name and password; '' when it can. */
function wrongOwn(name, pass) {
  if (!name || new TextEncoder().encode(name).length > 32 || /[;\x00-\x1f]/.test(name)) return tr('A name has 1 to 32 characters, and no ;');
  return plainPass(pass) ? '' : tr('A password has 8 to 63 plain letters, digits and signs');
}
const plainPass = p => /^[ -~]{8,63}$/.test(p);
/** The command that changes a kit's network, and its country with it (#641): '' leaves that as it is. */
const networkCommand = (op, name, pass, country) => `NETWORK ${op} ${quote(name)}${pass ? ' ' + quote(pass) : ''}${country ? ' COUNTRY ' + country : ''}`;
// the countries to choose from; the one a kit has is there too, whatever it is
const COUNTRIES = 'AT AU BE BG CA CH CY CZ DE DK EE ES FI FR GB GR HR HU IE IS IT LI LT LU LV MT NL NO NZ PL PT RO SE SI SK UA US'.split(' ');

/** Which network a kit is on (#655): a line in large, and where it is reached. Without an address it is on its way there. */
function networkNow(n) {
  const at = n.address ? tr('At {address} (ovdj.local)', n) : '';
  if (n.wifi === 'venue') return n.address ? [tr('On {venue}', n), at] : [tr('Joining {venue} …', n), tr('It may take a minute. If it cannot, its own network "{name}" comes back.', { name: n.own || '' })];
  return n.address ? [tr('On its own network, {own}', { own: n.own || '' }), at] : [tr('Starting its own network …'), ''];
}

/** Stop now: every sounding or covered lane at once, no fade (a wrong song is cut at once, sound effects too). */
function stopNowCommands(channels) {
  const now = stoppableLanes(channels).map(a => `STOP ${a} MIX 0`);
  if (now.length) return now;
  // nothing plays, but something may still fade out: any lane's STOP ends that (#280)
  const num = (a, b) => a - b;
  for (const c of Object.keys(channels).sort(num)) {
    const first = Object.keys((channels[c] && channels[c].layers) || {}).sort(num)[0];
    if (first) return [`STOP ${c}-${first} MIX 0`];
  }
  return [];
}

/** How long the server remembers a reply to a REQ id (60 s); a resend within it keeps the id, so it runs once. */
const REMEMBER_MS = 55000;

// Stop and Announce act on every channel: music can play on any lane, sound effects included.
/** Is any channel ducked? `channels` is the state's channel map. */
function anyDucked(channels) {
  return Object.values(channels).some(c => c && c.duck !== undefined && c.duck < 0.999);
}
/** The commands for the Announce button: duck every channel to `pct` %, or bring every channel back. */
function announceCommands(channels, pct) {
  const all = Object.keys(channels);
  return anyDucked(channels) ? all.map(c => `MIXER ${c} DUCK 1.0 800`) : all.map(c => `MIXER ${c} DUCK ${(pct / 100).toFixed(2)} 300`);
}
/** The commands for Fade out: fade out every channel. */
function stopCommands(channels) {
  return stoppableLanes(channels).map(a => `STOP ${a} MIX 800`);
}

/**
 * One lane going over to another (#220, `LANE SET addr THEN to …`), as the desk says it (clients/qt ovcprules.cpp): the other lane
 * (`to`, `name`), whether it is on the beat (two songs that do not fit cross over as any other), whether the other has a song
 * (`can`), and the button's line (`says`). Null without a hand-over.
 */
function handOverOf(addr, channels) {
  const at = a => { const [c, l] = String(a).split('-'); return ((channels[c] || {}).layers || {})[l] || {}; };
  const { then, match } = at(addr);
  if (!then) return null;
  const other = at(then.lane), name = other.name || then.lane;
  const can = !!(other.foreground || other.suspended || [other.background, ...(other.waiting || [])].some(c => c && c.clip && !c.missing));
  const beat = 'beat' in then, onBeat = beat && match === 'ON';
  const how = !beat ? (then.mix ? tr('a crossfade') : tr('at once')) : onBeat ? tr('on the beat') : !match ? tr('on the beat if the songs fit')
    : tr('a crossfade: {why}', { why: { TEMPO: tr('tempos too far apart'), SPOTIFY: tr('from Spotify') }[match] || tr('no beats known') });
  return { addr, to: then.lane, name, onBeat, can, says: can ? tr('To {name}, {how}', { name, how }) : tr('{name} has no song to play', { name }) };
}
/** What a press of Hand over does now: of the lanes that play, the one on top that can; else `can` is false and `says` why. */
function handsOver(channels) {
  let none = { can: false, says: tr('Nothing plays') };
  for (const c of Object.keys(channels || {}).sort((a, b) => a - b)) {
    const layers = (channels[c] && channels[c].layers) || {};
    for (const l of Object.keys(layers).sort((a, b) => b - a)) {
      const fg = layers[l].foreground;
      if (fg ? fg.paused || fg.preview : !('delay' in layers[l])) continue;
      const h = handOverOf(`${c}-${l}`, channels);
      if (h && h.can) return h;
      if (!none.addr) none = h || { can: false, says: tr('No hand-over set') };
    }
  }
  return none;
}

/** The transitions that can be armed here (#419), as Engine names them, with the lengths OV DJ Desktop comes with. */
const ARMS = { cut: 'TRANSITION ARM CUT', crossfade: 'TRANSITION ARM CROSSFADE 4000', beat: 'TRANSITION ARM BEAT 8' };
/**
 * How a press of this lane would go over from what is heard on its bus now, as the desk says it (clients/qt ovcpgame.cpp):
 * "crossfade", "beat", or null for a cut. `st` is the lane's state on its shortcut.
 */
function howOver(transition, channels, addr, st) {
  const kind = (transition && transition.kind) || 'cut';
  if (kind === 'cut' || st === 'playing' || st === 'empty') return null;
  const on = Object.values((channels[addr.split('-')[0]] || {}).layers || {}).map(l => l.foreground);
  if (!on.some(f => f && !f.paused && !f.alongside && !f.preview)) return null;
  return kind === 'beat' && (transition.lanes || []).includes(addr) ? 'beat' : 'crossfade';
}

/**
 * Who scored? (#402, #688): what a press of lane `addr` asks first, or null when it plays at once. It asks when it is a team's goal lane
 * in a goal song that is on, players of the team have songs, and no site tells who scored. {wait: ms until it is the team's song by
 * itself, side, players: [{number, clip}], by number}.
 */
function whoScored(automation, match, ovr, addr) {
  const f = feedOf(match, ovr, 'matchdata');
  if (SITES[f.adapter] && f.state !== 'stale' && f.state !== 'waiting') return null;
  for (const i of automation || []) {
    if (i.script !== 'goal-song' || !i.on) continue;
    const p = i.params || {}, side = ['home', 'away'].find(s => p[s] === addr && (p[s + '_players'] || []).length);
    if (side) return { wait: 1000 * Math.min(15, Math.max(1, +(p.choose ?? 5) || 5)), side, players: [...p[side + '_players']].sort((a, b) => a.number - b.number) };
  }
  return null;
}
/** What is typed of a number: the player it can only be (`done`), the one it is so far, and null for a number that nobody has. */
function whoTyped(players, typed) {
  const all = players.filter(p => String(p.number).startsWith(typed));
  if (!all.length) return null;
  const one = all.find(p => String(p.number) === typed);
  return { number: one ? one.number : -1, done: !!one && all.length === 1 };
}

/** What a tap on a pad sends: a playing pad stops (fading as Fade out does); any other starts or resumes. */
function padCommand(state, addr) {
  return state === 'playing' ? `STOP ${addr} MIX 800` : `PLAY ${addr}`;
}
/**
 * Is a press at `now` only the second half of a double tap (#902, #965)? `p`: the last press of the shortcut from this device that started or
 * stopped it: `at` (by a clock that nobody sets), `plays`, and `lost` when the connection went before the answer (#980). Then `st`, how the
 * shortcut stands now, tells whether it got through: if not, the next press counts at once.
 */
const TWICE_MS = 1000;
const tappedTwice = (p, now, st) => !!p && now - p.at < TWICE_MS && !(p.lost && (st === 'playing') !== p.plays);
/**
 * How long a lane is and what is left of it (#135), from the server's `time`: "4 songs · 5:40 · 2:15 left"; what is left is
 * said once it is less than all. A lane that loops says so instead; "≈" when a song's length is not known. `gone`: the ms
 * it has played since the state was read. Empty for a lane without songs, or from a server that does not say.
 */
function laneTime(lane, gone) {
  const t = lane && lane.time;
  const fg = lane && (lane.foreground || lane.suspended);
  const n = lane ? (lane.played || []).length + (fg && !fg.preview && !fg.once ? 1 : 0) + (lane.background && lane.background.clip ? 1 : 0) + (lane.waiting || []).length : 0;
  if (!t || !n) return '';
  const mmss = ms => { const s = Math.round(ms / 1000); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };
  const left = t.left === null ? null : Math.max(0, t.left - (gone || 0));
  return [n === 1 ? tr('1 song') : tr('{n} songs', { n }), (t.about ? '≈ ' : '') + mmss(t.total),
    ...(left === null ? [tr('loops')] : left < t.total ? [tr('{time} left', { time: mmss(left) })] : [])].join(' · ');
}
/** Does what is left of the lane go down now? It plays for the arena, or is in the pause before its next song. */
const laneRuns = lane => lane.foreground ? !lane.foreground.paused && !lane.foreground.preview : typeof lane.delay === 'number';

/**
 * What to show instead of an empty page when the server has no channels (no default.toml, #47) or no lanes yet;
 * null when it has lanes. `channels` is the state's channel map.
 */
function setupNote(channels) {
  const chans = Object.values(channels || {});
  if (!chans.length) return tr('No buses set up — see default.toml where Engine runs');
  if (!chans.some(c => c && Object.keys(c.layers || {}).length)) return tr('No shortcuts set up yet');
  return null;
}

// ---------- groups of lanes (#264) ----------

/**
 * The channels are groups of lanes: those in the same group take turns, groups play together. The first is the music's, the
 * second the sound effects'. Gives [{ch, name}] by their numbers; `channels`: the state's map.
 */
function groupsOf(channels) {
  return Object.keys(channels || {}).map(Number).sort((a, b) => a - b).map(ch => ({ ch, name: channels[ch].name && channels[ch].name !== `Channel ${ch}` ? busName(channels[ch].name) : tr('Bus {n}', { n: ch }) }));
}
/** A bus's name; the two that default.toml comes with are said in the screen's language (#910), one of the venue's own as it is. */
function busName(name) { return name === 'Music' ? tr('Music') : name === 'Effects' ? tr('Effects') : name; }
/** Where a new sound effect goes (`ch-layer`): in the second group, 10 above the highest lane there. Null without one. */
function nextEffectAddr(channels) {
  const g = groupsOf(channels)[1];
  if (!g) return null;
  const layers = Object.keys(channels[g.ch].layers || {}).map(Number);
  return `${g.ch}-${Math.max(0, ...layers) + 10}`;
}
/** What a press of a lane plays: it goes past the songs whose files are gone (#217, RP-41). Null when nothing is cued. */
function nextUp(lane) {
  const all = [lane.background, ...(lane.waiting || [])].filter(e => e && e.clip);
  if (!all.length) return null;
  const i = all.findIndex(e => !e.missing);
  return { clip: all[i < 0 ? 0 : i].clip, label: i < 0 ? tr('Missing') : i ? tr('Skips {n} missing', { n: i }) : '', gone: i !== 0 };
}

// ---------- game types (#49) ----------

/**
 * The preview of a game type, from the server's `GAMETYPE CHECK` answer and the lanes now: the pads after (with
 * the look the file gives), the pads gone (their `ch-layer`), the songs not in the music folder, and whether the music must stop
 * first. `gt`: the file (parsed), `plan`: the answer.
 */
function gameTypePreview(gt, plan) {
  const after = (gt.lanes || []).map(l => ({ name: l.name, icon: l.icon || null, color: l.color || null }));
  // Gone: the pads the file does not have, and those it puts another pad in place of (another name).
  const gone = [...(plan.removed || []).map(r => r.lane), ...(plan.replaced || []).filter(r => r.was !== r.name).map(r => r.lane)];
  const names = Object.fromEntries((gt.lanes || []).map(l => [l.lane, l.name]));
  const missing = (plan.missing || []).map(m => `${names[m.lane] || m.lane}: ${m.title || m.clip}`);
  return { name: plan.name || gt.name, description: plan.description || gt.description || '', after, gone, missing, mustStop: (plan.playing || []).length > 0 };
}
/** What the list of the shipped game types has of one's names in a language; null for English, which is in the file. */
function gameTypeWords(entry, lang) { return (entry && lang !== 'en' && entry[lang]) || null; }
/** A shipped game type with its names in a language (#453), when the list has them. */
function gameTypeIn(gt, entry, lang) {
  const w = gameTypeWords(entry, lang);
  if (!w) return gt;
  const called = [...(w.automation || [])];
  return { ...gt, name: w.name, description: w.about, lanes: gt.lanes.map(l => ({ ...l, name: w.lanes[l.lane] || l.name })),
    ...(gt.automation ? { automation: gt.automation.map(a => a.name && called.length ? { ...a, name: called.shift() } : a) } : {}) };
}
/** A file name for a saved game type: its name in lower case, letters and digits, dashes between. */
function gameTypeFile(name) {
  const s = String(name || '').toLowerCase().normalize('NFKD').replace(/[\u0300-\u036f]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');
  return (s || 'game-type') + '.json';
}
/** The reason in a refusal (`403 GAMETYPE ERROR lane 1-20 …`), in words for the operator. */
function refusalReason(r) {
  return String((r && r.text) || '').replace(/^\S+ (ERROR|FAILED) ?/, '');
}
/** The sound of a sound effect's lane: what it has cued, else the last it played, else what it plays. */
function laneSound(lane) {
  if (!lane) return null;
  if (lane.background && lane.background.clip) return lane.background.clip;
  const h = lane.played || [];   // newest first
  if (h.length) return h[0].clip;
  return lane.foreground ? lane.foreground.clip : null;
}

// The lane operations the screen uses that touch what a lane holds. Kept here, and only here, so changing how a
// lane takes songs (issue #36: QUEUE went, LOADBG adds to a lane) changes these and nothing else.
/** Add a song to a lane (cued if the lane has nothing cued, else after what is there). */
function addToLane(lane, clip) { return `LOADBG ${lane} ${quote(clip)}`; }
/** Take entry n off a lane: 1 is the cue, 2… wait behind it. */
function removeFromLane(lane, n) { return `CLEAR ${lane} ${n}`; }
/** What is cued on a lane and waits there, in the order of its entries: 1 is the cue. */
function comingUp(lane) { return [lane.background, ...(lane.waiting || [])].filter(e => e && e.clip).map(e => e.clip); }
/**
 * Where entry `n` of the list that was drawn (`was`, songs) is now (#884): songs have gone from the front, or come at the end. After any
 * other change it is found only if its song is there once. 0: it is gone, or nobody can tell.
 */
function entryNow(was, now, n) {
  for (let gone = 0; gone < was.length; gone++) if (was.slice(gone).every((c, i) => c === now[i])) return Math.max(0, n - gone);
  const at = now.indexOf(was[n - 1]);
  return at === now.lastIndexOf(was[n - 1]) ? at + 1 : 0;
}
/** Make a song the lane's cue in place of the one there (a sound effect's sound). */
function cueOnLane(lane, clip) { return `LOADBG ${lane} ${quote(clip)} REPLACE`; }

// ---------- Queue (#803): a lane's songs in the order of its plan, as the desk has them (clients/qt ovcprules.cpp) ----------
/**
 * The songs of a lane in the order of its plan: Played oldest first (`st` x), the one that plays, is paused or covered (p), the cue (n),
 * what waits (w). `entry`: its place for the next presses, 0 for a played or playing one.
 */
function laneSongs(lane) {
  const all = [];
  const add = (e, st, entry) => all.push({ clip: e.clip, st, entry, missing: !!e.missing, joined: !!e.auto, at: e.place ?? -1 });
  for (const e of [...(lane.played || [])].reverse()) add(e, 'x', 0);
  // a preview, and one that is played once, is no song of the lane: the one it covers is
  const fg = lane.foreground, now = !fg || fg.preview || fg.once ? lane.suspended : fg;
  if (now && now.clip) add(now, 'p', 0);
  let entry = 1;
  if (lane.background && lane.background.clip) add(lane.background, 'n', entry++);
  for (const e of lane.waiting || []) add(e, 'w', entry++);
  // one without a place among others that have one comes after the one before it
  if (all.some(s => s.at >= 0)) all.forEach((s, i) => { if (s.at < 0) s.at = i ? all[i - 1].at : 0; });
  return all.sort((a, b) => a.at - b.at);
}
/** What each press of a lane plays: a song, and those that follow it by themselves. `first`: how many songs of the plan are before it. */
function laneMixes(lane) {
  const out = [], rank = st => 'xwnp'.indexOf(st);
  laneSongs(lane).forEach((s, i) => {
    if (!s.joined || !i) out.push({ st: s.st, first: i, songs: [], entry: 0, count: 0 });
    const m = out[out.length - 1];
    m.songs.push(s);
    if (rank(s.st) > rank(m.st)) m.st = s.st;
    if (s.entry && (!m.count++ || s.entry < m.entry)) m.entry = s.entry;
  });
  // what is left of the mix that plays comes first, so the next press plays the one after it
  const rest = out.reduce((n, m) => m.st === 'p' ? m.count : n, 0);
  if (rest) for (const m of out) if (m.st !== 'p' && m.count && m.entry === rest + 1) m.st = 'n';
  return out;
}
const planPlace = (mixes, before) => 1 + (mixes[before] ? mixes[before].first : mixes.reduce((n, m) => n + m.songs.length, 0));
const planCount = m => m.songs.length > 1 ? ` COUNT ${m.songs.length}` : '';
/** Put a song on a lane before its frame `before` (one past the last: at the end). */
function planAdd(clip, to, mixes, before) { return `LOADBG ${to} ${quote(clip)} PLAN ${planPlace(mixes, before)}`; }
/** Put all songs of a link on a lane, in their order (#922): a command for each. */
const planAddAll = (clips, to, mixes, before) => clips.map((c, i) => `LOADBG ${to} ${quote(c)} PLAN ${planPlace(mixes, before) + i}`);
/** Is what is written in the library's field a link, and not words to find a song by? */
const isLink = text => /^(https?:\/\/|spotify:)/i.test(text.trim());
/** Why a link gives no songs, in a sentence. `r`: Engine's answer; `spotify`: its status. */
function linkSays(r, spotify) {
  const why = refusalReason(r);
  if (r.refusal && r.code !== 403) return why.charAt(0).toUpperCase() + why.slice(1) + '.';
  return !spotify || spotify.state === 'off' ? tr('This OV DJ Engine has no Spotify.') : r.code === 503 ? spotify.state === 'ready' ? tr('Spotify does not answer now. Try again.') : tr('Log in to Spotify first, in Setup › Spotify.')
    : r.code === 403 ? tr('That is no link to a song, an album or a playlist on Spotify.') : tr('Nothing found at that link.');
}
/** Move frame `i` of a lane before frame `before` of lane `to`; null when it is there already, or plays. */
function planMove(from, mixes, i, to, toMixes, before) {
  const m = mixes[i];
  if (!m || m.st === 'p') return null;
  let at = planPlace(toMixes, before);
  if (from === to && at > m.first + 1) at -= m.songs.length;   // the places are counted without what is moved
  if (from === to && at === m.first + 1) return null;
  return `MOVE ${from} PLAN ${m.first + 1} ${at}${planCount(m)}${from === to ? '' : ' TO ' + to}`;
}
/** Take frame `i` off a lane; null when it plays. */
function planTake(from, mixes, i) { const m = mixes[i]; return m && m.st !== 'p' ? `CLEAR ${from} PLAN ${m.first + 1}${planCount(m)}` : null; }

/**
 * The pads get 44 (what a finger hits) to 245 px a row, on a phone at least 84; when that does not fit they scroll. `h`: the column's height,
 * `rows`: how many rows of pads, `name` and `song`: the text sizes, as Setup › Look has them. Gives the grid's height, and how the pads
 * are drawn: low (icon and name on a line), mid (a smaller cover), or whole. Both lines of text always have their room (#852): the sums are
 * those of style.css, the text with its line height and what stands over, under and between.
 */
const PAD_PHONE = 84, PAD_MIN = 44, PAD_MAX = 245, PAD_GAP = 12, PAD_LOW = 100, LOW_GAP = 8;
function padLayout(h, rows, phone = false, name = 23, song = 15) {
  const of = (row, gap = PAD_GAP) => rows * row + (rows - 1) * gap;
  const text = Math.ceil(1.15 * name + 1.25 * song);
  const least = phone ? of(Math.max(PAD_PHONE, Math.ceil(49 + 1.25 * (name + song - 8)))) : of(Math.max(PAD_MIN, text - 4), LOW_GAP);
  const height = Math.max(least, Math.min(of(PAD_MAX), h));
  const low = !phone && height < of(Math.max(PAD_LOW, 50 + text)); // low ones are closer together, too
  return { height, low, mid: !phone && !low && height < of(79 + text) };
}

// ---------- the Game sheet ----------

/** The Game sheet's default height: 5 event rows, 4 or 3 on low windows, so that the shortcuts are whole above it. */
function sheetDefaultHeight(winH) { return winH >= 832 ? 300 : winH >= 786 ? 254 : 208; }

/** "Lastname, First" (as OVR writes coaches and officials) → "First Lastname". */
function personName(n) {
  const m = /^\s*([^,]+),\s*(.+?)\s*$/.exec(n || '');
  return m ? `${m[2]} ${m[1]}` : String(n || '').trim();
}

/**
 * A team's line-up in read-out order: goalies, line 1, 2, 3…, players without a line, coaches last. Within a line
 * the forwards come before the defence. Each row has a `key` for its read mark (a number, never a name).
 */
function readoutOrder(team) {
  if (!team) return [];
  const players = team.players || [];
  const groups = [];
  const g = players.filter(p => p.position === 'G');
  if (g.length) groups.push({ label: tr('GOALIES'), rows: g });
  const lines = [...new Set(players.filter(p => p.position !== 'G' && p.line != null).map(p => p.line))].sort((a, b) => a - b);
  const fwdFirst = (a, b) => (a.position === 'D') - (b.position === 'D');
  for (const l of lines) groups.push({ label: tr('LINE {n}', { n: l }), rows: players.filter(p => p.position !== 'G' && p.line === l).sort(fwdFirst) });
  const rest = players.filter(p => p.position !== 'G' && p.line == null);
  if (rest.length) groups.push({ label: tr('PLAYERS'), rows: rest.sort(fwdFirst) });
  const out = groups.map(x => ({ label: x.label, rows: x.rows.map(p => ({ key: `#${p.number}`, number: p.number, name: [p.first, p.last].filter(Boolean).join(' '), pos: p.position === 'P' ? '' : p.position })) }));
  const c = team.coaches || [];
  if (c.length) out.push({ label: tr('COACHES'), rows: c.map((x, i) => ({ key: `c${i}`, number: null, name: personName(x.name), pos: x.role || '' })) });
  return out;
}

/**
 * A line-up tab's state: `ready` when OVR has it; else `missing` from 10 min before the start (start time known),
 * `pending` before that. `start`: the start in ms, or null.
 */
const MISSING_MS = 10 * 60000;
function lineupState(team, start, now) {
  if (team && ((team.players && team.players.length) || (team.coaches && team.coaches.length))) return 'ready';
  return start != null && start - now <= MISSING_MS ? 'missing' : 'pending';
}
/** A game's start today from the games list's "HH:MM", in ms. */
function startOf(hhmm, now) {
  const m = /^(\d{1,2}):(\d\d)$/.exec(hhmm || '');
  if (!m) return null;
  const d = new Date(now); d.setHours(+m[1], +m[2], 0, 0);
  return d.getTime();
}

// ---------- look ----------
/** A small stable hash of a string. */
function hash(s) { let h = 2166136261; for (const c of String(s || '')) { h ^= c.codePointAt(0); h = Math.imul(h, 16777619); } return h >>> 0; }
/** The now-playing waveform: n bar heights (18–90 %), the same for the same clip. */
function waveBars(clip, n) {
  let seed = hash(clip) % 233280;
  const rnd = () => (seed = (seed * 9301 + 49297) % 233280) / 233280;
  const out = [];
  for (let i = 0; i < n; i++) out.push(18 + Math.round(rnd() * 72 * (0.55 + 0.45 * Math.sin(i / 6) ** 2)));
  return out;
}

// ---------- the sound outputs: a channel's standby (#60) ----------
/**
 * What the screen says and offers about the channels' sound outputs (#58, #60). `channels` is the state's channel
 * map; each channel's `outputs` is [{output, name, state, muted, error}] (a server before #58 has none: then
 * nothing is offered). The first output of a channel is its main one, the others its standbys (default.toml's order).
 * - `lost`: a channel is not heard because its unmuted outputs are lost or missing. `to` is the first muted output
 *   that is `ok` (null: no standby, the usual lost banner); `cmds` unmute it first and then mute the lost ones, so a
 *   returning cable never makes the sound jump back by itself. Channels losing the same output switch together.
 * - `standby`: a channel is heard on a standby while its main output is muted. `back` is true once the main output
 *   is `ok` again; `cmds` unmute it first and then mute the standby. Never sent by the screen on its own.
 * Null for either when there is nothing to say.
 */
function standbyPlan(channels) {
  const lost = [], standby = [];
  for (const [c, ch] of Object.entries(channels || {}).sort((a, b) => a[0] - b[0])) {
    const outs = (ch && Array.isArray(ch.outputs)) ? ch.outputs : [];
    if (!outs.length) continue;
    const heard = outs.filter(o => !o.muted);
    const down = heard.filter(o => o.state === 'lost' || o.state === 'missing');
    if (!heard.some(o => o.state === 'ok') && down.length) {
      const to = outs.find(o => o.muted && o.state === 'ok') || null;
      lost.push({ c, from: down[0], to, cmds: to ? [`MIXER ${c} OUTPUT ${to.output} MUTE OFF`, ...down.map(o => `MIXER ${c} OUTPUT ${o.output} MUTE ON`)] : [] });
    } else if (outs.length > 1 && outs[0].muted && heard.some(o => o.state === 'ok')) {
      const main = outs[0], on = heard.find(o => o.state === 'ok');
      const back = main.state === 'ok';
      standby.push({ c, main, on, back, cmds: back ? [`MIXER ${c} OUTPUT ${main.output} MUTE OFF`, ...heard.map(o => `MIXER ${c} OUTPUT ${o.output} MUTE ON`)] : [] });
    }
  }
  let L = null, B = null;
  if (lost.length) {
    // The first lost output that has a standby, else the first lost one; every channel losing the same output goes too.
    const first = lost.find(x => x.to) || lost[0];
    const same = lost.filter(x => x.from.name === first.from.name && x.to);
    L = { from: first.from.name, state: first.from.state, error: first.from.error, to: first.to ? first.to.name : null, cmds: same.flatMap(x => x.cmds) };
  }
  if (standby.length) {
    const first = standby.find(x => x.back) || standby[0];
    const same = standby.filter(x => x.main.name === first.main.name && x.back === first.back);
    B = { main: first.main.name, mainState: first.main.state, on: first.on.name, back: first.back, cmds: same.flatMap(x => x.cmds) };
  }
  return { lost: L, standby: B };
}

/**
 * Does the game go on? Its clock runs, or was seen to move: one left standing yesterday does not count (#401). `was` is what this
 * gave last, `first` a state read whole.
 */
function gameOn(was, match, first) {
  const clock = match.clock || '', zero = !clock || clock === '00:00', old = was || { on: false, clock: '' };
  return { on: match.running === true || (!zero && (old.on || (!first && clock !== old.clock))), clock };
}

/** What In-game shows of the match, by the game type (#920): all of it when nothing is said. */
function shownOf(show) { return { score: !show || show.score !== false, clock: !show || show.clock !== false }; }

/** The lines of `CHECK` as they are shown (#401): `trouble`, the worst first, then `fine`, and what is not used here last. */
function beforeGame(check, up) {
  if (!up) {
    const unknown = ['sound', 'songs', 'spotify', 'ovr', 'automations'].map(c => ({ check: c, is: 'unknown' }));
    return { is: 'bad', trouble: [], fine: unknown };
  }
  const of = (...is) => (check ? check.checks : []).filter(c => is.includes(c.is));
  return { is: check ? (check.is === 'off' ? 'ok' : check.is) : 'wait', trouble: [...of('bad'), ...of('warn')], fine: [...of('ok'), ...of('wait'), ...of('off')] };
}

/**
 * What there is to look at in an answer to CHECK, one key for each, as clients/qt gamecheck.cpp: the line, that it is bad, each song that is
 * not found, each shortcut without a song and each output that does not answer. A closed line on In-game comes back when there is one that was not there (#823).
 */
function troubleKeys(check) {
  const keys = new Set();
  for (const c of (check && check.checks) || []) {
    if (c.is !== 'warn' && c.is !== 'bad') continue;
    keys.add(c.check);
    if (c.is === 'bad') keys.add(c.check + '!');
    for (const m of c.missing || []) keys.add(`${c.check} ${m.clip}`);
    for (const e of c.empty || []) keys.add(`${c.check} empty ${e.lane}`);
    for (const o of c.outputs || []) if (o.state !== 'ok') keys.add(`${c.check} ${o.channel}-${o.output}`);
  }
  return keys;
}
/** The closed line after this answer: null when it is there again, else what is still known. */
function stillClosed(closed, check) {
  if (!closed || !check || check.is === 'wait') return closed;
  const now = troubleKeys(check);
  return [...now].every(k => closed.has(k)) ? now : null;
}

/** A cover's address as the first layer of a `background:`; nothing when it is not an address that may stand there. */
function coverLayer(url) {
  return /^(https:\/\/[\w.\-/%?=&~:+,]+|data:image\/(jpeg|png);base64,[\w+/=]+)$/.test(url || '') ? `url("${url}") center/cover,` : '';
}

if (typeof module !== 'undefined') {
  module.exports = { tappedTwice, kindOf, qrSvg, whoScored, whoTyped, wrongOwn, networkCommand, gameOn, beforeGame, troubleKeys, stillClosed, feedOf, feedText, split, quote, Framer, anyDucked, announceCommands, stopCommands, padCommand, newGameCommand, resendsItself, stopNowCommands, networkNow,
    tr, languageOf, setLanguage, told, toldRefusal, stoppableLanes, groupsOf, nextUp, nextEffectAddr, gameTypePreview, gameTypeFile, gameTypeWords, gameTypeIn, busName, messageText, refusalReason, laneSound, addToLane, removeFromLane, comingUp, entryNow, cueOnLane, laneMixes, planAdd, planAddAll, isLink, linkSays, planMove, planTake, padLayout, sheetDefaultHeight, personName, readoutOrder,
    sentAnew, stopLanded, stopShows, stopShown,
    lineupState, startOf, waveBars, setupNote, laneTime, laneRuns, standbyPlan, teamsCommand, clockCommand, nextPeriod, nextPeriodText, formatLabel, formatBreak, handsOver, handOverOf, coverLayer, howOver, ARMS, spotifySays, accountOf };
}
if (typeof document === 'undefined') { /* loaded by the unit test */ } else begin();

async function begin() {
  const lang = languageOf(localStorage.getItem('rinkdj.lang'), navigator.languages);
  if (lang !== 'en') {
    // the network may be away just now (#382): a few times, and then in English
    const read = async f => {
      for (let i = 0; i < 10; i++) {
        try { const r = await fetch(`lang/${f}.${lang}.json`); return r.ok ? await r.json() : null; } catch { await new Promise(r => setTimeout(r, 1000)); }
      }
      return null;
    };
    const [words, engine] = await Promise.all([read('web'), read('engine')]);
    if (words) {
      setLanguage(lang, words, engine);
      document.documentElement.lang = lang;
      // the texts of the page itself; what is drawn later goes through tr()
      const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      while (walk.nextNode()) {
        const n = walk.currentNode, text = n.data.trim().replace(/\s+/g, ' ');
        if (text && words[text]) n.data = n.data.replace(/^(\s*)[^]*?(\s*)$/, (all, a, b) => (/^[.,]/.test(words[text]) ? '' : a) + words[text] + b);
      }
      for (const a of ['title', 'placeholder', 'aria-label']) for (const e of document.querySelectorAll(`[${a}]`)) e.setAttribute(a, tr(e.getAttribute(a)));
    }
  }
  main();
}


function main() {
  // the names people see, from names.js
  for (const e of document.querySelectorAll('[data-name]')) {
    if (e.tagName === 'META') e.content = NAMES[e.dataset.name]; else e.textContent = NAMES[e.dataset.name];
  }
  // ---------- state, from the server only ----------
  const S = {
    up: false,
    channels: {},          // channel → {duck, layers: {n: lane}, output}
    show: shownOf(),       // what In-game shows of the match (#920)
    match: {},             // MATCH INFO object, merged with MATCHINFO events
    transition: { kind: 'cut' },   // the one that is armed (#419)
    alerts: [],            // what the scripts tell, each with when it was heard of
    matchAt: Date.now(),   // when the match's clock was last given
    ovr: {},               // {on, source, game, polling, connected, last_update}: the server's connection to the game's site (#40, #467)
    events: new Map(),     // id → MATCH event, kept in the order given
    seen: new Map(),       // id → assist count first seen, for "ASSIST ADDED"
    leaving: {},           // "1-60" → { clip, until }: a stopped song that still fades out
    from: {},              // "1-60" → when a song told of before it begins does
    pos: {},               // "1-60" → {pos, at, length, running}
    duck: {},              // channel → the DUCK level last given in a MIXER event (INFO gives the level mid-fade)
    clips: [],             // [{clip, length}] from CLS
    clipLen: {},           // clip → length (ms)
    tracks: Object.create(null), // the Spotify songs known: clip → {title, artist, length, art}
    games: null,           // the day's games (MATCH GAMES), for the game's start time
    roster: null,          // MATCH ROSTER, or null before OVR has the line-up
    rosterAt: 0,           // when the line-up was read last
    play: null,            // does the game go on (gameOn)
    automation: [],        // the automations, for the goal songs of the players (#688)
    check: null,           // what CHECK answered (#401), or null: not asked, or an engine without it
  };
  let sheet = null;
  try { sheet = JSON.parse(localStorage.getItem('rinkdj.sheet') || 'null'); } catch (e) { /* the default */ }
  const local = {
    sheet: sheet && ['open', 'collapsed', 'max'].includes(sheet.mode) ? sheet : { mode: innerWidth < 600 ? 'collapsed' : 'open', h: null },   // the Game sheet's size
    tab: localStorage.getItem('rinkdj.sheetTab') || 'events',
    badge: 0,              // events that came while the Events tab was not shown
    view: 'game',          // game, plan or setup
    page: 'gametype',      // the Setup page shown
    skin: localStorage.getItem('rinkdj.skin') || 'dark',
    duck: +(localStorage.getItem('rinkdj.duck') || 20),
    lane: localStorage.getItem('rinkdj.songLane') || '1-60',
    standby: localStorage.getItem('rinkdj.standby') === 'auto' ? 'auto' : 'ask',   // #60: when the sound is lost, ask or switch at once
    filter: '',
    landscape: localStorage.getItem('rinkdj.landscape'),   // on or off as chosen here; null: on from a tablet's size (#844)
    armed: 0,              // New game: when the first press was (a second within 4 s starts it)
    edit: null,            // the score being corrected: {home, away}, or null when the editor is closed
  };
  S.session = null;        // {name, modified}: the session loaded or saved last
  const $ = id => document.getElementById(id);
  const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  // The screen's HELLO name, the same over reconnects and reloads (the server remembers its replies by it, so a
  // resend runs once). Kept per browser; a second tab of the same browser takes NAME-2, so they don't take over
  // each other's connection.
  let NAME = localStorage.getItem('rinkdj.name');
  if (!NAME) { NAME = 'web-' + Math.random().toString(36).slice(2, 8); localStorage.setItem('rinkdj.name', NAME); }
  async function claimName() {
    if (typeof BroadcastChannel === 'undefined') return;
    const bc = new BroadcastChannel('rinkdj.names'), base = NAME, taken = new Set(), me = Math.random();
    let mine = null, asking = null;
    bc.onmessage = e => {
      if (e.data.ask && e.data.ask === mine) bc.postMessage({ have: mine });
      // two that were loaded at once ask for the same: one of them takes it
      else if (e.data.ask && e.data.ask === asking) { if (me < e.data.me) bc.postMessage({ have: asking }); else taken.add(asking); }
      if (e.data.have) taken.add(e.data.have);
    };
    for (let i = 1; ; i++) {
      const n = i === 1 ? base : `${base}-${i}`;
      asking = n;
      bc.postMessage({ ask: n, me });
      await new Promise(r => setTimeout(r, 150));
      if (!taken.has(n)) { mine = NAME = n; return; }
    }
  }
  // A screen on another computer is paired once: the server's token, under the name it was paired with.
  const stored = () => { try { return JSON.parse(localStorage.getItem('rinkdj.pairing') || 'null'); } catch (e) { return null; } };
  let paired = stored();
  /** Another tab may have paired this browser anew: that pairing is this tab's too. True when it is another one than this tab had. */
  function follow() {
    const now = stored();
    if (!now || paired && now.token === paired.token) return false;
    paired = now;
    return true;
  }
  // A pairing is one name, and the engine keeps one connection of a name: two tabs of a paired browser would throw each other out
  // for as long as both are open (#881). The one that was opened or asked for last has it; the others say so and wait.
  const tabs = typeof BroadcastChannel === 'undefined' ? null : new BroadcastChannel('rinkdj.paired');
  let here = 0, elsewhere = 0;   // when this tab took the connection; when another one took it, 0 while it is this one's
  const tellTabs = what => { if (tabs && paired) tabs.postMessage({ name: paired.name, ...what }); };
  // later than the other tab's, also when the clock has been set back
  function takeHere() { here = Math.max(Date.now(), here + 1, elsewhere + 1) + Math.random(); elsewhere = 0; tellTabs({ took: here }); }
  if (tabs) tabs.onmessage = e => {
    const { name, took, left, asks } = e.data;
    follow();
    if (!paired || name !== paired.name) return;
    if (took > here) { elsewhere = took; pairing = false; $('pairview').hidden = true; if (retry) { clearTimeout(retry); retry = null; } drop(); }
    else if ((took || asks) && !elsewhere) tellTabs({ took: here });
    else if (left && left === elsewhere) useHere();   // it was closed: this one goes on by itself
  };
  // another tab paired, or forgot it
  addEventListener('storage', e => {
    if (e.key !== null && e.key !== 'rinkdj.pairing') return;
    if (!stored()) { if (elsewhere) location.reload(); } else if (follow()) tellTabs({ asks: true });
  });
  function useHere() { if (!stored()) return location.reload(); follow(); takeHere(); backoff = 500; lost = Date.now(); if (!ws && !retry) connect(); render(); }
  addEventListener('pagehide', () => { if (here && !elsewhere) tellTabs({ left: here }); });
  addEventListener('pageshow', e => { if (e.persisted && paired) useHere(); });
  $('usehere').onclick = useHere;
  let access = null;   // full, readonly or none, as HELLO said
  // what it may (#846): viewer, volunteer, dj or admin, as HELLO said. An Engine from before the roles let who had full access do all but see the
  // list of what was played; and `PAIR ROLE` would be a wrong PIN there, so it is sent only to one that `knowsRoles`
  let role = '', knowsRoles = false;
  const ROLES = ['viewer', 'volunteer', 'dj', 'admin'];
  const may = least => ROLES.indexOf(role) >= ROLES.indexOf(least);
  /** A Volunteer or a Viewer: what it may not do is not shown. As it was last, while Engine is away. */
  const limited = () => role !== '' && !may('dj');
  const roleName = r => ({ admin: tr('Admin'), dj: tr('DJ'), volunteer: tr('Volunteer'), viewer: tr('Viewer') })[r] || '';
  function setRights(h) {
    access = h.access || 'full';
    knowsRoles = !!h.role;
    role = access === 'none' ? '' : h.role || (access === 'readonly' ? 'viewer' : 'admin');
  }
  let pairing = false; // the pairing view is up: the connection is fine, the screen just may not act yet

  // ---------- connection ----------
  // A PING every 2 s. Nothing heard for 4 s (a PONG 2 s late), or no connection within 4 s: the connection is
  // dropped, "Offline — reconnecting" shows, and the screen connects again, says HELLO and SUBSCRIBEs again.
  const AWAY_MS = 10000, PING_MS = 2000, SILENT_MS = 4000, OPEN_MS = 4000, LATE_MS = 3000, GONE_MS = 15000;
  let ws = null, backoff = 500, reqN = 0, refreshTimer = null, heard = 0, opened = 0, wasUp = false, retry = null, lost = Date.now();
  const READ_MS = 200;
  let unread = null, reading = false;   // since when there is news that the lanes were not read after, and whether they are read now
  let gone = Date.now();   // since when the box is not there (#404); 0 while it is
  let moving = null;   // the Wi-Fi the box was sent to from here, until it is found again
  let refused = 0;      // how often the page was reached and OVCP was not, over https (#664): from the third time on it is the browser
  const pending = new Map();
  const lastPress = new Map();   // button key → the id of its last press: an older one says nothing more
  const ND = new Map();       // button key → {id, cmd, at}: a press whose reply did not come
  const resend = [];          // {id, cmd, at}: idempotent commands to send again after a reconnect
  // REQ ids new for each page load: the server remembers a screen's replies by its name for 60 s, so after a
  // reload "w1" would get the old page's reply.
  const REQ = 'w' + Math.random().toString(36).slice(2, 8) + '-';
  const framer = new Framer(onReply, onEvent);

  function connect() {
    retry = null;
    const proto = location.protocol === 'https:' ? 'wss' : 'ws';
    const sock = ws = new WebSocket(`${proto}://${location.host}/ovcp`);
    framer.buf = ''; framer.want = null;
    opened = Date.now(); heard = 0;
    sock.onopen = () => {
      heard = Date.now(); refused = 0;
      start();
    };
    sock.onmessage = e => { if (sock === ws) { heard = Date.now(); framer.feed(e.data); } };
    sock.onclose = () => { if (sock === ws) drop(); };
  }

  /** The connection is gone (closed, or silent): forget it, tell the operator, connect again. */
  function drop() {
    const sock = ws;
    ws = null;
    if (sock) { sock.onopen = sock.onmessage = sock.onclose = null; try { sock.close(); } catch (e) { /* gone */ } }
    S.up = false;
    health = null; healthAsked = false; healthWhy = ''; hearing = false;
    for (const p of pending.values()) p.rej(new Error('disconnected'));
    pending.clear();
    render();
    if (elsewhere) return;   // another tab has it, until this one is asked for
    if (!lost) lost = Date.now();
    if (!gone) gone = lost;
    if (!retry) { retry = setTimeout(connect, backoff); backoff = Math.min(backoff * 2, 4000); }
    why();
  }

  /** A box talks only encrypted on a network that is not its own (#664). Then http only leads on to https. And a browser may take the
   * page there, after its warning, and still refuse OVCP. */
  async function why() {
    let r;
    // to https is to somewhere else, where this page may not look: it goes there itself (#835)
    try { r = await fetch('/', { cache: 'no-store', redirect: 'manual' }); } catch (e) { return; }   // it is just not there
    if (r.type === 'opaqueredirect' || r.headers.get('x-ovdj-only-encrypted')) location.reload();
    else if (location.protocol === 'https:' && r.ok && !S.up && !wasUp && !pairing) { refused++; render(); }
  }

  setInterval(() => {
    if (!ws) return;
    if (ws.readyState === 1 && heard) {
      const t = performance.now();
      send('PING').then(() => { $('lat').textContent = `${Math.round(performance.now() - t)} ms`; }).catch(() => {});
    }
  }, PING_MS);
  let looked = Date.now();
  setInterval(() => {
    const now = Date.now(), slept = now - looked > 1500;
    looked = now;
    if (!ws) return;
    // A phone that slept, or showed another app, ran nothing here and heard nothing: that is not a connection that is gone (#1024).
    // It is asked, and has as long as ever to answer; but after GONE_MS OV DJ Engine has closed it.
    if (slept && ws.readyState !== 1) opened = now;
    else if (slept && heard && now - heard < GONE_MS) { heard = now; send('PING').catch(() => {}); }
    if (ws.readyState !== 1 && Date.now() - opened > OPEN_MS) drop();
    else if (ws.readyState === 1 && heard && Date.now() - heard > SILENT_MS) drop();
  }, 250);

  /** Say who this screen is; a screen the server does not know from another computer pairs first. */
  async function start() {
    try {
      const h = await send(`HELLO 0.1 ${quote(paired ? paired.name : NAME)}` + (paired ? ` TOKEN ${paired.token}` : ''));
      // The server forgot this screen (UNPAIR): pair again.
      if (h.code === 503 && follow()) { takeHere(); return drop(); }   // another tab has paired anew meanwhile
      if (h.code === 503) { forgetLocally(); return letMeIn(); }
      let said = {};
      try { said = JSON.parse(h.line); } catch (e) { /* an older server */ }
      setRights(said);
      if (access === 'none') return letMeIn();
      linkCode = ''; asking.forget();   // it is in already, and the code is left for somebody else
      $('pairview').hidden = true;
      const st = await send('SUBSCRIBE');
      S.duck = {};
      // The state as the server has it now, nothing kept from before: the game may have changed meanwhile.
      resetMatch();
      if (st.line) applyState(told(JSON.parse(st.line)));
      send('MESSAGES IDS').catch(() => {});   // refusals with their message's ID, which says what kind it is (#846); an older server refuses, and goes on in words
      await loadLog();
      loadRoster(); loadGames(); loadClips(); loadTracks();
      pairing = false;
      checkOld = true;
      S.up = true; wasUp = true; backoff = 500; lost = 0; gone = 0; moving = null;
      render();
      for (const r of resend.splice(0)) if (Date.now() - r.at < REMEMBER_MS) send(r.cmd, r.id).catch(() => {});
    } catch (e) { console.warn('OVCP: start failed', e); drop(); }
  }

  /** This device has another role now. Engine says which, as on its own computer it is an Admin whatever its name is. */
  async function roleAgain() {
    const was = role, r = await send(`HELLO 0.1 ${quote(paired.name)} TOKEN ${paired.token}`).catch(() => null);
    if (!r || r.code !== 201) return;
    setRights(JSON.parse(r.line));
    if (!may('admin')) { if (other) closeOther(); if (devs) closeDevices(); }
    if (!may('dj')) { health = null; healthAsked = false; }
    $('menu').hidden = true;
    if (role !== was) toast(tr('This device is {role} now', { role: roleName(role) }));
    render();
  }

  // ---------- pairing (setup: shown only on a screen the server does not know yet) ----------
  const asking = new Asking(send, REMEMBER_MS, sessionStorage);   // asking.js
  /** Ask to be paired, and be it if the answer says so. Throws when no answer came: it is asked again when there is a connection. */
  async function askToPair(cmd) {
    const r = await asking.ask(cmd);
    if (r.code === 201 && !r.taken) {
      r.taken = true;   // two may have asked
      const p = JSON.parse(r.line);
      letIn(p);
      if (p.left || Asking.byLink(cmd)) sayLetIn(p);
      $('pairerr').textContent = '';
      await start();
    }
    return r;
  }
  const PIN_SAYS = code => code === 503 ? tr('Too many wrong PINs. Pairing is closed for a while, at most an hour: a device that is in shows how long.') : tr('Wrong PIN. Look again: it changes every 5 minutes and after each pairing.');
  /** The engine does not know this device: what was asked and not answered, a link's code, or else the PIN. */
  async function letMeIn() {
    const late = asking.late;
    if (!late) { linkCode = linkCode || asking.forget(); return linkCode ? pairByLink() : showPair(); }
    const r = await askToPair(late).catch(() => null);
    if (!r || r.code === 201) return;
    showPair();
    $('pairerr').textContent = Asking.byLink(late) ? LINK_SAYS() : PIN_SAYS(r.code);
  }
  function showPair() {
    backoff = 500;
    pairing = true; render();   // the connection stays and keeps its PING; no "Offline" banner over the pairing view
    const v = $('pairview');
    if (v.hidden) {
      v.hidden = false;
      $('pairsays').textContent = tr('{engine} does not know this device yet.', NAMES);
      // our own words alone, so they may be markup
      $('pairwhere').innerHTML = [tr('On {engine}\'s own display, if it has one', NAMES),
        tr('On a device that is in: {web}, or in {desktop} {setup}', { ...NAMES, web: `<b>${tr('⋯ › Pair another device')}</b>`, setup: `<b>${tr('Setup › {engine} › Pair another device', NAMES)}</b>` }),
        tr('On the computer with {engine}: {command}', { ...NAMES, command: '<b>sudo ovdj-kit pin</b>' })].map(t => `<li>${t}</li>`).join('');
      $('pairerr').textContent = '';
      $('pairgo').disabled = false;
      $('pin').value = '';
      $('pin').focus();
    } else if ($('pairerr').textContent === NO_CONTACT()) $('pairerr').textContent = '';   // there is contact again
  }
  // ---------- a QR code that another device showed (#764): its link ends here, with the code after `#` ----------
  let linkCode = '';
  function takeLink() {
    const m = /^#pair=([0-9a-z]{16})$/i.exec(location.hash);
    if (!m) return;
    linkCode = m[1];
    history.replaceState(null, '', location.pathname + location.search);   // neither in the address nor in what is shared of it
    if (!$('pairview').hidden) pairByLink();
  }
  const NO_CONTACT = () => tr('Not connected to {product}. Trying again…', NAMES);
  const LINK_SAYS = () => tr('The QR code has been used, or is more than 5 minutes old. Ask for a new one, or use the PIN.');
  /** Pair with it, once; without one that is good the PIN is asked for. */
  async function pairByLink() {
    const code = linkCode;
    linkCode = '';
    const r = await askToPair(`PAIR ${code} ${quote(kindOf(navigator.userAgent, navigator.maxTouchPoints))}`).catch(() => null);
    if (r && r.code === 201) return;
    showPair();
    $('pairerr').textContent = r ? LINK_SAYS() : NO_CONTACT();
  }
  function sayLetIn(p) {
    $('letbytxt').textContent = [tr('Paired as {name}.', p), p.by ? tr('{by} let this device in.', p) : '', p.left ? tr('It is let in for {h} hours, until somebody keeps it: ⋯ › Paired devices.', { h: Math.round(p.left / 3600) }) : ''].filter(Boolean).join(' ');
    $('letby').hidden = false;
    setTimeout(() => { $('letby').hidden = true; }, 15000);
  }
  addEventListener('hashchange', takeLink);
  takeLink();
  $('letbyok').onclick = () => { $('letby').hidden = true; };
  function letIn(p) {
    paired = { name: p.name, token: p.token };
    localStorage.setItem('rinkdj.pairing', JSON.stringify(paired));
    takeHere();
  }
  /** Only this tab's own: what another tab has paired since stays. */
  function forgetLocally() {
    const now = stored();
    if (now && paired && now.token === paired.token) localStorage.removeItem('rinkdj.pairing');
    paired = null;
  }
  $('pin').oninput = e => { e.target.value = e.target.value.replace(/\D/g, '').slice(0, 6); };
  $('pairform').onsubmit = async e => {
    e.preventDefault();
    const pin = $('pin').value, name = $('pairname').value.trim();
    const err = $('pairerr');
    if (!/^\d{6}$/.test(pin)) { err.textContent = tr('The PIN has 6 digits.'); return; }
    if (!name) { err.textContent = tr('Give this device a name, such as "Bench tablet".'); return; }
    $('pairgo').disabled = true;
    try {
      const r = await askToPair(`PAIR ${pin} ${quote(name)}`);
      if (r.code !== 201) err.textContent = PIN_SAYS(r.code);
      if (r.code !== 201 && r.code !== 503) { $('pin').value = ''; $('pin').focus(); }
    } catch (x) { if (pairing) err.textContent = NO_CONTACT(); }
    $('pairgo').disabled = false;
  };

  $('lookagain').onclick = () => {
    clearTimeout(retry); retry = null; backoff = 500; lost = Date.now();
    if (ws) drop(); else connect();
    render();
  };
  setInterval(() => { if (!S.up) render(); }, 1000);

  // ---------- a tablet that stays on (#148) ----------
  // Browsers keep a screen on only for a page on HTTPS (or on this computer); else say once what to set by hand.
  if (matchMedia('(pointer:coarse)').matches) {
    if ('wakeLock' in navigator) {
      const hold = () => { if (document.visibilityState === 'visible') navigator.wakeLock.request('screen').catch(() => {}); };
      document.addEventListener('visibilitychange', hold); hold();
    } else if (!localStorage.getItem('rinkdj.awake')) $('awake').hidden = false;
    $('awakeok').onclick = () => { localStorage.setItem('rinkdj.awake', '1'); $('awake').hidden = true; };
  }
  // Safari's pinch, which touch-action does not always stop
  document.addEventListener('gesturestart', e => e.preventDefault());

  // The corner menu: pair another screen (its PIN), forget this one.
  $('menubtn').onclick = () => {
    const m = $('menu');
    m.hidden = !m.hidden;
    $('forget').hidden = !paired;
    $('pairother').hidden = $('devices').hidden = !may('admin');
    $('myrole').textContent = tr('This device: {role}', { role: roleName(role) });
    $('myrole').hidden = !role;
  };
  // the browser's own first, and then each in its own name, so that who chose the wrong one finds back (#434)
  const chosen = localStorage.getItem('rinkdj.lang'), own = LANGS[languageOf(null, navigator.languages)];
  $('langs').innerHTML = [['', tr('As this device ({language})', { language: own })], ...Object.entries(LANGS)]
    .map(([l, name]) => `<option value="${l}"${l === (chosen in LANGS ? chosen : '') ? ' selected' : ''}>${name}</option>`).join('');
  $('langs').onchange = e => {
    const l = e.target.value;
    if (l) localStorage.setItem('rinkdj.lang', l);
    else localStorage.removeItem('rinkdj.lang');
    location.reload();   // the music does not notice: the server plays it
  };
  // ---------- another device is let in (#764): on a box with QR codes, one at a time as a camera that sees two may take the wrong one ----------
  // null: not open. `at` is wifi, pair or pin; `wifi` the code of the box's own Wi-Fi (null: it is on the venue's); `link` and `pin` as Engine gave
  // them, with `until`; `came` the name of the device that has used the link
  let other = null;
  const roleSays = (r, lends) => [r === 'admin' ? '' : r === 'dj' ? tr('Everything in a game, and its songs and game types. Not the network, updates or devices.')
    : r === 'volunteer' ? tr('Play shortcuts, change the score and the clock, and speak.') : tr('See the game and what plays, and change nothing.'), lends && r !== 'dj' ? tr('Let in for 6 hours.') : ''].filter(Boolean).join(' ');
  const lasts = v => ({ ...v, until: Date.now() + v.seconds * 1000 });
  async function openOther() {
    const o = other = { at: '', wifi: null, link: null, pin: null, role: 'volunteer', came: '', asks: false };
    if (S.network) await askWifi();
    if (other !== o) return;
    o.at = o.wifi ? 'wifi' : S.network ? 'pair' : 'pin';   // an ordinary computer has no QR codes
    o.old = !S.network;
    drawOther(); $('lettitle').focus({ preventScroll: true });
    askOther();
  }
  async function askWifi() {
    const o = other, r = await send('NETWORK').catch(() => null);
    if (other !== o || !r || r.code !== 201) return;
    o.wifi = JSON.parse(r.line).qr || null;
    if (!o.wifi && o.at === 'wifi') o.at = 'pair';
  }
  /** What the page now shown has to have, new when the old one has run out. */
  async function askOther() {
    const o = other;
    if (!o || o.asks || !S.up) return;
    const due = v => !v || Date.now() >= v.until;
    if (o.at === 'pair' && !o.came && due(o.link)) {
      o.asks = true;
      const was = o.role, r = await send(knowsRoles ? `PAIR LINK ROLE ${was.toUpperCase()}` : 'PAIR LINK').catch(() => null);
      o.asks = false;
      if (other !== o) return;
      if (r && r.code === 201) o.link = lasts(JSON.parse(r.line));
      else if (r) { o.at = 'pin'; o.old = true; }   // an older Engine has no links
      if (o.role !== was) o.link = null;   // another was chosen meanwhile
      if (r && due(o.link)) return askOther();
    } else if (o.at === 'pin' && !o.came && due(o.pin)) {
      o.asks = true;
      const was = o.role, r = await send(knowsRoles ? `PAIR ROLE ${was.toUpperCase()}` : 'PAIR').catch(() => null);
      o.asks = false;
      if (other !== o) return;
      if (r && r.code === 201) o.pin = o.role === was ? lasts(JSON.parse(r.line)) : null;
      if (r && due(o.pin)) return askOther();
    }
    drawOther();
  }
  setInterval(askOther, 1000);
  function drawOther() {
    const o = other;
    $('let').hidden = !o;
    if (!o) return;
    for (const b of $('letat').children) { b.classList.toggle('on', b.dataset.let === o.at); b.setAttribute('aria-pressed', b.dataset.let === o.at); }
    $('letat').hidden = !!o.old;
    $('letat').children[0].hidden = !o.wifi; $('letat').children[1].hidden = !!o.old;
    $('letat').children[1].textContent = o.wifi ? tr('2 Pair') : tr('Pair');
    const came = o.at !== 'wifi' && o.came, qr = came ? null : o.at === 'wifi' ? o.wifi : o.at === 'pair' && o.link ? o.link.qr : null, n = S.network || {};
    $('letqr').hidden = !qr;
    if (qr) morph($('letqr'), qrSvg(qr));
    $('letin').hidden = !came;
    if (came) $('letin').innerHTML = `<b>${esc(tr('{name} is in', { name: o.came }))}</b><span>${esc([roleName(o.is), o.is && roleSays(o.is, false)].filter(Boolean).join('. '))}</span>`;
    const pin = o.at === 'pin' && !came ? o.pin : null, mins = v => Math.max(1, Math.ceil((v.until - Date.now()) / 60000));
    $('letpin').hidden = !(pin && pin.pin); $('letpin').textContent = pin && pin.pin || '';
    $('letlead').textContent = qr ? tr('Point the new phone\'s camera here') : pin && pin.pin ? tr('Type this PIN on the new device') : '';
    const link = o.at === 'pair' && !came && o.link ? o.link : null;
    $('letname').textContent = link ? tr('or open {address} on it and type the PIN', { address: 'ovdj.local' }) : '';
    $('letsays').textContent = came ? '' : o.at === 'wifi' ? tr('It joins the Wi-Fi {name}. If it says that there is no internet, stay on it.', { name: n.own || '' })
      : pin ? pin.pin ? tr('Good for {n} min, and for one device.', { n: mins(pin) }) : tr('Pairing is closed after wrong PINs. A new PIN in {n} min.', { n: mins(pin) })
        : o.at === 'pair' && o.link ? [tr('Good for {n} min, and for one device.', { n: mins(o.link) }), paired ? tr('Made by {name}.', paired) : '', o.wifi ? '' : tr('The phone has to be on the Wi-Fi {name} first: {engine} never gives away its password.', { name: n.venue || '', ...NAMES }),
          /^https:/i.test(o.link.url || '') ? tr('It warns the first time, because {engine} made its certificate itself: choose to see more, and to go on.', NAMES) : ''].filter(Boolean).join(' ')
          : tr('Asking {product}…', NAMES);
    $('letrole').hidden = !knowsRoles || o.at === 'wifi' || !!came;
    for (const b of $('letroles').children) { b.classList.toggle('on', b.dataset.role === o.role); b.setAttribute('aria-pressed', b.dataset.role === o.role); }
    $('letrolesays').textContent = roleSays(o.role, !!S.network);
    $('letclose').hidden = !came;
    $('letnext').hidden = !(came || o.at === 'wifi');
    $('letnext').textContent = came ? tr('Let in one more') : tr('Next');
  }
  function closeOther() { other = null; drawOther(); $('menubtn').focus({ preventScroll: true }); }
  $('letx').onclick = $('letclose').onclick = closeOther;
  $('letat').onclick = e => { const b = e.target.closest('[data-let]'); if (b && other) { other.at = b.dataset.let; other.came = ''; drawOther(); askOther(); } };
  // both the code and the PIN carry it, so those that are shown are for the role that was chosen before
  $('letroles').onclick = e => { const b = e.target.closest('[data-role]'); if (!b || !other || other.role === b.dataset.role) return; other.role = b.dataset.role; other.link = other.pin = null; drawOther(); askOther(); };
  $('letform').onsubmit = e => {
    e.preventDefault();
    if (!other || $('letnext').hidden) return;
    if (other.at === 'wifi') other.at = 'pair';
    else Object.assign(other, { came: '', link: null, pin: null, at: other.wifi ? 'wifi' : other.old ? 'pin' : 'pair' });   // the next phone needs the Wi-Fi too
    drawOther(); askOther();
  };
  // A key held down is one press (#885). The browser clicks the button again at each repeat of Enter, and a shortcut would start, stop,
  // start…; and Who scored?, which the first press opened, would take the next for its answer, or a 1 held down for 11.
  // Esc stops the music once, and does not go on to close what is open (#963).
  addEventListener('keydown', e => {
    if (!e.repeat || !(e.key === 'Escape' || e.key === 'Enter' && e.target.closest('button') || who && /^([0-9]|Enter)$/.test(e.key))) return;
    e.preventDefault(); e.stopImmediatePropagation();
  }, true);
  // Esc is Fade out, over this too (#697); with nothing to stop it closes
  addEventListener('keydown', e => {
    if (e.key !== 'Escape' || !other || !$('pairview').hidden) return;
    e.preventDefault();
    if (document.body.classList.contains('heard')) $('stop').click(); else closeOther();
  });
  /** A device has paired, with this one's link? */
  function onPaired(b) {
    if (!other || !other.link && !other.pin || other.came || (b.by || null) !== (paired ? paired.name : null) || !b.by && other.at === 'wifi') return;
    other.came = b.name; other.is = b.role || (b.readonly ? 'viewer' : ''); if (!other.old) other.at = 'pair';
    drawOther();
  }
  // ---------- who is let in (#768, #770): each with its role (#846) and a cog, for another role, Keep this device and Forget ----------
  const COG = '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="3"/><path d="M10.5 3.500h3l.5 2.400 1.800.700 2-1.300 2.100 2.100-1.300 2 .7 1.800 2.400.500v3l-2.400.500-.7 1.800 1.300 2-2.100 2.100-2-1.300-1.800.700-.5 2.400h-3l-.5-2.400-1.800-.7-2 1.300-2.100-2.100 1.300-2-.7-1.800-2.400-.5v-3l2.400-.5.7-1.800-1.300-2 2.100-2.100 2 1.300 1.800-.7z"/></svg>';
  // null: not open. `list` as Engine gave it, `menu` the device whose cog is open, `asks` the one that is to be forgotten
  let devs = null, devTimer = null, asksMe = false;
  const isMe = d => !!paired && d.name === paired.name;
  async function readDevices() {
    clearTimeout(devTimer);
    const o = devs;
    if (!o) return;
    const r = S.up ? await send('PAIRED').catch(() => null) : null;
    if (devs !== o) return;
    if (r && r.ok) {
      o.list = r.list.map(l => JSON.parse(l)).sort((a, b) => isMe(b) - isMe(a) || a.name.localeCompare(b.name));
      if (o.menu && !o.list.some(d => d.name === o.menu)) o.menu = '';
      if (o.asks && !o.list.some(d => d.name === o.asks)) o.asks = '';
    }
    drawDevices();
    clearTimeout(devTimer);
    // at the latest in a minute, and when the time of one of them is over
    devTimer = setTimeout(readDevices, 1000 * Math.min(S.up ? 60 : 2, ...(o.list || []).filter(d => d.left > 0).map(d => d.left + 1)));
  }
  const roleOf = d => d.role || (d.admin ? 'admin' : d.readonly ? 'viewer' : 'dj');
  // not let in for a time: an ordinary computer's all, and the password's, a DJ and an Admin
  const stays = d => !('left' in d) || d.way === 'password' || d.left === null && ['admin', 'dj'].includes(roleOf(d));
  function deviceSays(d) {
    const lends = 'left' in d, over = lends && d.left !== null && d.left <= 0, min = Math.ceil((d.left || 0) / 60);
    const left = stays(d) ? tr('Stays') : d.left === null ? tr('Kept') : over ? tr('Until it disconnects') : min >= 60 ? tr('{h} h {n} min left', { h: Math.floor(min / 60), n: min % 60 }) : tr('{n} min left', { n: min });
    const how = over ? tr('Its 6 hours are over') : d.user ? tr('Password, as {user}', d) : d.way === 'password' ? tr('Engine password') : d.way === 'pin' ? tr('PIN')
      : d.way === 'code' ? d.by ? tr('QR code, from {by}', d) : tr('QR code') : '';
    const where = isMe(d) ? tr('This device') : d.connected ? '' : d.away >= 0 ? tr('Last here {n} min ago', { n: Math.ceil(d.away / 60) }) : tr('Not connected');
    return [[roleName(roleOf(d)), left].join(' · '), [where, how].filter(Boolean).join(' · ')];
  }
  function drawDevices() {
    const o = devs;
    $('devs').hidden = !o;
    if (!o) return;
    morph($('devlist'), (o.list || []).map(d => {
      const open = o.menu === d.name, may = !stays(d), is = roleOf(d);
      return `<div class="dev${d.connected ? ' in' : ''}"><div><b>${esc(d.name)}</b>${deviceSays(d).filter(Boolean).map(t => `<span>${esc(t)}</span>`).join('')}</div>`
        + `<button type="button" class="devcog" data-cog="${esc(d.name)}" aria-haspopup="menu" aria-expanded="${open}" aria-label="${esc(tr('Settings of {name}', d))}">${COG}</button>`
        + (open ? `<div class="devmenu" role="menu">${knowsRoles && !d.user ? `<small>${tr('Role')}</small>${[...ROLES].reverse().map(r => `<button type="button" role="menuitemradio" aria-checked="${r === is}" data-torole="${r}">${roleName(r)}</button>`).join('')}<hr>` : ''}${may ? `<button type="button" role="menuitem" data-keep="${d.left === null ? 'OFF' : 'ON'}">${d.left === null ? tr('Do not keep') : tr('Keep this device')}</button>` : ''}<button type="button" role="menuitem" data-forget="1">${tr('Forget…')}</button></div>` : '') + '</div>';
    }).join(''));
    $('devsays').textContent = !o.list ? tr('Asking {product}…', NAMES) : o.list.some(d => 'left' in d) ? tr('A Volunteer or a Viewer is forgotten after 6 hours, but never while it is in use.') : '';
    drawAsk();
  }
  /** Forget a device? Asked from the list and from the menu (#901). */
  function drawAsk() {
    const who = asksMe ? paired && paired.name : devs && devs.asks, was = $('devask').hidden;
    $('devask').hidden = !who;
    if (!who) return;
    $('devasktitle').textContent = asksMe ? tr('Forget this device?') : tr('Forget {name}?', { name: who });
    $('devasksays').textContent = tr('It is out at once. To come back it needs a PIN or a QR code.');
    if (was) $('devno').focus({ preventScroll: true });
  }
  function openDevices() {
    $('menu').hidden = true;
    devs = { list: null, menu: '', asks: '' };
    drawDevices(); $('devstitle').focus({ preventScroll: true });
    readDevices();
  }
  function closeDevices() { devs = null; clearTimeout(devTimer); drawDevices(); $('menubtn').focus({ preventScroll: true }); }
  async function orderDevice(cmd) {
    const r = await send(cmd).catch(() => null);
    if (!r) toast(tr('Not connected.'));
    else if (!r.ok) toast(refusalReason(r).replace(/^./, c => c.toUpperCase()) || tr('{engine} did not do it.', NAMES));
    readDevices();
  }
  $('devices').onclick = openDevices;
  $('devsx').onclick = closeDevices;
  $('devs').onclick = e => {
    if (!devs) return;
    const cog = e.target.closest('[data-cog]'), keep = e.target.closest('[data-keep]'), to = e.target.closest('[data-torole]'), who = devs.menu;
    if (to && to.getAttribute('aria-checked') !== 'true') orderDevice(`ROLE ${quote(who)} ${to.dataset.torole.toUpperCase()}`);
    if (keep) orderDevice(`KEEP ${quote(who)} ${keep.dataset.keep}`);
    else if (e.target.closest('[data-forget]')) devs.asks = who;
    devs.menu = cog && cog.dataset.cog !== who ? cog.dataset.cog : '';
    drawDevices();
    const first = devs.menu && $('devlist').querySelector('.devmenu [aria-checked=true], .devmenu button');
    if (first) first.focus({ preventScroll: true });
  };
  const noAsk = () => { asksMe = false; if (devs) devs.asks = ''; drawDevices(); drawAsk(); };
  $('devno').onclick = e => { e.stopPropagation(); noAsk(); };
  $('devyes').onclick = e => {
    e.stopPropagation();
    if (asksMe) { asksMe = false; drawAsk(); return forgetMe(); }
    const who = devs.asks;
    devs.asks = '';
    drawAsk();
    if (paired && who === paired.name) return forgetMe();
    drawDevices(); orderDevice(`UNPAIR ${quote(who)}`);
  };
  // as over the QR codes: Esc is Fade out first
  addEventListener('keydown', e => {
    if (e.key !== 'Escape' || !devs && !asksMe || !$('pairview').hidden) return;
    e.preventDefault();
    if (document.body.classList.contains('heard')) $('stop').click();
    else if (asksMe || devs.asks) noAsk();
    else if (devs.menu) { devs.menu = ''; drawDevices(); }
    else closeDevices();
  });
  $('pairother').onclick = () => { $('menu').hidden = true; openOther(); };
  $('forget').onclick = () => { $('menu').hidden = true; asksMe = true; drawAsk(); };
  async function forgetMe() {
    // the engine has to hear of it, and another tab has the connection
    if (elsewhere) { useHere(); for (let i = 0; i < 50 && !S.up && !pairing; i++) await new Promise(r => setTimeout(r, 100)); }
    if (!paired) return;
    const r = await send(`UNPAIR ${quote(paired.name)}`).catch(() => null);   // not connected: forgotten here anyway
    // the only Admin stays one (#846): without its token it would come back as less
    if (r && r.code === 403) { drawDevices(); return toast(refusalReason(r).replace(/^./, c => c.toUpperCase())); }
    forgetLocally();
    location.reload();
  }
  document.addEventListener('click', e => { if (!e.target.closest('.corner')) $('menu').hidden = true; });

  /** Send a command with a REQ id (a new one, or `id` again for a resend); resolves with the reply (ok or not),
   * rejects when the connection drops. */
  function send(cmd, id) {
    return new Promise((res, rej) => {
      if (!ws || ws.readyState !== 1) return rej(new Error('not connected'));
      id = id || REQ + (++reqN);
      pending.set(id, { res, rej, cmd });
      ws.send(`REQ ${id} ${cmd}\r\n`);
    });
  }

  /**
   * A press: send it, and say so when the server refuses. With `key` (the button's data-key), a reply not here
   * within 3 s marks that button "not delivered"; pressing it again resends with the same REQ id (within the
   * server's 60 s), so if the first did arrive it does not run twice. Not the stops, Pause and Announce (see sentAnew).
   * Music commands are never resent by themselves (see resendsItself).
   */
  const pressed = {};   // by lane, what was last started or stopped from here (see tappedTwice)
  async function act(cmd, what, key, wait = LATE_MS) {
    const old = key && ND.get(key);
    const again = old && old.cmd === cmd && !sentAnew(cmd) && Date.now() - old.at < REMEMBER_MS;
    const id = again ? old.id : REQ + (++reqN);
    const at = again ? old.at : Date.now();
    const [ch, l] = /^STOP (\d+)-(\d+) /.exec(cmd)?.slice(1) || [], shows = l ? stopShows(S.channels[ch]?.layers?.[l]) : '';
    if (key) { ND.delete(key); lastPress.set(key, id); render(); }
    const late = () => {
      if (key) { if (lastPress.get(key) === id) { ND.set(key, { id, cmd, at, shows }); render(); } } else toast(tr('{what}: not delivered', { what: what || cmd }));
      if (resendsItself(cmd) && !resend.some(r => r.id === id)) resend.push({ id, cmd, at });
    };
    const t = setTimeout(late, wait);
    // Fade out is no press of a shortcut: after it the next one counts
    const [, does, lane] = /^(PLAY|STOP) (\d+-\d+)(?!\d| THEN)/.exec(cmd) || [], press = lane && (does === 'PLAY' || /^pad:/.test(key)) ? { at: performance.now(), plays: does === 'PLAY' } : null;
    if (press) pressed[lane] = press;
    try {
      const r = await send(cmd, id);
      clearTimeout(t);
      if (press && !r.ok && pressed[lane] === press) delete pressed[lane];
      if (key && ND.get(key)?.id === id) { ND.delete(key); render(); }
      if (r.code === 503) { toast(tr('Not allowed: this device is not paired')); return r; }
      if (/^refused\.(role\.|not_a_volunteers)/.test(r.refusal || '')) { toast(refusalReason(r).replace(/^./, c => c.toUpperCase())); return r; }
      if (!r.ok) toast(r.code === 404 && cmd.startsWith('PLAY') ? tr(/ ONCE$/.test(cmd) || cueGone(cmd) ? '{what}: its song is not in the music folder' : '{what}: nothing cued', { what }) : `${what || cmd}: ${refusalReason(r) || `${r.code} ${r.text}`}`);
      return r;
    } catch (e) { clearTimeout(t); if (press) press.lost = true; late(); return null; }
  }

  function onReply(r) {
    if (r.req && resend.length) { const i = resend.findIndex(x => x.id === r.req); if (i >= 0) resend.splice(i, 1); }
    const p = r.req && pending.get(r.req);
    if (!p) return;
    pending.delete(r.req);
    p.res(toldRefusal(r));
  }

  async function loadLog() {
    const r = await send('MATCH LOG');
    if (!r.ok) return;
    const list = [];
    for (const l of r.list) { try { list.push(JSON.parse(l)); } catch (e) { /* skip */ } }
    setEvents(list);
  }

  /** The line-up of the game followed (404 before OVR has it). */
  async function loadRoster() {
    const game = S.ovr.game;
    if (!game) { S.roster = null; return; }
    try {
      const r = await send('MATCH ROSTER');
      if (game !== S.ovr.game) return;
      S.roster = r.code === 201 && r.line ? JSON.parse(r.line) : null;
      S.rosterAt = Date.now();
      render();
    } catch (e) { /* the next try */ }
  }
  /** The day's games, once per game followed: the start time for "Puck drop" and the line-up tabs. */
  let gamesFor = null;
  async function loadGames() {
    if (!S.ovr.game || gamesFor === S.ovr.game) return;
    gamesFor = S.ovr.game;
    try {
      const r = await send('MATCH GAMES');
      if (r.code === 201 && r.line) { S.games = JSON.parse(r.line); render(); } else gamesFor = null;
    } catch (e) { gamesFor = null; }
  }
  /**
   * The check before a game (#401): the engine's `CHECK`, read while its card or its page is seen, at once and then at most
   * every half second while things change. Not seen, it is read when it is.
   */
  const NOT_CHECKED = new Set(['TIME', 'MATCH', 'MATCHINFO', 'ALERT', 'AUTOMATIONLOG', 'TRANSITION', 'WARNING', 'NETWORK', 'UPDATE', 'OUTPUTLEVEL', 'HUSH', 'PAIRED', 'UNPAIRED', 'KEEP', 'ROLE', 'ADMIN', 'PASSWORD']);
  let checkTimer = null, checkOld = true;
  let checkShut = null;   // the line is closed (#823): what there was to look at then. Until another game or session, or something new
  function checkSoon() {
    checkOld = true;
    if (!checkTimer) checkTimer = setTimeout(() => { checkTimer = null; if (S.up && checkSeen()) readCheck(); }, 500);
  }
  async function readCheck() {
    checkOld = false;
    try {
      const r = await send('CHECK');
      S.check = r.code === 201 && r.line ? { ...told(JSON.parse(r.line)), at: Date.now() } : null;
      checkShut = stillClosed(checkShut, S.check);
      render();
    } catch (e) { checkOld = true; }   // the next connection
  }
  /** The library (CLS): lengths for the pads, sfx/ for Setup, the Media drawer. */
  async function loadClips() {
    try {
      const r = await send('CLS');
      if (!r.ok) return;
      S.clips = r.list.map(l => split(l) || []).filter(p => p.length).map(p => ({ clip: p[0], length: +p[1] || 0 }));
      S.clipLen = Object.fromEntries(S.clips.map(c => [c.clip, c.length]));
      render();
    } catch (e) { /* the next try */ }
  }
  /** The Spotify songs the server knows: their titles and covers (none, or refused: a server without Spotify). */
  async function loadTracks() {
    try {
      const r = await send('STREAMING TRACKS');
      if (!r.ok) return;
      S.tracks = Object.create(null);
      for (const l of r.list) { try { const t = JSON.parse(l); S.tracks[t.clip] = t; } catch (e) { /* skip */ } }
      coverRev++;
      render();
    } catch (e) { /* the next try */ }
  }
  /** The game followed changed: its line-up and start time are read again. */
  let lastGame = undefined;
  function gameChanged() {
    if (S.ovr.game === lastGame) return;
    lastGame = S.ovr.game;
    S.roster = null; S.rosterAt = 0; local.badge = 0;
    if (S.up) { loadRoster(); loadGames(); }
  }

  function setEvents(list) {
    S.events = new Map();
    for (const e of list) if (!e.removed) { S.events.set(e.id, e); if (!S.seen.has(e.id)) S.seen.set(e.id, assists(e)); }
  }
  // what the sport calls it (#454, #455)
  const periodWord = (sport, n) => sport === 'handball' ? tr('Half {n}', { n }) : sport === 'basketball' ? tr('Quarter {n}', { n }) : tr('Period {n}', { n });
  const assists = e => (e.details && Array.isArray(e.details.assists)) ? e.details.assists.length : 0;

  function applyState(st) {
    if ('network' in st) S.network = st.network;
    if ('update' in st) S.update = st.update;
    if (st.streaming) S.spotify = st.streaming.spotify || null;
    if ('outputlevel' in st) {
      const level = st.outputlevel && st.outputlevel.level;
      if (level !== S.level) louder = null;   // changed by somebody else while the connection was away (#1046)
      S.level = level;
    }
    if ('sport' in st || 'points' in st) { S.sport = st.sport || ''; S.show = shownOf(st.show); }   // the whole state: without a sport, there is none (#441)
    if (st.channels) {
      S.stated = true;
      S.channels = st.channels;
      for (const [c, d] of Object.entries(S.duck)) if (S.channels[c]) S.channels[c].duck = d;
      const now = Date.now();
      S.readAt = now;
      S.pos = {};
      for (const [c, ch] of Object.entries(S.channels)) {
        for (const [l, lane] of Object.entries(ch.layers || {})) {
          const fg = lane.foreground || lane.suspended;
          // one told of a moment before it begins (`in`) stands still until then
          if (fg) S.pos[`${c}-${l}`] = { pos: fg.position || 0, at: Math.max(now + (fg.in || 0), S.from[`${c}-${l}`] || 0), length: fg.length || 0, running: !!lane.foreground && !lane.foreground.paused };
        }
      }
    }
    if (st.transition) S.transition = st.transition;
    if ('automation' in st) S.automation = st.automation || [];
    if (st.match) applyMatch(st.match, true);
    if ('session' in st) {   // the whole state
      S.session = st.session;
      S.alerts = (st.alerts || []).map(a => ({ ...a, at: Date.now() }));
    }
    if (st.warning && st.warning !== warned) warn(st.warning); // from before this screen came; not one that was closed here
  }
  /** What the server warns of in plain words (#218) stays until it is pressed. */
  let warned = null;
  function warn(text) { const el = $('warning'); el.textContent = text; el.hidden = false; }
  $('warning').onclick = () => { warned = $('warning').textContent; $('warning').hidden = true; };

  /** Forget everything of the game followed: events, teams, score, clock, penalties, read marks, OVR's link. */
  function resetMatch() {
    S.match = {};
    S.matchAt = Date.now();
    S.ovr = {};
    S.events = new Map();
    S.seen = new Map();
    endHold();           // a 3 s undo in progress was for the old game
    local.edit = null;   // a score correction was for the old game
  }

  function applyMatch(m, full) {
    S.match = full ? { ...m } : { ...S.match, ...m };
    S.play = gameOn(S.play, S.match, full);
    if ('clock' in m) S.matchAt = Date.now();
    // OVR's link: in the match as an object, or as fields of the match.
    const o = (m.ovr && typeof m.ovr === 'object') ? m.ovr : m;
    for (const k of ['on', 'source', 'game', 'polling', 'connected', 'last_update']) if (k in o) S.ovr[k] = o[k];
    if (!('connected' in o) && typeof m.ovr === 'boolean') S.ovr.connected = m.ovr;
    if (!('last_update' in o) && 'updated' in m) S.ovr.last_update = m.updated;
    if (Array.isArray(m.events)) setEvents(m.events);
    gameChanged();
  }

  function onEvent(name, b) {
    if (name === 'SPECTRUM') return onSpectrum(b);   // 25 times a second
    b = told(b);
    if (name === 'HEALTH') return onHealth(b);
    if (!NOT_CHECKED.has(name)) checkSoon();
    if (name === 'PLAY' || name === 'RESUME') S.from[b.layer] = Date.now() + (b.in || 0);   // the lanes are read again below
    if (name === 'PLAY' || name === 'RESUME' || name === 'END') {
      // what stops it has to know of it now, and not when the lanes have been read (stoppableLanes); that reading takes this away
      const [c, l] = String(b.layer).split('-'), lane = ((S.channels[c] || {}).layers || {})[l];
      if (lane) lane.started = name !== 'END';
    }
    // what was pressed here is no longer so: the song has stopped since, or one was started or goes on. The next press counts
    if (pressed[b.layer]?.plays ? ['END', 'PAUSE', 'SUSPEND'].includes(name) : (name === 'PLAY' && !b.preview) || (name === 'RESUME' && !b.alongside)) delete pressed[b.layer];
    if (name === 'END') {   // stopped, but heard until it has faded out: its shortcut shows it as long (#266)
      if (b.fade > 0) { S.leaving[b.layer] = { clip: b.clip, until: Date.now() + b.fade }; setTimeout(render, b.fade + 20); }
      else delete S.leaving[b.layer];
    }
    if (name === 'HUSH') {   // what still fades is silent sooner than it said (#280)
      for (const l of Object.values(S.leaving)) l.until = Math.min(l.until, Date.now() + b.fade);
      setTimeout(render, b.fade + 20);
      return;
    }
    switch (name) {
      case 'TIME': {
        const p = S.pos[b.layer] || (S.pos[b.layer] = { length: 0 });
        p.pos = b.position; p.at = Date.now(); p.running = true;
        return;   // the tick draws it
      }
      case 'MATCH': {
        if (b.removed) S.events.delete(b.id);
        else {
          // A new event while the Events tab is not in view: a count on the tab.
          if (!S.events.has(b.id) && (local.tab !== 'events' || sheetMode() === 'collapsed')) local.badge++;
          if (!S.seen.has(b.id)) S.seen.set(b.id, assists(b));
          S.events.set(b.id, { ...S.events.get(b.id), ...b });
        }
        renderOvr(true);
        render();
        return;
      }
      case 'MATCHINFO': applyMatch(b, false); if (local.edit && !editing) local.edit = scoreDraft(); render(); return;
      case 'NETWORK': S.network = { wifi: b.wifi, own: b.own, venue: b.venue, address: b.address, country: b.country, new: b.new, error: b.error }; if (b.error) toast(sentence(b.error)); render(); if (other) { other.link = null; askWifi().then(() => { drawOther(); askOther(); }); } return;
      case 'PAIRED': onPaired(b); readDevices(); return;
      case 'ROLE': if (paired && b.name === paired.name) roleAgain(); readDevices(); return;
      case 'UNPAIRED': case 'KEEP': case 'ADMIN': readDevices(); return;
      case 'PASSWORD': return;
      // a large file refused at its beginning can lose the answer (#554): then this says why
      case 'OUTPUTLEVEL': if (b.level !== S.level) louder = null; S.level = b.level; render(); return;   // the news of one's own choice comes after its reply
      case 'STREAMING':
        if (b.service === 'spotify') {
          const ready = b.state === 'ready' && !(S.spotify && S.spotify.state === 'ready');
          S.spotify = b;
          if (ready && planLink && planLink.says) lookUp(planLink.url);   // it was refused for want of this login
        }
        render(); return;
      case 'UPDATE': S.update = b; if (b.state === 'refused' && notSent === 'send') notSent = ''; render(); return;
      case 'MATCHFORMATS': S.match.formats = b.formats; render(); return;
      case 'GAMETYPE': S.sport = b.sport || ''; S.show = shownOf(b.show); render(); return;
      case 'SESSION': S.session = { name: b.name, modified: b.modified }; return;
      case 'STATE': S.duck = {}; checkShut = null; applyState(b); render(); return;   // after a new game or a session loaded
      // Another game is followed: drop the old one, take the new one's whole state.
      case 'MATCHGAME': checkShut = null; resetMatch(); applyMatch(b, true); renderOvr(true); render(); return;
      case 'OVR': for (const k of ['on', 'source', 'game', 'polling', 'connected', 'last_update']) if (k in b) S.ovr[k] = b[k]; gameChanged(); render(); return;
      case 'WARNING': warn(b.message); return;
      case 'TRANSITION': S.transition = b; render(); return;   // another is armed, or other shortcuts would meet the beat (#419)
      case 'ALERT':   // new, changed or over (#414)
        S.alerts = S.alerts.filter(a => a.id !== b.id);
        if (b.over) shut.delete(b.id); else S.alerts.push({ ...b, at: Date.now() });
        drawAlerts();
        return;
      case 'AUTOMATION': S.automation = b.instances || []; return;
      case 'AUTOMATIONLOG': case 'AUTOMATIONSCRIPTS': case 'LOUDNESS': return;   // nothing of them is shown here
      case 'MEDIA': forgetCovers(b.added || []); loadClips(); loadTracks(); refresh(); return;
      case 'OUTPUT': {
        const ch = S.channels[b.channel];
        if (ch) { ch.output = { state: b.output, error: b.error }; if (Array.isArray(b.outputs)) ch.outputs = b.outputs; }
        render();
        return;
      }
      case 'MIXER': {
        const ch = S.channels[b.channel];
        if (b.property === 'DUCK' && b.layer === undefined) { S.duck[b.channel] = b.level; if (ch) ch.duck = b.level; render(); }
        else refresh();
        return;
      }
      default: refresh();   // PLAY, LOADBG, WAITING, END, SUSPEND, RESUME, PAUSE, LANE, …: read the lanes again
    }
  }

  /**
   * Many events come at once (an END, a LOADBG, a WAITING): read the state once after them. They may also never stop coming, as while a
   * controller's fader is moved (#809): then it is read READ_MS after the first of them, and one reading at a time.
   */
  function refresh() {
    const now = performance.now();
    if (unread === null) unread = now;
    clearTimeout(refreshTimer);
    refreshTimer = setTimeout(readLanes, Math.max(0, Math.min(40, unread + READ_MS - now)));
  }
  async function readLanes() {
    if (reading) return;   // what has come since is read after it
    unread = null; reading = true;
    try {
      const r = await send('INFO');
      if (r.ok && r.line) { const st = told(JSON.parse(r.line)); applyState({ channels: st.channels }); render(); }
    } catch (e) { /* reconnect reads it all */ }
    reading = false;
    if (unread !== null) refresh();
  }

  // ---------- helpers ----------
  const mmss = ms => { const s = Math.max(0, Math.round(ms / 1000)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };
  const secs = t => { if (!t) return null; const m = /^(\d+):(\d\d)$/.exec(t); return m ? +m[1] * 60 + +m[2] : null; };
  const hhmm = ms => { const d = new Date(ms); return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`; };
  const title = clip => {
    if (!clip) return '';
    if (S.tracks[clip] && S.tracks[clip].title) return S.tracks[clip].title;
    const base = clip.replace(/^spotify:.*/, tr('Spotify song')).replace(/^venue:.*/, tr('A venue\'s song')).split('/').pop().replace(/\.[a-z0-9]{2,4}$/i, '').replace(/[-_]+/g, ' ').trim();
    return base.replace(/(^|\s)(\p{Ll})/gu, (m, a, c) => a + c.toUpperCase());
  };
  const teamCode = t => (t && typeof t === 'object') ? (t.code || t.name || '') : (t || '');
  const teamName = t => (t && typeof t === 'object') ? (t.name || t.code || '') : (t || '');
  const scoreOf = m => {
    const s = m.score;
    if (Array.isArray(s)) return [s[0], s[1]];
    if (s && typeof s === 'object') return [s.home, s.away];
    return [0, 0];
  };
  const posNow = a => {
    const p = S.pos[a];
    if (!p) return 0;
    return p.pos + (p.running ? Math.max(0, Date.now() - p.at) : 0);
  };
  const lenOf = (a, clip) => S.pos[a]?.length || (clip && S.clipLen[clip]) || 0;
  function lanes() {
    const out = [];
    for (const [c, ch] of Object.entries(S.channels)) {
      for (const [l, lane] of Object.entries(ch.layers || {})) out.push({ addr: `${c}-${l}`, ch: +c, layer: +l, lane });
    }
    return out.sort((a, b) => a.ch - b.ch || b.layer - a.layer);
  }
  /** The lanes of every group but the first, the music's. */
  const effectLanes = () => { const music = (groupsOf(S.channels)[0] || {}).ch; return lanes().filter(x => x.ch !== music); };
  function laneView(x) {
    const { lane } = x;
    if (lane.foreground && !lane.foreground.paused) return { st: 'playing', clip: lane.foreground.clip, label: tr('Playing') };
    if (lane.foreground && lane.foreground.paused) return { st: 'suspended', clip: lane.foreground.clip, label: tr('Paused') };
    if (lane.suspended) return { st: 'suspended', clip: lane.suspended.clip, label: '', covered: true };   // no word: its edge (#837)
    if (lane.coming) return { st: 'coming', clip: lane.coming, label: tr('Loading …') }; // a Spotify song, until it sounds (#418)
    const next = nextUp(lane);
    if (next) return { st: 'cued', ...next };
    return { st: 'empty', clip: null, label: '' };
  }
  /** Is the song that `PLAY ch-layer` starts gone from the music folder (its 404 is not "nothing cued")? */
  const cueGone = cmd => { const [c, l] = (cmd.split(' ')[1] || '').split('-'), lane = S.channels[c]?.layers?.[l]; return !!(lane && nextUp(lane)?.gone); };
  const played = (lane, clip) => !!clip && (lane.played || []).some(h => h.clip === clip);
  let toastT;
  function toast(t) { const el = $('toast'); el.textContent = t; el.classList.add('on'); clearTimeout(toastT); toastT = setTimeout(() => el.classList.remove('on'), 2600); }

  // ---------- pictograms, cover art, team crests ----------
  const ICONS = {
    ingame: '<circle cx="9" cy="8" r="3.2"/><path d="M3.5 19c.6-3.2 2.8-5 5.5-5s4.9 1.8 5.5 5"/><circle cx="16.5" cy="9" r="2.6"/><path d="M16 14c2.4 0 4 1.5 4.5 4.3"/>',
    tracks: '<path d="M9 18V6l11-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="17.5" cy="16" r="2.5"/>',
    covers: '<rect x="3" y="4" width="8" height="7" rx="1.5"/><rect x="13" y="4" width="8" height="7" rx="1.5"/><rect x="3" y="13" width="8" height="7" rx="1.5"/><path d="M17 13.5v6M14 16.5h6"/>',
    setup: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2"/><circle cx="9" cy="17" r="2"/>',
    mic: '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21"/>',
    puck: '<ellipse cx="12" cy="9" rx="7" ry="3"/><path d="M5 9v4c0 1.7 3.1 3 7 3s7-1.3 7-3V9"/><path d="M14 4l6-1"/>',
    net: '<path d="M4 19V6h16v13M4 10h16M4 14h16M9 6v13M15 6v13"/>',
    pause: '<path d="M9 5v14M15 5v14"/>',
    whistle: '<path d="M3 10h9a5 5 0 1 1-5 5"/><circle cx="12" cy="15" r="1.4"/><path d="M8 10V7h4"/>',
    bolt: '<path d="M13 2 5 14h6l-1 8 8-12h-6l1-8Z"/>',
    burst: '<circle cx="12" cy="12" r="3.5"/><path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"/>',
    horn: '<path d="M3 10v4h3l9 5V5L6 10H3Z"/><path d="M18 9a4 4 0 0 1 0 6M20.5 6.5a8 8 0 0 1 0 11"/>',
    drum: '<ellipse cx="12" cy="9" rx="8" ry="3"/><path d="M4 9v7c0 1.7 3.6 3 8 3s8-1.3 8-3V9M6 4l5 4M18 4l-5 4"/>',
    bell: '<path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15Z"/><path d="M10 20.5a2 2 0 0 0 4 0"/>',
    loop: '<path d="M20 11a8 8 0 0 0-14.3-4.6L4 8M4 4v4h4M4 13a8 8 0 0 0 14.3 4.6L20 16M20 20v-4h-4"/>',
    trophy: '<path d="M8 4h8v5a4 4 0 0 1-8 0V4ZM8 6H5a3 3 0 0 0 3 4M16 6h3a3 3 0 0 1-3 4M12 13v4M8.5 20h7M10 17h4"/>',
    // how a shortcut plays (#822), as on the desk: by itself, and in any order
    goeson: '<path d="M4 6l8 6-8 6zM12 6l8 6-8 6z"/>',
    shuffle: '<path d="M3 7h4l10 10h4M3 17h4l3-3M14 10l3-3h4M18 4l3 3-3 3M18 14l3 3-3 3"/>',
    swap: '<path d="M4 8h14l-3-3M20 16H6l3 3"/>',
    flag: '<path d="M5 21V4M5 4h11l-2 4 2 4H5"/>',
    star: '<path d="m12 3 2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9Z"/>',
    handover: '<path d="M3 17c6 0 6-9 12-9h5M17 5l3 3-3 3M3 8c3 0 4.5 1.5 5.5 3"/>',
    beat: '<path d="M4 9v6M8 5v14M12 9v6M16 5v14M20 9v6"/>',
    'arm-cut': '<path d="M3 17h9V7h9"/>',
    'arm-crossfade': '<path d="M3 7c9 0 9 10 18 10M3 17c9 0 9-10 18-10"/>',
    'arm-beat': '<path d="M2.5 12h4l2.5-6 4 12 2.8-8 1.4 2h4.3"/>',
    clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7v5l3.5 2"/>',
    // the check before a game (#401), as on the desk: in order, look at this, wrong, not used
    'is-ok': '<path d="M5 12l5 5 9-10"/>',
    'is-warn': '<path d="M12 4L2.8 20h18.4zM12 10v5M12 17.5v.01"/>',
    'is-bad': '<circle cx="12" cy="12" r="9"/><path d="M12 7.5v5.5M12 16.3v.01"/>',
    'is-off': '<path d="M6 12h12"/>',
    again: '<path d="M19 12a7 7 0 1 1-2-5M19 4v4h-4"/>',
  };
  // The icon names a game type uses (ovcp/src/gametype.rs ICONS) that are drawn with another pictogram.
  ICONS.music = ICONS.tracks; ICONS.crowd = ICONS.ingame;
  /** A pictogram: a built-in name, or SVG path data (a lane's icon from a game type; the server lets nothing else through). */
  const svg = (k, w = 22, extra = '') => `<svg width="${w}" height="${w}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" ${extra}>${
    ICONS[k] || (/^[Mm][MmLlHhVvCcSsQqTtAaZz0-9.,+\-eE ]*$/.test(k || '') ? `<path d="${esc(k)}"/>` : ICONS.tracks)}</svg>`;
  /** A lane's pictogram and colour: the lane's own (#49), else picked by its name. */
  const lookOf = lane => { const [ic, col] = padIcon(lane.name); return [lane.icon || ic, lane.color || col]; };
  /** A pad's pictogram and colour, by the lane's name. */
  function padIcon(name) {
    const n = (name || '').toLowerCase();
    if (/horn|tuta/.test(n)) return ['horn', /air/.test(n) ? 'var(--yellow)' : 'var(--home)'];
    if (/away|borta/.test(n)) return ['net', 'var(--acc)'];
    if (/goal|mål/.test(n)) return ['puck', 'var(--home)'];
    if (/pause|break|paus/.test(n)) return ['pause', 'var(--violet)'];
    if (/penalt|utvisning/.test(n)) return ['whistle', 'var(--pink)'];
    if (/power/.test(n)) return ['bolt', 'var(--yellow)'];
    if (/crowd|sfx|publik/.test(n)) return ['burst', 'var(--coral)'];
    if (/interm|warm|värm|period/.test(n)) return ['loop', 'var(--ok)'];
    if (/drum|clap|trum/.test(n)) return ['drum', 'var(--acc)'];
    if (/cheer|chant|fans/.test(n)) return ['ingame', 'var(--coral)'];
    if (/buzz|bell|klock/.test(n)) return ['bell', 'var(--pink)'];
    if (/siren/.test(n)) return ['loop', 'var(--ok)'];
    if (/whistle|vissl/.test(n)) return ['whistle', 'var(--pink)'];
    return ['tracks', 'var(--violet)'];
  }
  // The songs' own covers (#83): a file's comes from the server (`THUMBNAIL`), asked for once when it is first shown and one
  // at a time, so that a press never waits behind pictures; a Spotify song's is an address in `STREAMING TRACKS`.
  const covers = new Map();   // file → its picture's address; '' while asked for, and when it has none
  const coverQueue = [];
  let coverBusy = false, coverRev = 0;
  function coverOf(clip) {
    if (S.tracks[clip]) return S.tracks[clip].art;
    if (!covers.has(clip) && S.up && clip in S.clipLen) { covers.set(clip, ''); coverQueue.push(clip); nextCover(); }
    return covers.get(clip);
  }
  async function nextCover() {
    if (coverBusy || !coverQueue.length) return;
    coverBusy = true;
    const clip = coverQueue.shift();
    try {
      const r = await send(`THUMBNAIL RETRIEVE ${quote(clip)}`);
      const url = r.code === 201 && await smallCover(r.line);
      if (url) { covers.set(clip, url); coverRev++; render(); }
    } catch (e) { covers.delete(clip); /* the connection went: asked for again when it is back */ }
    coverBusy = false;
    nextCover();
  }
  /** A picture in base64, made no larger than it is shown (84 px, on a sharp screen); null when it is no picture. */
  function smallCover(b64) {
    return new Promise(res => {
      const img = new Image();
      img.onerror = () => res(null);
      img.onload = () => {
        const side = Math.min(img.width, img.height), to = Math.min(side, 252), c = document.createElement('canvas');
        c.width = c.height = to;
        c.getContext('2d').drawImage(img, (img.width - side) / 2, (img.height - side) / 2, side, side, 0, 0, to, to);
        res(c.toDataURL('image/jpeg', .85));
      };
      img.src = `data:${b64.startsWith('/9j/') ? 'image/jpeg' : 'image/png'};base64,${b64}`;
    });
  }
  /** The media folder changed: those files, and the ones without a cover, are asked for again. */
  function forgetCovers(changed) {
    for (const [clip, url] of covers) if ((!url && !coverQueue.includes(clip)) || changed.includes(clip)) covers.delete(clip);
  }
  /** A song's cover: its own over a made-up one, the same every time, which shows when there is none or it does not load. */
  function art(clip) {
    const h = hash(clip), a = h % 360, b = (a + 40 + (h >> 9) % 140) % 360, x = 20 + (h >> 3) % 60, y = 15 + (h >> 6) % 50;
    return `background:${coverLayer(coverOf(clip))}radial-gradient(30px 26px at ${x}% ${y}%,hsl(${a} 90% 85%),transparent 70%),radial-gradient(60px 46px at ${100 - x}% ${100 - y / 2}%,hsl(${b} 60% 45%),transparent 70%),linear-gradient(${h % 180}deg,hsl(${a} 45% 22%),hsl(${b} 40% 10%))`;
  }
  /** A team's crest: the server has no logos, so a shield (home) or a badge (away) in a colour of its own. */
  function crest(code, away) {
    const h = hash(code) % 360, ch = esc((code || '?').charAt(0));
    const shape = away ? '<circle cx="22" cy="22" r="20"' : '<path d="M22 2 39 8v13c0 10-7.5 17-17 21C12.5 38 5 31 5 21V8Z"';
    return `<svg class="logo" viewBox="0 0 44 44">${shape} fill="hsl(${h} 50% 30%)" stroke="hsl(${h} 55% 72%)" stroke-width="2"/>
      <text x="22" y="28" text-anchor="middle" font-size="17" font-weight="700" fill="#f3f7f8" font-family="Barlow,sans-serif">${ch}</text></svg>`;
  }
  for (const b of document.querySelectorAll('#nav [data-icon]')) b.insertAdjacentHTML('afterbegin', svg(b.dataset.icon, 24));

  // ---------- drawing ----------
  // Redraws never replace what a finger may be on (#12): lists are updated in place, element by element, keyed by
  // the pad, event or line-up row they show, so a tap that spans a redraw still lands on the same element (and the
  // elements inside pads, rows and buttons take no pointer events, see style.css).
  const keyOf = el => el.dataset && (el.dataset.key || el.dataset.id || el.dataset.lu) || null;
  function syncAttrs(el, n) {
    for (const a of [...el.attributes]) if (!n.hasAttribute(a.name)) el.removeAttribute(a.name);
    for (const a of n.attributes) if (el.getAttribute(a.name) !== a.value) el.setAttribute(a.name, a.value);
  }
  function morphChildren(parent, src) {
    const keyed = new Map();
    for (const c of parent.children) { const k = keyOf(c); if (k) keyed.set(k, c); }
    let cur = parent.firstChild;
    for (const n of [...src.childNodes]) {
      const k = n.nodeType === 1 ? keyOf(n) : null;
      let el = n;
      if (k && keyed.get(k)?.tagName === n.tagName) { el = keyed.get(k); keyed.delete(k); syncAttrs(el, n); morphChildren(el, n); }
      else if (!k && cur && cur.nodeType === n.nodeType && (n.nodeType !== 1 || (cur.tagName === n.tagName && !keyOf(cur)))) {
        el = cur;
        if (n.nodeType === 1) { syncAttrs(el, n); morphChildren(el, n); } else if (el.nodeValue !== n.nodeValue) el.nodeValue = n.nodeValue;
      }
      if (el === cur) cur = cur.nextSibling; else parent.insertBefore(el, cur);
    }
    while (cur) { const next = cur.nextSibling; cur.remove(); cur = next; }
  }
  /** Set an element's content to `html`, keeping the elements that stay. */
  function morph(parent, html) {
    const t = document.createElement('template');
    t.innerHTML = html;
    morphChildren(parent, t.content);
  }

  let frame = 0;
  function render() { if (!frame) frame = requestAnimationFrame(() => { frame = 0; draw(); }); }

  function draw() {
    document.body.classList.toggle('light', local.skin === 'light');
    document.body.dataset.sport = S.sport || '';
    // not found for a while: say what to look at, and look again on a press (#148)
    const since = mmss(gone ? Date.now() - gone : 0);
    $('elsewhere').hidden = !elsewhere;
    const away = !S.up && !elsewhere && !pairing && lost > 0 && (moving !== null || refused > 2 || Date.now() - lost > AWAY_MS);
    $('away').hidden = !away;
    $('awaytxt').textContent = refused > 2 ? tr('This browser does not let {web} reach {engine} on this network. Let {engine} make its own Wi-Fi, join that here, and open {address} there.', { address: 'http://ovdj.local', ...NAMES }) : moving ? tr('{engine} moves to the Wi-Fi "{name}". Join that network here too, then look again.', { name: moving, ...NAMES }) : tr('{engine} has not been found for {time}. Is it on, and is this device on its network?', { time: since, ...NAMES });
    $('down').hidden = S.up || elsewhere || pairing || away;
    document.body.classList.toggle('offline', !S.up);
    $('down').textContent = wasUp ? tr('Offline — reconnecting… {engine} has been gone for {time}. The screen shows what it last knew.', { time: since, ...NAMES }) : tr('Connecting to {product}… The screen shows what it last knew.', NAMES);
    const conn = $('conn');
    conn.textContent = S.up ? tr('Connected') : wasUp ? tr('Offline') : tr('Connecting…');
    conn.className = 'conn' + (S.up ? ' ok' : '');
    // what the role may not do is not shown (#846); Queue changes what is on the shortcuts (#803)
    document.body.classList.toggle('limited', limited());
    $('nav-plan').hidden = !may('dj'); $('nav-songs').hidden = limited();
    if (local.view === 'plan' && !may('dj')) local.view = 'game';
    if (limited() && !$('drawer').hidden) closeDrawer();
    const setup = local.view === 'setup', queue = local.view === 'plan';
    $('play').hidden = setup || queue; $('setup').hidden = !setup; $('plan').hidden = !queue;
    if (setup) requestAnimationFrame(bannerRoom);
    $('nav-game').classList.toggle('on', local.view === 'game' && $('drawer').hidden);
    $('nav-plan').classList.toggle('on', queue && $('drawer').hidden);
    $('nav-setup').classList.toggle('on', setup && $('drawer').hidden);
    drawSound();
    const note = S.up && S.stated ? setupNote(S.channels) : null;
    $('nosetup').hidden = !note;
    // A server with channels and no pads: one button loads the standard game type (#49).
    const nsHtml = note && Object.keys(S.channels).length ? `${esc(note)}<button class="btnx" data-loadstd>${tr('Load the standard game type')}</button>` : esc(note || '');
    if (note && $('nosetup').dataset.k !== nsHtml) { $('nosetup').innerHTML = nsHtml; $('nosetup').dataset.k = nsHtml; }
    drawPads();
    drawAnn();
    drawArms();
    drawEdit();
    drawSheet();
    drawHeard();
    if (setup) drawSetup();
    if (queue) drawPlan();
    if (!$('drawer').hidden) drawDrawer();
    layout();
    tick();
    drawGuide();
    const nd = [...ND.keys()];
    for (const el of document.querySelectorAll('[data-key]')) {
      const k = el.dataset.key;
      el.classList.toggle('undelivered', nd.some(x => x === k || x.startsWith(k + '#')));
    }
  }

  // The sound outputs (#60): the lost banner offers the standby (or switches at once, as set in Setup › Look); on
  // standby a calm banner says so and, once the main output is back, offers switching back. Never back by itself.
  /** A banner over Setup never hides the page's heading: the page begins below it (#655). */
  function bannerRoom() {
    const low = Math.max(0, ...[...document.querySelectorAll('.banner:not([hidden])')].map(b => b.getBoundingClientRect().bottom));
    $('setup').style.setProperty('--banner', `${low ? Math.max(0, Math.ceil(low - $('stage').getBoundingClientRect().top)) : 0}px`);
  }
  let soundKey = '';
  const autoAt = new Map();   // "Switch at once": each mute sent, and when (not sent again for 5 s)
  function drawSound() {
    let bad = null, any = null;
    for (const [c, ch] of Object.entries(S.channels)) {
      const o = ch.output; if (!o) continue;
      any = any || o.state;
      if ((o.state === 'missing' || o.state === 'lost') && !bad) bad = { c, ...o };
    }
    const plan = standbyPlan(S.channels);
    const L = plan.lost, B = plan.standby;
    if (S.up && L && L.to && local.standby === 'auto') autoSwitch(L);
    let cls = '', html = '';
    if (L && L.to) {
      cls = 'sound';
      html = `<span>${tr(L.state === 'lost' ? 'Sound lost on {from} — switch to {to}?' : 'Sound not found: {from} — switch to {to}?', { from: esc(L.from), to: esc(L.to) })}</span><button class="btnx" data-standby="switch" data-key="standby">${tr('Switch to standby')}</button>`;
    } else if (bad) {
      cls = 'sound';
      const gone = SoundOf.gone(S.channels), names = gone.names.join(tr(' and '));
      html = `<span title="${esc(gone.why)}">${tr(gone.all ? 'No sound in the arena.' : 'Some of the sound in the arena is gone.')} ${names ? tr(gone.names.length > 1 ? 'Check the cables to {names}.' : 'Check the cable to {names}.', { names: esc(names) }) : tr('Check the cable to the speakers.')}</span>`
        + (limited() || !$('check').hidden ? '' : `<button class="btnx" data-look>${tr('Look##at it')}</button>`);
    } else if (B) {
      cls = 'standby';
      html = B.back
        ? `<span>${tr('Sound on standby: {on}. {main} is back.', { on: esc(B.on), main: esc(B.main) })}</span><button class="btnx" data-standby="back" data-key="standby-back">${tr('Switch back to {name}', { name: esc(B.main) })}</button>`
        : `<span>${tr('Sound on standby: {on}', { on: esc(B.on) })} (${esc(B.main)} ${B.mainState === 'lost' ? tr('lost') : B.mainState === 'missing' ? tr('not found') : B.mainState})</span>`;
    }
    const el = $('sound');
    el.hidden = !cls || !S.up;
    if (cls + html !== soundKey) { el.className = 'banner ' + cls; el.innerHTML = html; soundKey = cls + html; }
    const ss = $('soundstate');
    ss.textContent = bad ? (bad.state === 'lost' ? tr('Lost') : tr('Missing')) : B ? tr('Standby') : any === 'ok' ? tr('Online') : any === 'off' ? tr('Off') : '–';
    ss.className = bad ? 'bad' : B ? 'warn' : any === 'ok' ? 'ok' : 'mute';
  }
  /** "Switch at once": send each mute of the switch once (again after 5 s if it did not take). The channels'
   * OUTPUT events come one by one, so a later draw may see more of them: only the mutes not sent yet go. */
  function autoSwitch(L) {
    const now = Date.now();
    const cmds = L.cmds.filter(c => !(now - (autoAt.get(c) || 0) < 5000));
    if (!cmds.length) return;
    for (const c of cmds) autoAt.set(c, now);
    sendAll(cmds, tr('Switch to standby')).then(ok => { if (ok) toast(tr('Sound lost on {from} — switched to {to}', L)); });
  }
  /** Send the switch's commands in order (the standby is unmuted before the lost output is muted). */
  async function sendAll(cmds, what, key) {
    for (const cmd of cmds) { const r = await act(cmd, what, key); if (!r || !r.ok) return false; }
    return true;
  }
  $('sound').addEventListener('click', e => {
    if (e.target.closest('[data-look]')) return openCheck(true);
    const b = e.target.closest('[data-standby]');
    if (!b) return;
    const plan = standbyPlan(S.channels);
    const x = b.dataset.standby === 'back' ? plan.standby : plan.lost;
    if (x && x.cmds.length) sendAll(x.cmds, b.textContent, b.dataset.key);
  });

  function padHtml(x, wide, now) {
    const real = laneView(x), out = S.leaving[x.addr], name = x.lane.name || tr('Shortcut');
    const v = out && out.until > Date.now() && !x.lane.foreground ? { st: 'playing', clip: out.clip, label: tr('Playing') } : real;
    // what it goes over to (#220), and the one the song that plays goes over to: made ready, not heard yet
    const over = handOverOf(x.addr, S.channels), next = now.can && now.to === x.addr && v.st !== 'playing';
    const goes = over ? `<span class="then" title="${esc(over.says)}">${svg('handover', 16)}<i>${esc(over.name)}</i>${over.onBeat ? svg('beat', 14) : ''}</span>` : '';
    const how = howOver(S.transition, S.channels, x.addr, v.st);
    const goesBy = how ? `<span class="how" data-how="${how}" title="${how === 'beat' ? tr('Comes in on the beat') : tr('Comes in with a crossfade')}">${svg('arm-' + how, 20)}</span>` : '';
    const [ic, col] = lookOf(x.lane);
    const label = next && !v.gone ? `<span class="st nx">${tr('NEXT')}</span>` : !v.label ? '' : v.st === 'playing' || v.st === 'suspended' ? `<span class="st pl" data-left="${x.addr}" data-lbl="${v.label.toUpperCase()}" data-bare>${v.label.toUpperCase()}</span>` : `<span class="st ${v.gone ? 'gone' : ''}">${v.label.toUpperCase()}</span>`;
    const who = accountOf(v.clip, S.spotify);   // whose account plays it (#733)
    const cover = v.clip ? `<span class="cover pa ${v.st === 'cued' && played(x.lane, v.clip) ? 'played' : ''}" style="${esc(art(v.clip))}"></span>` : '';
    return `<button class="card pad ${wide ? 'wide' : ''} ${v.st}${v.covered ? ' covered' : ''}" data-play="${x.addr}" data-st="${real.st}" data-key="pad:${x.addr}" title="${esc([real.st === 'playing' ? tr('Tap to stop') : '', who && 'Spotify · ' + who].filter(Boolean).join('\n'))}">
      <span class="fill"></span><span class="ptop"><span class="ic" style="color:${col}">${svg(ic, 30)}</span>${label}${goesBy}${cover}</span>
      <b>${esc(name)}</b><span class="tr">${esc(v.clip ? title(v.clip) : tr('Nothing cued'))}</span>${goes}</button>`;
  }

  let padsKey = '';
  function drawPads() {
    const all = lanes(), over = handsOver(S.channels);
    const html = all.map((x, i) => padHtml(x, i === 0, over)).join('');
    // Drawn only when something changed, so a press in progress is not lost.
    if (html !== padsKey) { morph($('pads'), html); padsKey = html; }
    // A pad marked "not delivered" whose tap would now send something else: its state changed (the press did
    // land, its reply was lost, or another screen acted), so the mark goes.
    for (const x of all) {
      const nd = ND.get(`pad:${x.addr}`);
      const does = padCommand(laneView(x).st, x.addr);
      if (nd && nd.cmd !== does && !nd.cmd.startsWith(does + ' ')) ND.delete(`pad:${x.addr}`);
    }
  }

  /** How many pads there are in a row: 4, 3 on a tablet upright, 2 on a phone (style.css). */
  function padsAcross() { return getComputedStyle($('pads')).gridTemplateColumns.split(' ').length; }

  /** The pads' height (see padLayout). */
  function layout() {
    if (local.view !== 'game') return;
    const col = $('padcol'), n = lanes().length;
    const rows = Math.max(1, Math.ceil((n + 1) / padsAcross()));
    const root = getComputedStyle(document.documentElement), size = v => parseFloat(root.getPropertyValue(v));
    // a phone on its side has no height for the tall ones
    const L = padLayout(col.clientHeight, rows, innerWidth < 600 && innerHeight >= 500, size('--padname'), size('--padtrack'));
    const pads = $('pads');
    pads.style.gridTemplateRows = `repeat(${rows},minmax(0,1fr))`;
    pads.style.height = L.height + 'px';
    pads.classList.toggle('low', L.low);
    pads.classList.toggle('mid', L.mid);
    // Announce is never taller than the pads; the transitions and the slider sit right under it.
    $('ann').style.maxHeight = Math.max(110, Math.min(col.clientHeight, L.height)) + 'px';
  }

  /** Cut, Crossfade and On the beat (#419): the armed one is lit, the same on every screen. */
  function drawArms() {
    const says = { cut: tr('Cut'), crossfade: tr('Crossfade, 4 s'), beat: tr('On the beat, 8 beats') };
    const word = { cut: tr('Cut'), crossfade: tr('Fade'), beat: tr('Beat') };   // a phone has no tooltip (#842)
    const is = S.transition.kind || 'cut';
    const html = Object.keys(ARMS).map(k => `<button id="arm-${k}" data-arm="${k}" data-key="arm-${k}" class="${k === is ? 'armed' : ''}" aria-pressed="${k === is}" title="${says[k]}">${svg('arm-' + k, 36)}<span>${word[k]}</span></button>`).join('');
    if (drawArms.was !== html) { morph($('arms'), html); drawArms.was = html; }
    if (ND.has('arm-' + is)) ND.delete('arm-' + is);   // it did land
  }

  function drawAnn() {
    const on = anyDucked(S.channels);
    const duck = Math.min(1, ...Object.values(S.channels).map(c => c.duck ?? 1));
    const a = $('ann');
    a.classList.toggle('on', on);
    const html = svg('mic', 46, 'stroke-width="1.6"') + (on ? `<b>${tr('Announcing')}</b><span>${tr('Music at {n}%. Tap to bring it back', { n: Math.round(duck * 100) })}</span>` : `<b>${tr('Announce')}</b><span>${tr('Lowers music to {n}%', { n: local.duck })}</span>`);
    if (a.dataset.html !== html) { a.innerHTML = html; a.dataset.html = html; }
    $('duck').value = local.duck;
    $('duckpct').textContent = local.duck + '%';
  }

  /** The game's start (ms) from the day's games list, or null. */
  const gameOf = () => (S.games || []).find(x => x.id === S.ovr.game);
  const gameStart = () => { const g = gameOf(); return g ? startOf(g.time, Date.now()) : null; };

  // ---------- the alerts (#414): the soonest over first; a press closes one on this screen alone ----------
  const shut = new Set();
  function drawAlerts() {
    const now = Date.now(), el = $('alerts');
    const of = v => typeof v === 'object' && v ? v[LANG] || v.en : v;
    const all = S.alerts.map(a => ({ ...a, ms: a.left === undefined ? 0 : a.left - (now - a.at) }))
      .filter(a => !shut.has(a.id) && (a.left === undefined || a.ms > 0)).sort((a, b) => a.ms - b.ms).slice(0, 2);
    const html = all.map(a => `<button data-alert="${esc(a.id)}" aria-label="${tr('Close')}">${svg('bell')}${a.left === undefined ? '' : '<i></i>'}<span>${esc(of(a.text))}</span><u>✕</u></button>`).join('');
    el.hidden = !html;
    if (drawAlerts.was !== html) el.innerHTML = drawAlerts.was = html;   // only the time changes by the second: a press on it is not lost
    const times = el.querySelectorAll('i');
    all.filter(a => a.left !== undefined).forEach((a, i) => { times[i].textContent = mmss(Math.ceil(a.ms / 1000) * 1000); });
  }
  $('alerts').onclick = e => { const b = e.target.closest('[data-alert]'); if (b) { shut.add(b.dataset.alert); drawAlerts(); } };

  /**
   * "Am I ready?" (#401): on In-game, beside "Nothing playing" and until the game goes on, one line that opens the page. The page
   * says what the engine finds, the worst first; it changes nothing. What the desk has plugged in is checked there.
   */
  const siteName = () => SITES[siteOf(S.match, S.ovr)];
  const CHECK_NAMES = () => ({ sound: tr('Sound'), songs: tr('Songs'), spotify: tr('Spotify'), ovr: siteName(), scoreboard: tr('Scoreboard'), automations: tr('Automations'), engine: NAMES.engine });
  const checkSeen = () => !limited() && (!$('check').hidden || (local.view === 'game' && $('drawer').hidden && quiet && !(S.play && S.play.on)));
  let checkWas = '';
  function drawCheck() {
    const page = !$('check').hidden, now = beforeGame(S.check, S.up), names = CHECK_NAMES();
    if (S.up && checkOld && !checkTimer && checkSeen()) readCheck();
    const n = now.trouble.length;
    const title = !S.up ? tr('{engine} does not answer', NAMES) : n === 1 ? tr('1 thing to look at') : n ? tr('{n} things to look at', { n }) : now.is === 'ok' ? tr(S.show.score ? 'Ready for the game' : 'Ready') : tr('Checking …');
    const head = tr(S.show.score ? 'Before the game' : 'Is all in order?');
    if ($('checkhead').textContent !== head) $('checkhead').textContent = head;
    const card = $('ready'), shown = S.up && !!S.check && !checkShut && now.is !== 'wait' && quiet && !(S.play && S.play.on) && $('alerts').hidden && !setupNote(S.channels) && !(SoundOf.gone(S.channels) && !(standbyPlan(S.channels).lost || {}).to)   // the banner says it, with the same way to look; one that offers the standby has none
      && !(now.is === 'ok' && !$('sound').hidden);   // nor does "ready" lie under one
    card.hidden = !shown;
    document.body.classList.toggle('asks', shown);
    const narrow = innerWidth < 600;   // there the words have no room for more
    const key = [LANG, S.show.score, narrow, page, shown, S.up, title, S.check ? S.check.at : 0].join('|');
    if (key === checkWas) return;   // the tick comes here too
    checkWas = key;
    if (shown) {
      card.className = 'ready ' + now.is;
      $('readylook').innerHTML = `${svg('is-' + now.is, 26)}<span><b>${esc(n && !narrow && S.show.score ? tr('Before the game: {title}', { title }) : title)}</b>${n ? `<small>${esc(now.trouble.map(c => names[c.check] || c.check).join(' · '))}</small>` : ''}</span><u>${tr(n ? 'Look##at it' : 'See')}</u>`;
    }
    if (!page) return;
    const says = c => esc(c.says ? c.says.map(s => s.text).join(' ') : '–');
    const row = (c, cls) => `<li class="${cls} ${c.is}" data-check="${esc(c.check)}">${svg(CHECK_MARKS.has(c.is) ? 'is-' + c.is : 'is-off', cls === 'look' ? 24 : 20)}<div><b>${esc(names[c.check] || c.check)}</b><span>${says(c)}</span></div></li>`;
    const list = (all, cls) => all.length ? `<ul>${all.map(c => row(c, cls)).join('')}</ul>` : '';
    morph($('checkbody'), `<div class="head ${now.is}" role="status">${svg(CHECK_MARKS.has(now.is) ? 'is-' + now.is : 'loop', 28)}<div><b>${esc(title)}</b>${S.up ? S.check ? `<span>${tr('Checked at {time}.', { time: hhmm(S.check.at) })}</span>` : '' : `<span>${tr('Nothing can play until it does. This page looks again by itself.')}</span>`}</div></div>
      ${list(now.trouble, 'look')}${now.fine.length ? `<h3>${tr(S.up ? 'In order' : 'Not known until Engine answers')}</h3>` : ''}${list(now.fine, 'fine')}
      <p>${tr('The Stream Deck, the controller and the microphone belong to the desk, and are checked there.')}</p>`);
    $('checkagain').disabled = !S.up;
  }
  const CHECK_MARKS = new Set(['ok', 'warn', 'bad', 'off']);
  function openCheck(on) {
    $('check').hidden = !on;
    checkWas = '';
    if (on) { closeDrawer(); checkOld = true; }
    draw();   // now: the focus goes to what it shows
    (on ? $('checkclose') : $('ready').hidden && $('sound').querySelector('[data-look]') || $('readylook')).focus({ preventScroll: true });
  }
  $('readylook').onclick = () => openCheck(true);
  $('readyshut').onclick = () => { checkShut = troubleKeys(S.check); render(); };
  $('checkclose').onclick = () => openCheck(false);
  $('checkagain').onclick = () => { readCheck(); };
  // Esc closes what is open, and with nothing open it is Fade out, on every page (#709); not while something is written, and not while the
  // PIN or the kit's guide is shown. Who scored? takes its own.
  addEventListener('keydown', e => {
    if (e.key !== 'Escape' || e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || !$('pairview').hidden || !$('guide').hidden || !$('let').hidden) return;
    if (!$('check').hidden) openCheck(false);
    else if (!$('menu').hidden) $('menu').hidden = true;
    else if (local.edit) { local.edit = null; render(); }
    else if (hand || picked) { letGo(); picked = null; render(); }
    else if (role !== 'viewer' && !e.target.matches('input:not([type=range]):not([type=checkbox]),textarea,select') && document.body.classList.contains('heard')) $('stop').click();
  });

  let timeNow = '';   // the clock as the score shows it, for the editor
  function drawScore() {
    const m = S.match;
    const [h, a] = scoreOf(m);
    const home = teamCode(m.home) || tr('HOME'), away = teamCode(m.away) || tr('AWAY');
    // The game clock is the total time (mm:ss); shown within the period.
    let clock = m.clock || '––:––';
    const per = m.period;
    let c = secs(m.clock);
    if (c !== null) {
      // a clock that is said to run goes on here, to the end of the period (#414)
      const left = secs(m.left), more = Math.floor((Date.now() - S.matchAt) / 1000);
      if (m.running === true) c += left === null ? more : Math.min(more, left);
      const start = periodStart(per, m.format, m.span);
      clock = mmss((c - (c >= start ? start : 0)) * 1000);
    }
    timeNow = c === null ? '' : clock;
    drawTime();
    // Where it comes from, marked when OVR has not answered; and the match data's own score when it is another one.
    const feed = feedOf(m, S.ovr, 'gametime');
    const src = `<small class="src${feed.adapter !== 'off' && feed.state !== 'ok' ? ' late' : ''}">${feedText(feed)}</small>`;
    const rec = m.mismatch && m.matchdata && m.matchdata.score;
    const other = rec && S.show.score ? `<small class="rec">${tr('{site} has {score}', { site: SITES[m.matchdata.adapter] || 'OVR', score: `${rec.home}–${rec.away}` })}</small>` : '';
    const st = gameStart();
    const pre = !m.final && !per && !m.clock && st != null;
    const perTxt = m.final ? tr('Final') : per === 'OT' ? tr('Overtime') : per ? periodWord(S.sport, per) : tr('Not started');
    // Running penalties, counted down here between updates.
    const gone = m.running === false ? 0 : (Date.now() - S.matchAt) / 1000;
    const now = secs(m.clock);
    const pens = { home: [], away: [] };
    for (const p of (m.penalties || [])) {
      const end = secs(p.end);
      let left = end !== null && now !== null ? end - now : (p.minutes || 2) * 60;
      left -= gone;
      if (left <= 0) continue;
      (pens[p.side] || pens.home).push(`<span class="pen">${p.number ? '#' + esc(p.number) : tr('Bench')} · ${mmss(left * 1000)}</span>`);
    }
    // A power play and a puck drop are ice hockey's: by the site the game is on, whatever gives its time (#649); by the sport when no
    // site feeds anything.
    const followed = [feed, feedOf(m, S.ovr, 'matchdata')].some(f => f.adapter in SITES);
    const hockey = followed ? siteOf(m, S.ovr) === 'ovr' : !['handball', 'basketball'].includes(S.sport);
    const pp = side => (hockey && pens[side].length < pens[side === 'home' ? 'away' : 'home'].length) ? `<span class="pen pp">${tr('POWER PLAY')}</span>` : '';
    const clk = pre ? `<small>${hockey ? tr('Puck drop') : tr('Start')}</small><span class="pre">${hhmm(st)}</span>${other}` : `<small>${perTxt}<i> · </i>${src}</small><span>${esc(clock)}</span>${other}`;
    const { score, clock: timed } = S.show;
    $('score').classList.toggle('none', !score && !timed);
    const html = !score ? timed ? `<div class="clk">${clk}</div>` : '' : `<div class="side2 l">${pp('home')}${pens.home.join('')}</div>
      <span class="t">${esc(home)}</span>${crest(home, false)}<span class="n">${h ?? 0}</span>
      <div class="clk">${timed ? clk : `<span>–</span>${other}`}</div>
      <span class="n">${a ?? 0}</span>${crest(away, true)}<span class="t">${esc(away)}</span>
      <div class="side2">${pens.away.join('')}${pp('away')}</div>`;
    if (html !== lastScore) { morph($('score'), html); lastScore = html; }   // only when it changed, so a tap is not lost
    const d = new Date();
    $('today').textContent = LANG === 'en' ? `${d.toLocaleDateString('en-US', { weekday: 'short' })} ${d.toLocaleDateString('en-US', { month: 'short', day: 'numeric' })}, ${hhmm(d)}`
      : `${d.toLocaleDateString(LANG, { weekday: 'short', day: 'numeric', month: 'short' })}, ${hhmm(d)}`;
  }
  let lastScore = '';

  // ---------- what the arena hears (#844): the landscape behind the song, and the round level meter (sound.js) ----------
  // Engine is asked for it only while it is seen. Spotify's sound is never measured (SP-15): the words stand there instead.
  const scape = new SoundOf.Landscape(), meter = new SoundOf.Meter(), still = matchMedia('(prefers-reduced-motion:reduce)');
  let hearing = false;      // SPECTRUM is asked for, on this connection
  let soundFrame = 0, steppedAt = 0, meterAt = 0, ofSpotify = false, picture = null, pictureOf = '', stepped = 0;
  const soundShown = () => local.landscape ? local.landscape === 'on' : innerWidth >= 740 && innerHeight >= 500;   // an iPad mini upright has 744; not a phone on its side
  const musicChannel = () => { const g = groupsOf(S.channels)[0]; return g ? g.ch : 1; };
  function drawHeard() {
    const on = soundShown(), seen = on && S.up && local.view === 'game' && sheetMode() !== 'max' && !document.hidden;
    document.body.classList.toggle('scape', on && !still.matches);
    document.body.classList.toggle('still', on && still.matches);
    $('unmeasured').hidden = !on || !ofSpotify;
    $('loud').hidden = !on; $('landscape').hidden = !on || still.matches;
    for (const b of $('soundset').children) b.classList.toggle('on', (b.dataset.sound === 'on') === on);
    if (S.up && seen !== hearing) {
      hearing = seen;
      send(seen ? 'SUBSCRIBE SPECTRUM' : 'UNSUBSCRIBE SPECTRUM').catch(() => {});
      if (!seen) { scape.clear(); meter.clear(); stepped++; }
    }
    if (on) paintSound();
  }
  function onSpectrum(b) {
    if (!hearing) return;
    scape.hear(b.channel, b.bands);
    if (b.channel === musicChannel() && !ofSpotify) meter.hear(b.lufs, b.peak, performance.now());
    if (!soundFrame) { steppedAt = performance.now(); soundFrame = requestAnimationFrame(soundStep); }
  }
  function soundStep(t) {
    soundFrame = 0;
    const steps = Math.min(3, Math.floor((t - steppedAt + 4) / SoundOf.EVERY));
    if (steps > 0) {
      steppedAt = Math.max(steppedAt + steps * SoundOf.EVERY, t - SoundOf.EVERY);
      for (let i = 0; i < steps; i++) scape.step();
      stepped++;
      meter.tick(performance.now());
      paintSound();
    }
    if (scape.moving || meter.moving) soundFrame = requestAnimationFrame(soundStep);
  }
  /** A canvas as large as it is shown, in the device's own pixels (2 to a point at the most). */
  function fitted(el) {
    const scale = Math.min(2, devicePixelRatio || 1), w = Math.round(el.clientWidth * scale), h = Math.round(el.clientHeight * scale);
    if (el.width !== w || el.height !== h) { el.width = w; el.height = h; }
    return w && h ? scale : 0;
  }
  function paintSound() {
    const light = local.skin === 'light', land = $('landscape'), ring = $('meter');
    if (!land.hidden) {
      land.classList.toggle('flat', !scape.moving);
      const scale = fitted(land);
      const now = [stepped, land.width, land.height, light].join();
      if (scale && now !== pictureOf) {
        pictureOf = now;
        const g = land.getContext('2d');
        if (!picture || picture.width !== land.width || picture.height !== land.height) picture = g.createImageData(land.width, land.height);
        scape.picture(picture.data, land.width, land.height, scale, light);
        g.putImageData(picture, 0, 0);
      }
    }
    // with reduced motion the meter says how loud it is twice a second
    if (still.matches && meter.moving && performance.now() - meterAt < 500) return;
    meterAt = performance.now();
    const scale = fitted(ring);
    if (!scale) return;
    const g = ring.getContext('2d'), aim = (S.channels[musicChannel()] || {}).loudness;
    g.setTransform(scale, 0, 0, scale, 0, 0);
    meter.draw(g, ring.clientWidth, light, typeof aim === 'number' ? tr('aim {n}', { n: String(Math.round(aim)).replace('-', '−') }) : '');
  }
  function spotifyPlays(is) {
    if (is === ofSpotify) return;
    ofSpotify = is;
    document.body.classList.toggle('unmeasured', is);
    $('loud').title = is ? $('unmeasured').textContent : '';
    if (is) meter.clear();
    drawHeard();
  }
  // a finger sees no tooltip
  $('loud').onclick = () => { if (ofSpotify) toast($('unmeasured').textContent); };
  $('soundset').addEventListener('click', e => {
    const b = e.target.closest('[data-sound]');
    if (!b) return;
    local.landscape = b.dataset.sound; localStorage.setItem('rinkdj.landscape', local.landscape); render();
  });
  document.addEventListener('visibilitychange', drawHeard);   // at once: a hidden page gets no frame to draw in
  still.addEventListener('change', render);
  new ResizeObserver(() => { if (!$('loud').hidden) paintSound(); }).observe($('np'));
  if (document.fonts) document.fonts.ready.then(render);   // the number is drawn in Barlow once it is there

  /** Now playing: the top lane with a song playing or paused. Drawn in place. */
  let waveKey = '', coverKey = '';
  function drawNow() {
    const all = lanes();
    const top = all.find(x => x.lane.foreground && !x.lane.foreground.paused) || all.find(x => x.lane.foreground);
    const wave = $('wave');
    drawBar(all);
    spotifyPlays(!!top && top.lane.foreground.clip.startsWith('spotify:'));
    const n = Math.max(20, Math.floor(wave.clientWidth / 13));
    const clip = top ? top.lane.foreground.clip : '';
    if (coverKey !== clip + coverRev) { coverKey = clip + coverRev; $('npcover').setAttribute('style', clip ? art(clip) : ''); }
    if (waveKey !== clip + n) {
      waveKey = clip + n;
      wave.innerHTML = waveBars(clip || 'idle', n).map(h => `<i style="height:${h}%"></i>`).join('') + '<span class="ph"></span>';
    }
    wave.classList.toggle('idle', !top);
    $('npcover').className = 'cover' + (top ? '' : ' idle');
    const ph = wave.querySelector('.ph');
    if (!top) {
      $('nptitle').className = 'idle'; $('nptitle').textContent = tr('Nothing playing');
      $('nplane').textContent = ''; $('nptm').textContent = '';
      ph.hidden = true;
      for (const i of wave.querySelectorAll('i.p')) i.classList.remove('p');
      return;
    }
    const fg = top.lane.foreground;
    const pos = posNow(top.addr), len = fg.length || lenOf(top.addr, fg.clip);
    const f = len ? Math.min(1, pos / len) : 0;
    $('nptitle').className = '';
    $('nptitle').textContent = title(fg.clip);
    // a long name gives way to the song and its time, and never takes Paused with it (#893)
    const name = document.createElement('span'); name.textContent = top.lane.name || '';
    $('nplane').replaceChildren(name, fg.paused ? ` · ${tr('Paused')}` : '');
    $('nptm').textContent = `${mmss(pos)} / ${mmss(len)}`;
    const bars = wave.querySelectorAll('i');
    bars.forEach((b, i) => b.classList.toggle('p', (i + 0.5) / bars.length < f));
    ph.hidden = false; ph.style.left = `calc(${f * 100}% - 1px)`;
  }

  /**
   * The bar at the bottom of every page (#419): what the arena hears, the time left, and Pause or Resume, Fade out and Stop
   * now. There for as long as anything is heard or on its way, a fade and a paused song too: nothing else on this screen stops
   * it all. Its place is kept free, so nothing moves when it comes. Pause is never a toggle: the button sends what it says, so
   * two screens pressing at once agree. Drawn in place, so a press is not lost.
   */
  let quiet = true;   // nothing is heard in the arena
  let barCover = '';
  function drawBar(all) {
    const now = Date.now(), sounding = all.filter(x => x.lane.foreground && !x.lane.foreground.preview);
    const top = sounding.find(x => !x.lane.foreground.paused) || sounding[0];
    const fades = all.find(x => S.leaving[x.addr] && S.leaving[x.addr].until > now);
    const coming = all.find(x => !x.lane.foreground && (x.lane.suspended || x.lane.coming || x.lane.started || 'delay' in x.lane));
    const x = top || coming || fades;
    const fg = top && top.lane.foreground, resumes = !!(fg && fg.paused);
    const pause = fg ? `${resumes ? 'RESUME' : 'PAUSE'} ${top.addr}` : '';
    // a mark goes when its press did arrive, though the reply was lost; a stop that did not stays to be pressed again (#880)
    for (const [k, nd] of ND) {
      const addr = /^stop(?:now)?#(.+)/.exec(k)?.[1];
      if (addr ? stopShown(nd.shows, all.find(x => x.addr === addr)?.lane) : k === 'pause' && nd.cmd !== pause) ND.delete(k);
    }
    const marked = [...ND.keys()].some(k => /^(pause|stop|stopnow)(#|$)/.test(k));
    const over = local.view !== 'game' || !$('drawer').hidden;
    document.body.classList.toggle('over', over);
    document.body.classList.toggle('looks', role === 'viewer');
    $('now').classList.toggle('quiet', !x && !marked);
    quiet = !x;
    document.body.classList.toggle('heard', !!x || marked);
    drawCheck();
    const clip = !x ? '' : fg ? fg.clip : x === fades ? S.leaving[x.addr].clip : laneView(x).clip || '';
    if (barCover !== clip + coverRev) { barCover = clip + coverRev; $('nowcover').setAttribute('style', clip ? art(clip) : ''); }
    const text = (id, t) => { if ($(id).textContent !== t) $(id).textContent = t; };
    text('nowtitle', title(clip));
    text('nowlane', x ? x.lane.name || '' : '');
    $('nowlane').style.color = x ? lookOf(x.lane)[1] : '';
    const pos = fg ? posNow(top.addr) : 0, len = fg ? fg.length || lenOf(top.addr, clip) : 0;
    text('nowleft', len ? tr('{time} left', { time: mmss(len - pos) }) : x && x === fades ? tr('Fades out') : '');
    $('nowrun').style.width = len ? Math.min(100, pos / len * 100) + '%' : '0';
    const pz = $('pz');
    pz.disabled = !fg;
    if (fg) pz.dataset.cmd = pause;
    const html = `<svg viewBox="0 0 24 24"><path d="${resumes ? 'M7 4l13 8-13 8z' : 'M6 4h4v16H6zM14 4h4v16h-4z'}"/></svg><b>${resumes ? tr('Resume') : tr('Pause')}</b>`;
    if (pz.dataset.html !== html) { pz.innerHTML = html; pz.dataset.html = html; }
  }

  // ---------- the score by hand (always; while OVR feeds it, until its next report, #191) ----------
  let editing = 0;   // corrections sent and not answered yet
  let periodSent = false, periodAt = 0;
  const scoreDraft = () => { const [h, a] = scoreOf(S.match); return { home: h ?? 0, away: a ?? 0 }; };
  function drawEdit() {
    const el = $('scoreedit'), { score, clock: timed } = S.show;
    if (!score && !timed) local.edit = null;   // nothing is left to set (#920)
    el.hidden = !local.edit;
    if (!local.edit) { timeDraft = null; timeWrong = false; return; }
    const from = feedOf(S.match, S.ovr, 'gametime').adapter, byOvr = !!SITES[from];
    const m = S.match, row = side => `<div class="er"><span>${esc(teamCode(m[side]) || tr(side.toUpperCase()))}</span>
      <button class="pm" data-edit="${side}:-1" data-key="score:${side}:-">−</button><b>${local.edit[side]}</b><button class="pm" data-edit="${side}:1" data-key="score:${side}:+">+</button></div>`;
    const most = periodLength(m.period, m.format, m.span), len = most === null ? '' : `${Math.floor(most / 60)}:${String(most % 60).padStart(2, '0')}`;
    const nextText = nextPeriodText(m.period, m.format, S.sport), next = nextText ? `<button class="btn next" data-id="period" data-edit="period">${nextText}</button>` : '';
    const time = `<div class="et" data-id="settime"><input id="clocktime" data-id="clocktime" inputmode="numeric" autocomplete="off" maxlength="5" placeholder="${tr('mm:ss')}" aria-label="${tr('The clock')}"><button class="btn" data-edit="settime">${tr('Set the clock')}</button></div>`
      + (timeWrong ? `<p class="bad" data-id="wrong">${len ? tr('Write minutes and seconds within the period: 0:00 to {time}.', { time: len }) : tr('Write minutes and seconds, like 2:30.')}</p>` : '')
      + (from === 'gpio' ? `<p data-id="board">${tr('The scoreboard starts and stops the clock. A time set here goes on from there.')}</p>` : '');
    // in place: what is being written stays
    morph(el, `${byOvr ? `<p>${tr('The score and the clock come from {site}: a change here holds until its next report.', { site: SITES[from] })}<br><button class="btn" data-edit="byhand">${tr('Keep it by hand')}</button></p>` : ''}${score ? row('home') + row('away') : ''}${timed ? next + time : ''}${byOvr || !timed ? '' : `<button class="btn" data-edit="clock">${tr(m.running ? 'Stop the clock' : 'Start the clock')}</button>`}<button class="btn" data-edit="close">${tr('Done')}</button>`);
    drawTime();
  }

  // The time in the editor goes with the clock, until somebody writes in it: that stays until it is set or the editor closed.
  let timeDraft = null, timeWrong = false;
  function drawTime() {
    const t = $('clocktime');
    if (!t) return;
    if (timeDraft === null && document.activeElement !== t) t.value = timeNow;
  }
  async function setClock() {
    const cmd = clockCommand($('clocktime').value, S.match.period, S.match.format, S.match.span);
    timeWrong = !cmd;
    if (cmd) { timeDraft = null; $('clocktime').blur(); }
    render();
    if (cmd) await act(cmd, tr('The clock'));
  }

  // ---------- New game: two presses ----------
  const ARM_MS = 4000;
  function drawNewGame() {
    const b = $('newgame'), armed = Date.now() - local.armed < ARM_MS;
    b.classList.toggle('armed', armed);
    const html = armed ? `${tr('Press again')}<small>${tr('New game: 0–0')}</small>` : tr('New game');
    if (b.innerHTML !== html) b.innerHTML = html;
  }

  /** What changes by the second: clocks, progress, "updated N s ago". */
  function tick() {
    drawScore();
    drawNow();
    drawAlerts();
    drawNewGame();
    drawLaneTime();
    for (const el of document.querySelectorAll('[data-left]')) {
      const a = el.dataset.left;
      const p = S.pos[a], pos = posNow(a), len = p ? p.length : 0;
      const pad = el.closest('.pad'), fill = pad && pad.querySelector('.fill');
      const st = el.dataset.lbl || 'PLAYING';
      el.textContent = len && !('bare' in el.dataset) ? `${st} · ${mmss(len - pos)}` : st; // a pad says no time (#163)
      if (fill && pad.classList.contains('playing') && len) fill.style.width = Math.min(100, pos / len * 100) + '%';
    }
    drawSheetHead();
  }

  // ---------- the Game sheet ----------
  /** Is the Game sheet shown: every screen follows the server, which has the match data from a site or not (#40, #191, #467). */
  const sheetOn = () => S.show.score && !!SITES[feedOf(S.match, S.ovr, 'matchdata').adapter];
  const SHEET_LEAST = 170, PADS_LEAST = 112;   // two rows of low shortcuts, and that there is more below them
  const sheetMax = () => Math.max(SHEET_LEAST, $('stage').clientHeight - 230);
  let room = null, sheetOver = false, sheetIs = '';
  /**
   * The most the sheet can have, so that the shortcuts, Announce and the transitions are whole above it (#987). Not on a phone held upright.
   * An announcement never changes it: Announce stays under the finger that is to end it.
   */
  function sheetMost() {
    if (innerWidth < 600) return sheetMax();
    const at = `${innerWidth} ${innerHeight}`;
    if (room && room.at === at && anyDucked(S.channels)) return room.most;
    const css = getComputedStyle($('play')), gap = parseFloat(css.rowGap), under = css.gridTemplateColumns.split(' ').length === 1;
    // The contents of the part with Announce: it is squeezed while the sheet has an older height. Announce as low as beside two rows of
    // shortcuts: it may be as high as they are (`layout`), and they get what the sheet leaves
    const most = $('stage').clientHeight - $('now').offsetHeight - parseFloat(css.paddingTop) - parseFloat(css.paddingBottom) - $('np').offsetHeight - gap
      - (under ? $('side').scrollHeight - Math.max(0, $('ann').offsetHeight - PADS_LEAST) + gap : 0) - PADS_LEAST;
    room = { at, most };
    return most;
  }
  const sheetHeight = () => Math.max(SHEET_LEAST, Math.min(sheetMost(), sheetMax(), local.sheet.h || sheetDefaultHeight(innerHeight)));
  /**
   * How the sheet is shown. Open, in a window too low for it beside the shortcuts, it is folded, or over the page when it was opened there
   * (`sheetOver`): what was chosen is kept for a higher window. Behind another page nothing has a size: it is as it was there (#1014).
   */
  function sheetMode() {
    if (local.view !== 'game') return sheetIs || local.sheet.mode;
    if (local.sheet.mode !== 'open' || innerWidth < 600 || innerHeight >= 500 && sheetMost() >= SHEET_LEAST) { sheetOver = false; return sheetIs = local.sheet.mode; }
    return sheetIs = sheetOver ? 'max' : 'collapsed';
  }
  function openSheet() { local.sheet.mode = 'open'; sheetOver = true; sheetMode(); }   // over the page only where there is no room now
  function drawSheet() {
    const dock = $('dock');
    const show = sheetOn() && local.view === 'game';
    dock.hidden = !show;
    if (!show) return;
    const mode = sheetMode();
    dock.className = 'dock ' + mode;
    dock.style.height = mode === 'open' ? sheetHeight() + 'px' : '';
    for (const b of dock.querySelectorAll('.wb')) b.classList.toggle('on', b.dataset.size === mode);
    const tab = mode === 'collapsed' ? null : local.tab;
    if (tab === 'events') local.badge = 0;
    for (const t of dock.querySelectorAll('.tab')) t.classList.toggle('on', t.dataset.tab === tab);
    $('tabhome').textContent = teamCode(S.match.home);
    $('tabaway').textContent = teamCode(S.match.away);
    const b = $('badge'); b.hidden = !local.badge; b.textContent = local.badge;
    const st = gameStart(), now = Date.now();
    for (const side of ['home', 'away']) {
      const t = dock.querySelector(`.tab[data-tab="${side}"] .dot`);
      t.hidden = lineupState(S.roster && S.roster[side], st, now) === 'ready' || !!S.match.period;
    }
    $('pane-events').hidden = tab !== 'events';
    if (tab === 'events') renderOvr(false);
    $('pane-lu').hidden = !tab || tab === 'events';
    if (tab && tab !== 'events') drawLineup(tab);
  }

  function drawSheetHead() {
    const o = S.ovr, el = $('sheetlive');
    if (!el || $('dock').hidden) return;
    $('sheetsite').textContent = siteName();
    let cls = 'live', txt;
    const st = gameStart(), now = Date.now();
    const pending = !S.match.period && !S.match.final && ['home', 'away'].some(s => lineupState(S.roster && S.roster[s], st, now) !== 'ready');
    const feed = feedOf(S.match, o, 'matchdata');
    let updated = '';
    if (o.last_update) {
      const ago = Math.max(0, Math.round((now - new Date(o.last_update.replace(' ', 'T'))) / 1000));
      if (!isNaN(ago)) updated = ' · ' + tr('updated {time} ago', { time: ago < 120 ? ago + ' s' : Math.round(ago / 60) + ' min' });
    }
    if (!o.game) { cls = 'live wait'; txt = tr('No game chosen'); }
    else if (feed.state === 'stale') { cls = 'live wait'; txt = feedText(feed) + updated; }
    else if (feed.state !== 'ok') { cls = 'live wait'; txt = feedText(feed); }
    else if (pending) { cls = 'live wait'; txt = tr('Live · line-ups pending'); }
    else {
      txt = tr('Live') + updated;
    }
    el.className = cls; el.textContent = txt;
    const unread = [...S.events.values()].filter(e => !e.read).length;
    $('unread').textContent = tr('{n} not read', { n: unread });
  }

  const TYPES = { goal: tr('GOAL'), penalty: tr('PENALTY'), timeout: tr('TIMEOUT'), foul: tr('FOUL'), gk_in: tr('GK IN'), gk_out: tr('GK OUT'), other: tr('OTHER') };
  const player = p => p ? `#${esc(p.number)} ${esc([p.first, p.last].filter(Boolean).join(' '))}` : '';

  function rowHtml(e, next) {
    const d = e.details || {};
    let who = '';
    if (e.type === 'goal') {
      who = player(d.scorer);
      if (d.assists && d.assists.length) who += ` <em>${tr('ass')} ${d.assists.map(player).join(', ')}</em>`;
      if (d.situation && d.situation !== 'EQ' && d.situation !== '2P') who += `<span class="tag">${esc(d.situation)}</span>`;
    } else if (e.type === 'penalty') {
      who = (d.player ? player(d.player) : tr('Team penalty')) + ` <em>${esc([d.penalty || (d.minutes ? d.minutes + ' min' : ''), d.reason].filter(Boolean).join(', '))}</em>`;
    } else if (e.type === 'foul') who = `${player(d.player)} <em>${esc(d.reason || '')}</em>`;
    else if (d.player) who = player(d.player);
    else if (e.type === 'other' && d.text) who = `<em>${esc(d.text)}</em>`;
    if (e.changed) {
      const added = e.type === 'goal' && assists(e) > (S.seen.get(e.id) ?? assists(e));
      who += `<span class="tag ch">${added ? tr('ASSIST ADDED') : tr('CHANGED')}</span>`;
    }
    // a two-pointer is the plain basket: it has no mark
    const type = e.type === 'goal' && (S.sport === 'basketball' || ['2P', '3P', 'FT'].includes(d.situation)) ? tr('BASKET') : TYPES[e.type] || esc(String(e.type).toUpperCase());
    const cls = ['row', e.read ? 'read' : '', next ? 'next' : ''].join(' ');
    return `<div class="${cls}" data-id="${esc(e.id)}"><span>${esc(e.clock || '')}</span><span class="ty">${type}</span><span>${esc(e.team || '')}</span><span class="who">${who}</span></div>`;
  }

  let lastCount = 0, rowsKey = '';
  function renderOvr(scroll) {
    const rows = $('rows');
    const list = [...S.events.values()];
    const atBottom = rows.scrollTop + rows.clientHeight >= rows.scrollHeight - 8;
    const first = list.find(e => !e.read);
    const html = list.length ? list.map(e => rowHtml(e, e === first)).join('')
      : `<div class="empty-rows">${S.ovr.game ? tr('No events yet.') : tr('Pick a game in Setup › Game time and match data to follow its events.')}</div>`;
    if (html !== rowsKey) { morph(rows, html); rowsKey = html; }
    if ((scroll && atBottom) || list.length !== lastCount) rows.scrollTop = rows.scrollHeight;
    lastCount = list.length;
    drawSheetHead();
  }

  // Line-up read marks are this screen's own (the server marks events only), kept per game by number, never by name.
  const luKey = () => `rinkdj.lu.${S.ovr.game || ''}`;
  let luRead = new Set(), luGame = null;
  function luMarks() {
    if (luGame !== (S.ovr.game || null)) {
      luGame = S.ovr.game || null;
      try { luRead = new Set(JSON.parse(localStorage.getItem(luKey()) || '[]')); } catch (e) { luRead = new Set(); }
    }
    return luRead;
  }
  function luMark(key, read) {
    const m = luMarks();
    if (read) m.add(key); else m.delete(key);
    localStorage.setItem(luKey(), JSON.stringify([...m]));
    render();
  }

  function luGroups(tab) {
    if (tab === 'officials') {
      const r = S.roster || {}, out = [];
      if ((r.referees || []).length) out.push({ label: tr('REFEREES'), rows: r.referees.map((n, i) => ({ key: `r${i}`, number: null, name: personName(n), pos: tr('Referee') })) });
      if ((r.linesmen || []).length) out.push({ label: tr('LINESMEN'), rows: r.linesmen.map((n, i) => ({ key: `l${i}`, number: null, name: personName(n), pos: tr('Linesman') })) });
      return out;
    }
    return readoutOrder(S.roster && S.roster[tab]);
  }

  let luKeyHtml = '';
  function drawLineup(tab) {
    const pane = $('pane-lu'), st = gameStart(), now = Date.now();
    const groups = luGroups(tab), marks = luMarks();
    const site = siteName(), hockey = site === 'OVR';
    const checked = S.rosterAt ? tr('Line-up from {site} · checked {time}', { site, time: hhmm(S.rosterAt) }) : tr('Line-up from {site}', { site });
    const drop = st != null ? tr(hockey ? 'Puck drop {time}' : 'Start {time}', { time: hhmm(st) }) : '';
    let html;
    if (!groups.length) {
      const team = tab === 'officials' ? null : S.roster && S.roster[tab];
      const state = tab === 'officials' ? 'pending' : lineupState(team, st, now);
      const code = teamCode(S.match[tab]), name = teamName(S.match[tab]) || (tab === 'home' ? tr('The home team') : tr('The away team'));
      if (state === 'missing') {
        const mins = Math.ceil((st - now) / 60000);
        html = `<div class="msg miss"><b><span class="k">${esc(code)}</span>${tr('Line-up still missing')}${mins > 0 ? ' · ' + tr('{n} min to start', { n: mins }) : ''}</b>
          <p>${tr(/s$/i.test(name) ? '{team} have not published the line-up in {site} yet.' : '{team} has not published the line-up in {site} yet.', { team: esc(name), site })} ${hockey ? tr('Both coaches sign it before puck drop; it shows here as soon as OVR has it.') : tr('It shows here as soon as {site} has it.', { site })}</p></div>`;
      } else {
        html = `<div class="msg"><b>${tr('Line-up not published yet')}${st != null ? ' · ' + tr('game starts {time}', { time: hhmm(st) }) : ''}</b>
          <p>${tab === 'officials' ? hockey ? tr('The referees and linesmen show here when OVR has them.') : tr('The referees show here when {site} has them.', { site }) : tr('The players and coaches show here when {site} has them.', { site })}</p></div>`;
      }
      html += `<div class="foot2"><span>${checked}</span><span>${drop}</span></div>`;
    } else {
      const all = groups.flatMap(g => g.rows);
      const next = all.find(r => !marks.has(`${tab}:${r.key}`));
      const rowsOf = g => `<div class="grp">${esc(g.label)}</div>` + g.rows.map(r => {
        const k = `${tab}:${r.key}`;
        return `<div class="row lrow ${marks.has(k) ? 'read' : ''} ${r === next ? 'next' : ''}" data-lu="${esc(k)}"><span>${r.number != null ? '#' + esc(r.number) : ''}</span><span class="nm">${esc(r.name)}</span><span class="pos">${esc(r.pos)}</span></div>`;
      }).join('');
      // Maximized: two columns, split where the rows are about even.
      let cols = [groups];
      if (sheetMode() === 'max' && groups.length > 1) {
        let best = 1, half = (all.length + groups.length) / 2, acc = 0, diff = Infinity;
        for (let i = 0; i < groups.length - 1; i++) { acc += groups[i].rows.length + 1; if (Math.abs(acc - half) < diff) { diff = Math.abs(acc - half); best = i + 1; } }
        cols = [groups.slice(0, best), groups.slice(best)];
      }
      const unread = all.filter(r => !marks.has(`${tab}:${r.key}`)).length;
      html = `<div class="lu" style="--cols:${cols.length}">${cols.map(c => `<div class="col">${c.map(rowsOf).join('')}</div>`).join('')}</div>
        <div class="foot2"><span>${tr('Click a row when it has been read out · hold 3 s to undo.')}</span><span>${tr('{n} not read', { n: unread })}</span></div>`;
    }
    if (html !== luKeyHtml) {
      const lu = pane.querySelector('.lu'), top = lu ? lu.scrollTop : 0;
      morph(pane, html); luKeyHtml = html;
      const lu2 = pane.querySelector('.lu'); if (lu2) lu2.scrollTop = top;
    }
  }

  // ---------- presses ----------
  document.addEventListener('click', e => {
    const pad = e.target.closest('[data-play]');
    if (who && !e.target.closest('#who')) {
      const again = pad && pad.dataset.play === who.addr;
      if (again) { scorer(-1); return; }
      if (!e.target.closest('#ann, #duck, .slider, .arms')) dropWho();   // something else is wanted; to talk meanwhile is not
    }
    if (pad) {
      if (tappedTwice(pressed[pad.dataset.play], performance.now(), pad.dataset.st) || askWho(pad)) return;
      act(padCommand(pad.dataset.st, pad.dataset.play), `${pad.querySelector('b').textContent}`, pad.dataset.key).then(r => { if (r && !r.ok) flash(pad); });
      return;
    }
    if (local.edit && !e.target.closest('#scoreedit, #score')) { local.edit = null; render(); }
  });
  // Who scored? (#688), as on the desk: a press on a number, or the number typed, is that player's song; nobody in time, Enter, or a
  // second press of the shortcut is the team's. It lies over the shortcuts, and Announce, the bar and the stops stay free.
  let who = null, whoTimer = null;
  function askWho(pad) {
    const addr = pad.dataset.play, ask = role !== 'viewer' && ['cued', 'empty'].includes(pad.dataset.st) && whoScored(S.automation, S.match, S.ovr, addr);
    if (!ask) return false;
    who = { ...ask, addr, at: performance.now(), name: pad.querySelector('b').textContent, key: pad.dataset.key, typed: '', number: -1 };
    const line = (S.roster && S.roster[who.side] && S.roster[who.side].players) || [];
    const says = p => { const n = line.find(x => x.number === p.number); return (n && [n.first, n.last].filter(Boolean).join(' ')) || title(p.clip); };
    $('whohead').textContent = tr('{name}: who scored?', who);
    $('whoall').innerHTML = who.players.map(p => `<button data-who="${p.number}"><b>${p.number}</b><span>${esc(says(p))}</span></button>`).join('');
    $('who').hidden = false;
    placeWho();
    runWho(who.wait);
    return true;
  }
  /** In the middle of the shortcuts, and no larger than they are. */
  function placeWho() {
    if (!who) return;
    const r = $('padcol').getBoundingClientRect(), a = $('ann').getBoundingClientRect(), el = $('who');
    const right = a.left >= r.left + r.width / 2 && a.top < r.top + r.height / 2 ? Math.min(r.right, a.left - 8) : r.right;   // Announce is beside them
    const foot = innerHeight - $('now').offsetHeight - 8, bottom = Math.max(r.top + 200, Math.min(r.bottom, foot, a.left < right && a.top > r.top + 200 ? a.top - 8 : foot));
    Object.assign(el.style, { left: `${(r.left + right) / 2}px`, top: `${(r.top + bottom) / 2}px`, maxWidth: `${right - r.left}px`, maxHeight: `${bottom - r.top}px` });
  }
  addEventListener('resize', placeWho);
  function runWho(ms) {
    clearTimeout(whoTimer);
    whoTimer = setTimeout(() => scorer(who.number), ms);
    const bar = $('wholeft');
    bar.style.animation = 'none'; void bar.offsetWidth; bar.style.animation = `wholeft ${ms}ms linear forwards`;
  }
  function dropWho() { clearTimeout(whoTimer); who = null; $('who').hidden = true; }
  async function scorer(number) {
    const w = who, p = w && w.players.find(x => x.number === number);
    if (!w) return;
    dropWho();
    const [c, l] = w.addr.split('-'), lane = S.channels[c]?.layers?.[l], team = `PLAY ${w.addr}`;
    if (!lane || lane.started || lane.foreground && !lane.foreground.paused) return;   // started meanwhile from another screen
    const r = await act(p ? `${team} ${quote(p.clip)} ONCE` : team, w.name, w.key);
    if (p && r && [403, 404].includes(r.code)) act(team, w.name, w.key);   // a song that is gone: the team's
  }
  function typeWho(typed) {
    const t = typed ? whoTyped(who.players, typed) : { number: -1 };
    if (!t) return;
    if (t.done) return scorer(t.number);
    who.typed = typed; who.number = t.number;
    $('whohead').textContent = tr('{name}: who scored?', who) + (typed ? '  ' + typed : '');
    for (const b of $('whoall').children) b.classList.toggle('dim', !b.dataset.who.startsWith(typed));
    runWho(Math.max(who.wait, 3000));
  }
  // a double-click on the shortcut (#695): the card has come under the finger, and the second press is the shortcut's all the same
  document.addEventListener('click', e => {
    if (!who || performance.now() - who.at > 600) return;
    const on = p => { const r = p.getBoundingClientRect(); return e.clientX >= r.left && e.clientX < r.right && e.clientY >= r.top && e.clientY < r.bottom; };
    if (![...document.querySelectorAll('[data-play]')].some(p => p.dataset.play === who.addr && on(p))) return;
    e.stopImmediatePropagation();
    scorer(-1);
  }, true);
  $('who').onclick = e => { const b = e.target.closest('[data-who]'); if (b) scorer(+b.dataset.who); };
  $('whoall').addEventListener('scroll', () => { if (who) runWho(Math.max(who.wait, 3000)); }, { passive: true });
  addEventListener('keydown', e => {
    if (!who || e.ctrlKey || e.metaKey || e.altKey || /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)) return;
    if (/^[0-9]$/.test(e.key)) typeWho(who.typed + e.key);
    else if (e.key === 'Enter') scorer(who.number);
    else if (e.key === 'Backspace') typeWho(who.typed.slice(0, -1));
    else if (e.key === 'Escape') dropWho();
    else return;
    e.preventDefault(); e.stopImmediatePropagation();
  }, true);
  const flash = el => { el.classList.remove('flash'); void el.offsetWidth; el.classList.add('flash'); };
  // Every channel (one command each, each with its own mark on the one button).
  const markOf = (key, c) => `${key}#${c.split(' ')[1]}`;
  $('ann').onclick = () => { for (const c of announceCommands(S.channels, local.duck)) act(c, tr('Announce'), markOf('ann', c)); };
  $('duck').oninput = e => { local.duck = +e.target.value; localStorage.setItem('rinkdj.duck', local.duck); $('duckpct').textContent = local.duck + '%'; drawAnn(); };
  $('arms').onclick = e => { const b = e.target.closest('[data-arm]'); if (b) act(ARMS[b.dataset.arm], b.title, b.dataset.key); };
  /** A press is about what is heard now: the button's older marks go, also of the lanes that it does not go to (#880). */
  function stopPress(key, what, cmds) {
    for (const m of [ND, lastPress]) for (const k of [...m.keys()]) if (k.startsWith(key + '#')) m.delete(k);
    for (const c of cmds) act(c, what, markOf(key, c));
    render();
  }
  $('stop').onclick = () => stopPress('stop', tr('Fade out'), stopCommands(S.channels));
  $('stopnow').onclick = () => stopPress('stopnow', tr('Stop now'), stopNowCommands(S.channels));
  $('pz').onclick = e => { const c = e.currentTarget.dataset.cmd; if (c) act(c, c.startsWith('PAUSE') ? tr('Pause') : tr('Resume'), 'pause'); };
  $('newgame').onclick = async () => {
    if (Date.now() - local.armed >= ARM_MS) {
      local.armed = Date.now(); render();
      setTimeout(render, ARM_MS + 50);
      return;
    }
    local.armed = 0; render();
    const r = await act(newGameCommand(), tr('New game'), 'newgame');
    if (r && r.code === 403) toast(tr('Stop the music first, then press New game'));
    else if (r && r.ok) toast(tr('New game: 0–0'));
  };
  // Setup › Game: the teams by hand (#77); while a site names them they are its again at its next report (#191).
  $('teamsuse').onclick = async () => {
    const v = id => $(id).value;
    const r = await act(teamsCommand(v('thome'), v('thomec'), v('taway'), v('tawayc')), tr('Teams'));
    if (r && r.ok) { local.teamsEdited = false; toast(tr('Teams set')); }
  };
  for (const id of ['thome', 'thomec', 'taway', 'tawayc']) $(id).oninput = () => { local.teamsEdited = true; };
  $('formats').onclick = e => { const b = e.target.closest('[data-format]'); if (b) act(`MATCH FORMAT USE ${quote(b.dataset.format)}`, tr('Game format')); };
  function drawFormats() {
    const all = S.match.formats || [], now = (S.match.format || {}).name;
    $('formatcard').hidden = !all.length; // a server without them
    // one taken from the list is still how this game is played
    const show = all.some(f => f.name === now) || !S.match.format ? all : [...all, S.match.format];
    const html = show.map(f => `<button data-format="${esc(f.name)}" class="${f.name === now ? 'on' : ''}" title="${esc(formatBreak(f))}">${esc(formatLabel(f))}</button>`).join('');
    if ($('formats').dataset.html !== html) { $('formats').innerHTML = html; $('formats').dataset.html = html; } // never under a finger
  }
  function drawTeams() {
    const ovr = !!(S.ovr.on && S.ovr.last_update && (S.match.home || S.match.away));
    $('teamsnote').textContent = ovr ? tr('The teams come from the game followed on {site}: a change here holds until its next report.', { site: siteName() })
      : tr('For a game {site} does not report. A short form left empty is made from the name. New game keeps the teams.', { site: siteName() });
    if (local.teamsEdited || ['thome', 'thomec', 'taway', 'tawayc'].includes(document.activeElement && document.activeElement.id)) return;
    const t = (side, k) => (S.match[side] && typeof S.match[side] === 'object' && S.match[side][k]) || '';
    $('thome').value = t('home', 'name'); $('thomec').value = t('home', 'code');
    $('taway').value = t('away', 'name'); $('tawayc').value = t('away', 'code');
  }
  $('score').onclick = () => { local.edit = local.edit ? null : scoreDraft(); render(); };
  $('scoreedit').addEventListener('click', async e => {
    const b = e.target.closest('[data-edit]');
    if (!b || !local.edit) return;   // closed a moment ago, and not drawn again yet (#371)
    if (b.dataset.edit === 'close') { local.edit = null; render(); return; }
    if (b.dataset.edit === 'byhand') { await act('MATCH GAMETIME OFF', tr('Score by hand')); if (local.edit) { local.edit = scoreDraft(); render(); } return; }
    if (b.dataset.edit === 'settime') { await setClock(); return; }
    if (b.dataset.edit === 'period') {   // a second tap at once is the same one: no period is passed over
      const next = nextPeriod(S.match.period, S.match.format);
      if (!next || periodSent || Date.now() - periodAt < 600) return;
      periodSent = true;
      await act(`MATCH SET PERIOD ${next}`, tr('Period')).finally(() => { periodSent = false; periodAt = Date.now(); });
      return;
    }
    if (b.dataset.edit === 'clock') { await act(`MATCH SET RUN ${S.match.running ? 'OFF' : 'ON'}`, tr('The clock')); return; }
    const [side, d] = b.dataset.edit.split(':');
    const n = Math.max(0, local.edit[side] + +d);
    if (n === local.edit[side]) return;
    local.edit[side] = n; render();
    editing++;
    const r = await act(`MATCH SET ${side.toUpperCase()} ${n}`, tr('Score'), b.dataset.key).finally(() => editing--);
    if (r && local.edit && !editing) { local.edit = scoreDraft(); render(); }
  });
  $('scoreedit').addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.id === 'clocktime' && local.edit) { e.preventDefault(); setClock(); } });
  $('scoreedit').addEventListener('input', e => { if (e.target.id === 'clocktime') { timeDraft = e.target.value; timeWrong = false; render(); } });
  $('scoreedit').addEventListener('focusin', e => { if (e.target.id === 'clocktime') e.target.select(); });
  addEventListener('resize', render);

  // The Game sheet's tabs, its sizes, and dragging its top edge.
  const saveSheet = () => localStorage.setItem('rinkdj.sheet', JSON.stringify(local.sheet));
  $('tabs').addEventListener('click', e => {
    const t = e.target.closest('[data-tab]');
    if (!t) return;
    local.tab = t.dataset.tab; localStorage.setItem('rinkdj.sheetTab', local.tab);
    if (sheetMode() === 'collapsed') openSheet();
    if (local.tab === 'events') { local.badge = 0; requestAnimationFrame(() => { $('rows').scrollTop = $('rows').scrollHeight; }); }
    saveSheet(); render();
  });
  for (const b of document.querySelectorAll('#dock .wb')) {
    b.onclick = () => {
      const m = b.dataset.size;
      if (m === 'open') local.sheet.h = null;   // the default size
      if (m === 'open') openSheet(); else if (m === 'collapsed' && sheetMode() === 'max' && local.sheet.mode === 'open') sheetOver = false; else local.sheet.mode = m;
      saveSheet(); render();
      if (m !== 'collapsed') requestAnimationFrame(() => { $('rows').scrollTop = $('rows').scrollHeight; });
    };
  }
  $('paper').insertAdjacentHTML('beforebegin', '<div class="edge" id="edge"></div>');
  for (const el of [$('grip'), $('edge')]) {
    el.addEventListener('pointerdown', e => {
      if (sheetMode() !== 'open') return;
      e.preventDefault();
      el.setPointerCapture(e.pointerId);
      const y0 = e.clientY, h0 = sheetHeight();
      const move = ev => { local.sheet.h = Math.round(h0 - (ev.clientY - y0)); local.sheet.h = sheetHeight(); render(); };
      const up = () => { el.removeEventListener('pointermove', move); el.removeEventListener('pointerup', up); el.removeEventListener('pointercancel', up); saveSheet(); };
      el.addEventListener('pointermove', move); el.addEventListener('pointerup', up); el.addEventListener('pointercancel', up);
    });
  }

  // Rows (events and line-ups): a click strikes a row through; holding a struck row 3 s undoes it, with a ring
  // filling around the pointer (letting go early, or moving off the row, changes nothing).
  const HOLD_MS = 3000;
  let held = null, heldDone = 0;
  const rowState = row => row.dataset.id ? !!S.events.get(row.dataset.id)?.read : luMarks().has(row.dataset.lu);
  function ring(x, y, f) {
    const el = $('ring'), touch = held && held.touch;
    const r = touch ? 56 : 26, w = touch ? 8 : 5, s = 2 * (r + w), c = 2 * Math.PI * r;
    el.hidden = false;
    el.style.left = (x - r - w) + 'px'; el.style.top = (y - r - w) + 'px';
    const sv = el.firstChild; sv.setAttribute('width', s); sv.setAttribute('height', s);
    for (const ci of sv.children) { ci.setAttribute('cx', r + w); ci.setAttribute('cy', r + w); ci.setAttribute('r', r); ci.setAttribute('stroke-width', w); }
    const fg = sv.lastChild;
    fg.setAttribute('stroke-dasharray', `${c * f} ${c}`);
    fg.setAttribute('transform', `rotate(-90 ${r + w} ${r + w})`);
  }
  function endHold() {
    if (!held) return;
    cancelAnimationFrame(held.raf);
    held = null;
    $('ring').hidden = true;
  }
  function holdFrame() {
    if (!held) return;
    const f = Math.min(1, (Date.now() - held.t0) / HOLD_MS);
    ring(held.x, held.y, f);
    if (f >= 1) {
      const h = held; endHold(); heldDone = Date.now();
      if (h.id) act(`MATCH UNREAD ${quote(h.id)}`, tr('Undo')); else luMark(h.lu, false);
      return;
    }
    held.raf = requestAnimationFrame(holdFrame);
  }
  $('paper').addEventListener('pointerdown', e => {
    const row = e.target.closest('.row');
    if (!row || !rowState(row) || e.button > 0) return;
    held = { row, id: row.dataset.id, lu: row.dataset.lu, t0: Date.now(), x: e.clientX, y: e.clientY, touch: e.pointerType === 'touch' };
    holdFrame();
  });
  addEventListener('pointermove', e => {
    if (!held) return;
    const over = document.elementFromPoint(e.clientX, e.clientY);
    if (!over || over.closest('.row') !== held.row) { endHold(); return; }
    held.x = e.clientX; held.y = e.clientY;
  });
  addEventListener('pointerup', endHold);
  addEventListener('pointercancel', endHold);
  $('paper').addEventListener('click', e => {
    const row = e.target.closest('.row');
    if (!row || Date.now() - heldDone < 600 || rowState(row)) return;
    if (row.dataset.id) act(`MATCH READ ${quote(row.dataset.id)}`, tr('Mark read'));
    else if (row.dataset.lu) luMark(row.dataset.lu, true);
  });

  // ---------- views: In-game, Media (a drawer), Setup ----------
  $('nav-plan').onclick = () => { closeDrawer(); $('check').hidden = true; local.view = 'plan'; loadClips(); render(); };
  const closeDrawer = () => { $('drawer').hidden = true; $('nav-songs').classList.remove('on'); };
  $('nav-game').onclick = () => { closeDrawer(); $('check').hidden = true; local.view = 'game'; render(); };
  $('nav-setup').onclick = () => { closeDrawer(); $('check').hidden = true; local.view = 'setup'; loadClips(); render(); };
  const subMore = showsMore($('subnav'), $('subprev'), $('subnext'));   // more.js
  $('subnav').addEventListener('click', e => {
    const b = e.target.closest('[data-page]');
    if (!b) return;
    local.page = b.dataset.page; render();
    if (local.page === 'presets') loadClips();
    if (local.page === 'network') openNetwork();
  });

  // ---------- Setup › Spotify (#733) ----------
  let shownApp = null;   // the Client ID that the field was filled with
  function drawSpotify() {
    const s = S.spotify || {}, x = spotifySays(s, paired && paired.name), had = s.app || '';
    if (shownApp !== had) { shownApp = had; $('spid').value = had; }
    const typed = $('spid').value.trim();
    $('spwho').classList.toggle('lit', s.state === 'ready');
    $('spnow').textContent = x.now; $('spmore').textContent = x.more;
    $('splogout').hidden = !x.holds;
    $('spkeeprow').hidden = !(x.box && x.mine && x.holds);
    $('spkeep').checked = !!s.keep;
    $('spkeepwhy').textContent = s.keep ? tr('You stay logged in until you log out or this device is forgotten. After a restart Spotify is back when this device connects.')
      : tr('Off: you are logged out when Engine restarts, after 6 hours without a Spotify song, and when this device has been away for 4 hours.');
    $('spothers').hidden = !(x.box && !x.mine && s.state === 'ready');
    $('spotherstxt').textContent = tr('{device} decides whether it stays logged in. Any DJ or Admin can log out.', { device: s.device || '' });
    $('spsign').hidden = !x.signs;
    if (!x.signs) $('spcode').value = '';
    $('spcode').placeholder = (s.redirect || '') + '?code=…';
    if (x.signs && /^https:\/\//.test(s.url || '')) $('spagain').href = s.url;
    $('sppastewhy').textContent = tr('After you have signed in, the page does not load. That is right. Copy its address, which starts with {start}.', { start: s.redirect || '' });
    $('spdone').disabled = !$('spcode').value.trim();
    $('sprules').hidden = !x.can && s.state !== 'module';
    const rules = s.state === 'ready' || x.signs ? [] : [tr('Spotify allows personal, non-commercial use. It is not licensed for playing in public, such as in an arena.'),
      tr('Its rules do not let an app mix or overlap its songs with other sound. {product}\'s crossfades and sound effects do that.', NAMES),
      tr('Its rules do not let an app analyse its songs. {product} does not measure them: no landscape and no level meter.', NAMES),
      tr('Spotify can shut off an app or an account that breaks its rules, also in the middle of a game.')];
    morph($('spall'), rules.map(r => `<li>${esc(r)}</li>`).join(''));
    $('spapp').hidden = !x.can || x.signs;
    // our own words and the engine's address, so the link may be put in
    $('spappwhy').innerHTML = x.holds && typed !== had ? tr('Another Client ID logs out whoever is logged in.')
      : esc(tr('Make an app at developer.spotify.com, give it the redirect URI {uri}, and copy its Client ID here.', { uri: s.redirect || '' }) + (x.box ? ' ' + tr('Once for each Engine.') : '')).replace('developer.spotify.com', '<a href="https://developer.spotify.com/dashboard" target="_blank" rel="noopener">$&</a>');
    $('spsave').textContent = had ? tr('Change') : tr('Save');
    $('spsave').disabled = !/^[0-9A-Za-z]{32}$/.test(typed) || typed === had;
    $('splogin').hidden = !x.login; $('splogin').disabled = !had && !s.sim;
    $('spfetch').hidden = s.state !== 'module';
  }
  $('spid').oninput = $('spcode').oninput = () => render();
  $('spkeep').onchange = async () => { await act(`STREAMING SPOTIFY KEEP ${$('spkeep').checked ? 'ON' : 'OFF'}`, 'Spotify'); render(); };
  $('splogout').onclick = () => act('STREAMING SPOTIFY LOGOUT', tr('Log out'));
  $('spfetch').onclick = () => act('STREAMING SPOTIFY FETCH', 'Spotify');
  $('spidform').onsubmit = e => { e.preventDefault(); if (!$('spsave').disabled) act(`STREAMING SPOTIFY APP ${quote($('spid').value.trim())}`, tr('Client ID')); };
  $('spcodeform').onsubmit = async e => {
    e.preventDefault();
    if ($('spdone').disabled) return;
    const r = await send(`STREAMING SPOTIFY CODE ${quote($('spcode').value.trim())}`).catch(() => null);
    if (!r || !r.ok) toast(r && r.code === 403 ? tr('That is not the address of this login: log in again') : tr('{what}: not delivered', { what: 'Spotify' }));
  };
  $('splogin').onclick = async () => {
    // at once, while it is still the press that opens it: later a phone's browser blocks it
    const tab = window.open('', '_blank');
    const r = await send('STREAMING SPOTIFY LOGIN').catch(() => null);
    const url = r && r.ok ? String(r.line || '').trim() : '';
    if (/^https:\/\//.test(url)) { if (tab) { tab.opener = null; tab.location.href = url; } return; }
    if (tab) tab.close();
    toast(tr('Spotify: the login could not begin'));
  };

  // ---------- how loud a box's sound card is (#736): what it is plugged into ----------
  const LEVELS = () => [
    ['headphones', tr('Headphones'), tr('Low, for earbuds and headphones in Engine itself.')],
    ['mic', tr('Mic (−40)'), tr('For a mixer with microphone inputs only. Turn its phantom power (48 V) off, or use a DI.')],
    ['line-10', tr('Line (−10)'), tr('For most small mixers and amplifiers.')],
    ['line+4', tr('Line (+4)'), tr('For a professional mixer. The loudest there is.')],
  ];
  let louder = null, levelBusy = false;   // the line level that is asked about: with earbuds perhaps in somebody's ears, or while music plays (#912)
  function drawLevel() {
    const all = LEVELS(), of = l => all.find(x => x[0] === l) || ['', '', ''];
    if ($('level').options.length !== all.length) $('level').innerHTML = all.map(([l, name]) => `<option value="${l}">${name}</option>`).join('');
    $('level').value = S.level; $('level').disabled = levelBusy;
    $('levelsays').textContent = of(S.level)[2];   // what is on, until the answer is yes
    $('levelask').hidden = !louder;
    $('levelwhy').textContent = S.level === 'headphones' ? tr('Louder: take the earbuds off first') : tr('Music plays, and this is louder');
    $('levelfrom').textContent = tr('From {from} to {to}.', { from: of(S.level)[1], to: of(louder)[1] });
    $('levelyes').textContent = tr('Change to {to}', { to: of(louder)[1] });
  }
  async function setLevel(l) {
    louder = null; levelBusy = true; render();
    const r = await send('OUTPUTLEVEL ' + l.toUpperCase()).catch(() => null);
    levelBusy = false;
    if (r && r.ok) S.level = l; else toast(tr('The output level was not changed. Try again in a moment.'));
    render();
  }
  $('level').onchange = () => {
    const to = $('level').value;
    if (to === S.level) { louder = null; return render(); }
    // Mic is as low as Headphones: only a line is a step up
    const at = l => LEVELS().findIndex(x => x[0] === l), up = to.startsWith('line') && at(to) > at(S.level);
    if (up && (S.level === 'headphones' || stoppableLanes(S.channels).length)) { louder = to; return render(); }
    setLevel(to);
  };
  $('levelno').onclick = () => { louder = null; render(); };
  $('levelyes').onclick = () => { if (louder) setLevel(louder); };

  // ---------- a kit's Wi-Fi (#147): the box makes its own network, or joins the venue's ----------
  const sentence = t => t ? t[0].toUpperCase() + t.slice(1) + '.' : '';
  // `mode` is the side looked at, before anything is changed; `list` the networks in reach (null: not asked, or being
  // asked for), `pick` the one chosen ('' is one written by hand)
  const net = { mode: null, list: null, failed: false, pick: null, busy: false };
  const HERE = `${location.protocol}//ovdj.local`;
  const byAddress = /^[\d.]+$|^\[/.test(location.hostname);
  /** The page was opened by a number, which will not work on another network: what to open first. */
  const byNumber = () => tr('To let Engine join another network, open OV DJ Web at {address} first. The address it has now will not work there.', { address: `<strong>${HERE}</strong>` })
    + `<a class="btnx openhere" href="${HERE}">${tr('Open {address}', { address: 'ovdj.local' })}</a>`;

  async function openNetwork() {
    Object.assign(net, { mode: null, list: null, failed: false, pick: null, busy: false });
    drawCountries($('country'));
    $('ownpass').type = 'password'; $('ownshow').textContent = tr('Show');
    $('joinpass').value = ''; $('joinname').value = '';
    render();
    const r = await send('NETWORK').catch(() => null);
    if (!r || !r.ok) return;
    const n = told(JSON.parse(r.line));
    $('ownname').value = n.own || ''; $('ownpass').value = n.password || '';
    S.network = { ...S.network, wifi: n.wifi, own: n.own, venue: n.venue, address: n.address, country: n.country, new: n.new };
    $('country').value = n.country || '';
    if (n.wifi === 'venue') scanNetworks();
    render();
  }
  async function scanNetworks() {
    net.list = null; net.failed = false; render();
    const r = await send('NETWORK SCAN').catch(() => null);
    net.failed = !r || !r.ok;
    net.list = net.failed ? [] : JSON.parse(r.line);
    render();
  }
  function drawCountries(el) {
    const has = (S.network || {}).country, names = new Intl.DisplayNames([LANG], { type: 'region' });
    const all = [...new Set([...COUNTRIES, ...(has ? [has] : [])])].map(c => [c, names.of(c)]).sort((a, b) => a[1].localeCompare(b[1], LANG));
    el.innerHTML = (has ? '' : '<option value="">–</option>') + all.map(([c, name]) => `<option value="${c}">${esc(name)}</option>`).join('');
    el.value = has || '';
  }
  /** The networks in reach, to choose from. The one the kit is on comes first. */
  function netRows(n) {
    const now = n.wifi === 'venue' && n.address ? n.venue : null;
    const rows = (net.list || []).slice().sort((a, b) => (b.name === now) - (a.name === now)).map(w => `<button type="button" data-wifi="${esc(w.name)}" class="${net.pick === w.name ? 'cur' : ''}${w.name === now ? ' joined' : ''}" ${w.needs === 'login' ? 'disabled' : ''}><b>${esc(w.name)}</b><span>${w.name === now ? '✓ ' + tr('Engine is on it') : w.needs === 'login' ? tr('Needs a user name: not possible') : w.needs === 'password' ? tr('Password needed') : tr('Open')}</span><span>${w.signal >= 60 ? tr('Strong') : w.signal >= 35 ? tr('Fair') : tr('Weak')}</span></button>`);
    return (net.list ? '' : `<div class="msg2">${tr('Looking for networks…')}</div>`) + (net.failed ? `<div class="msg2">${tr('Engine could not look for networks now. Write the name instead.')}</div>` : '') + rows.join('')
      + (net.list ? `<button type="button" data-wifi="" class="${net.pick === '' ? 'cur' : ''}"><b>${tr('Another network…')}</b><span>${tr('Write its name')}</span></button><button type="button" data-again><b>${tr('Look again')}</b></button>` : '');
  }
  function drawNetwork() {
    const n = S.network || {}, mode = net.mode || n.wifi;
    for (const b of $('netmode').children) b.classList.toggle('on', b.dataset.net === mode);
    [$('netnow').textContent, $('netat').textContent] = networkNow(n);
    $('neton').classList.toggle('ok', !!n.address);
    $('neterr').hidden = !n.error; $('neterr').textContent = sentence(n.error);
    $('netown').hidden = mode !== 'own'; $('netvenue').hidden = mode !== 'venue';
    $('ownsave').textContent = n.wifi === 'own' ? tr('Save') : tr('Use its own');
    $('ownnote').textContent = n.wifi === 'own' ? tr('Changing these disconnects every device: join the new network again.') : tr('Engine leaves "{name}", and every device joins its own network instead.', { name: n.venue });
    $('ownsave').disabled = $('join').disabled = net.busy;
    $('countryrow').hidden = n.country === undefined;   // an older Engine
    morph($('nets'), netRows(n));
    const w = (net.list || []).find(x => x.name === net.pick);
    $('netother').hidden = net.pick !== '';
    $('joinrow').hidden = net.pick === null || byAddress;
    $('joinpass').hidden = !!w && w.needs === 'nothing';
    $('joinlbl').textContent = !w ? tr('Password, if it has one') : w.needs === 'nothing' ? w.name : tr('Password for {name}', w);
    const note = byAddress ? byNumber()
      : tr('This device loses Engine while it moves. If Engine cannot join within a minute, its own network "{name}" comes back.', { name: esc(n.own || '') });
    morph($('joinnote'), note);
    // on a network that is not its own it is encrypted (#664)
    const as = n.wifi === 'venue' ? 'https://' : 'http://';
    $('openat').href = $('openat').textContent = as + 'ovdj.local';
    $('openor').textContent = n.wifi === 'own' ? tr('or, if that does not open, {address}', { address: as + n.address }) : tr('while the phone is on the same network') + (n.address ? ', ' + tr('or at {address}', { address: as + n.address }) : '');
  }
  $('netmode').addEventListener('click', e => {
    const b = e.target.closest('[data-net]');
    if (!b) return;
    net.mode = b.dataset.net;
    if (net.mode === 'venue' && !net.list) scanNetworks();
    render();
  });
  for (const id of ['nets', 'gnets']) $(id).addEventListener('click', e => {
    if (e.target.closest('[data-again]')) return void scanNetworks();
    const b = e.target.closest('[data-wifi]');
    if (!b || b.disabled) return;
    net.pick = b.dataset.wifi; $('joinpass').value = $('gvpass').value = '';
    render();
  });
  $('ownshow').onclick = () => { const p = $('ownpass'), show = p.type === 'password'; p.type = show ? 'text' : 'password'; $('ownshow').textContent = show ? tr('Hide') : tr('Show'); };
  /** Send a change of network. The box answers before it moves; then this screen loses it. */
  async function move(cmd, to) {
    net.busy = true; render();
    const r = await act(cmd, tr('The network'), null, 12000);
    net.busy = false;
    const goes = !!r && r.ok;
    net.why = r && r.code === 403 ? refusalReason(r) : '';
    if (goes) { moving = to; S.network = { ...S.network, error: null }; }
    render();
    return goes;
  }
  $('netown').onsubmit = e => {
    e.preventDefault();
    const name = $('ownname').value.trim(), pass = $('ownpass').value;
    const wrong = wrongOwn(name, pass);
    if (wrong) return toast(wrong);
    move(networkCommand('OWN', name, pass, $('country').value), name);
  };
  $('netvenue').onsubmit = async e => {
    e.preventDefault();
    const w = (net.list || []).find(x => x.name === net.pick), name = w ? w.name : $('joinname').value.trim(), pass = w && w.needs === 'nothing' ? '' : $('joinpass').value;
    if (net.pick === null || byAddress) return;
    if (!name) return toast(tr('Write the name of the network'));
    if (pass ? !plainPass(pass) : w && w.needs === 'password') return toast(tr('A Wi-Fi password has at least 8 characters'));
    move(networkCommand('JOIN', name, pass, $('country').value), name);
  };

  // ---------- a kit's first start (#641): country, its own network or the venue's, its name and password ----------
  // null: not open. `step` 1 to 3, and 4 when it is on its way; `to` and `pass` what to join then; `moved` once Engine has left
  let guide = null;
  const SKIPPED = 'rinkdj.guideSkipped';
  function openGuide() {
    const n = S.network;
    guide = { step: 1, side: 'own', to: '', pass: '', moved: false, wrong: '' };
    Object.assign(net, { list: null, failed: false, pick: null, busy: false });
    drawCountries($('gcountry'));
    $('gname').value = n.own || ''; $('gpass').value = $('gother').value = $('gvpass').value = '';
    $('gpass').type = 'text'; $('gshow').textContent = tr('Hide');
    render();
  }
  function closeGuide() { guide = null; render(); }
  /** It opens by itself on a screen that may change the network, while nobody has chosen it: never over music or a game, as saving it disconnects everybody. */
  function guideComes() {
    const n = S.network;
    if (!S.up || !S.stated || !n) return;
    if (!n.new) return void localStorage.removeItem(SKIPPED);   // the next kit that is new asks again
    if (!guide && may('admin') && $('pairview').hidden && quiet && !(S.play && S.play.on) && !local.edit && !localStorage.getItem(SKIPPED)) openGuide();
  }
  /** After Save: Engine is found again on the network that was chosen, or it could not change. */
  function guideEnds() {
    const n = S.network || {};
    if (!guide || guide.step !== 4) return;
    if (!S.up || !n.address) guide.moved = true;
    else if (guide.moved && n.error) Object.assign(guide, { step: 3, moved: false, wrong: sentence(n.error) });
    else if (guide.moved && guide.to === (guide.side === 'own' ? n.own : n.venue) && n.wifi === guide.side) { guide = null; toast(tr('{engine} is set up', NAMES)); }
  }
  function drawGuide() {
    guideEnds(); guideComes();
    $('guide').hidden = !guide;
    if (!guide) return;
    const g = guide, own = g.side === 'own', at = g.step === 3 ? `3${g.side}` : String(g.step), n = S.network || {};
    for (const e of document.querySelectorAll('#guide [data-step]')) e.hidden = e.dataset.step !== at;
    $('gstep').textContent = g.step === 4 ? tr('Done') : tr('Step {n} of 3', { n: g.step });
    $('gskip').hidden = $('gback').hidden = g.step === 4; if (g.step === 1) $('gback').hidden = true;
    [...$('gbar').children].forEach((b, i) => b.classList.toggle('on', i < g.step));
    const [title, text] = {
      1: () => [tr('Set up {engine}', NAMES), tr('It takes a minute. You can do it later in Setup › Network.')],
      2: () => [tr('Which Wi-Fi?'), tr('How phones, tablets and computers reach {engine}.', NAMES)],
      '3own': () => [tr('Name and password'), tr('What everybody who plays music here will use.')],
      '3venue': () => [tr('The venue\'s Wi-Fi'), tr('If it does not work within a minute, the network "{name}" comes back.', { name: n.own || '' })],
      4: () => own ? [tr('Now join the new Wi-Fi'), tr('This device loses {engine}, as its Wi-Fi is new.', NAMES)]
        : [tr('Now join the venue\'s Wi-Fi'), tr('{engine} moves there now. If it cannot within a minute, the network "{name}" comes back.', { name: n.own || '', ...NAMES })],
    }[at]();
    $('gtitle').textContent = title; $('gtext').textContent = text;
    // the page's own address is no good on another network: said at once (#914), and not only where there is nothing else to do
    const number = byAddress && !g.wrong && (g.step === 1 || at === '3venue');
    $('gerr').hidden = !g.wrong && !number; morph($('gerr'), number ? byNumber() : esc(g.wrong));
    for (const b of $('gpick').children) { b.classList.toggle('on', b.dataset.side === g.side); b.setAttribute('aria-checked', b.dataset.side === g.side); }
    $('gownnote').textContent = tr('Works in every arena. Phones and computers join {engine}\'s Wi-Fi.', NAMES);
    if (at === '3venue') {
      morph($('gnets'), netRows(n));
      const w = (net.list || []).find(x => x.name === net.pick);
      $('gjoin').hidden = !byAddress && (net.pick === null || !!w && w.needs === 'nothing');
      $('gotherrow').hidden = net.pick !== '' || byAddress; $('gvrow').hidden = byAddress;
      $('gvlbl').textContent = w ? tr('Password for {name}', w) : tr('Password, if it has one');
      if (byAddress) $('gjoin').hidden = $('gnets').hidden = true;
    }
    $('gnewname').textContent = g.to; $('gnewpass').textContent = g.pass; $('gnewrow').hidden = !own;
    $('gjoinit').innerHTML = tr('Open Wi-Fi in the phone\'s settings and choose {name}.', { name: `<b>${esc(g.to)}</b>` });
    $('gback4').textContent = tr('Come back here. {product} goes on by itself.', NAMES);
    $('gnext').textContent = g.step === 4 ? tr('Look again') : g.step < 3 ? tr('Next') : own ? tr('Save') : tr('Join');
    $('gnext').disabled = net.busy || at === '3venue' && (byAddress || net.pick === null) || g.step < 4 && !S.up;
  }
  function guideTo(step) {
    Object.assign(guide, { step, wrong: '' });
    if (step === 3 && guide.side === 'venue' && !net.list && !byAddress) scanNetworks();
    render();
    $('guide').scrollTop = 0; requestAnimationFrame(() => $('gtitle').focus());
  }
  $('guideopen').onclick = openGuide;
  // Esc is Fade out, also in a field; with nothing to stop it is Skip (#697)
  addEventListener('keydown', e => {
    if (e.key !== 'Escape' || !guide || !$('pairview').hidden) return;
    e.preventDefault();
    if (document.body.classList.contains('heard')) $('stop').click(); else if (!$('gskip').hidden) $('gskip').click();
  });
  $('gskip').onclick = () => { if ((S.network || {}).new) localStorage.setItem(SKIPPED, '1'); closeGuide(); };
  // it is hidden at the first step and the last, but only when that has been drawn (#718)
  $('gback').onclick = () => { if (guide && guide.step > 1 && guide.step < 4) guideTo(guide.step - 1); };
  $('gshow').onclick = () => { const p = $('gpass'), show = p.type === 'password'; p.type = show ? 'text' : 'password'; $('gshow').textContent = show ? tr('Hide') : tr('Show'); };
  $('gpick').onclick = e => { const b = e.target.closest('[data-side]'); if (b) { guide.side = b.dataset.side; render(); } };
  $('gform').onsubmit = async e => {
    e.preventDefault();
    const g = guide;
    if (!g || $('gnext').disabled) return;
    if (g.step < 3) return guideTo(g.step + 1);
    if (g.step === 4) return $('lookagain').click();
    const own = g.side === 'own', w = (net.list || []).find(x => x.name === net.pick);
    const name = own ? $('gname').value.trim() : w ? w.name : $('gother').value.trim(), pass = own ? $('gpass').value : w && w.needs === 'nothing' ? '' : $('gvpass').value;
    g.wrong = own ? wrongOwn(name, pass) : !name ? tr('Write the name of the network') : (pass ? !plainPass(pass) : w && w.needs === 'password') ? tr('A Wi-Fi password has at least 8 characters') : '';
    if (g.wrong) return render();
    Object.assign(g, { to: name, pass, moved: false });
    if (await move(networkCommand(own ? 'OWN' : 'JOIN', name, pass, $('gcountry').value), name) && guide === g) guideTo(4);
    else if (net.why && guide === g) { g.wrong = net.why[0].toUpperCase() + net.why.slice(1); render(); }
  };

  function drawSetup() {
    $('nettab').hidden = !S.network || !may('admin');
    if ($('nettab').hidden && local.page === 'network') local.page = 'gametype';
    $('soundtab').hidden = !S.level || !may('dj');
    if ($('soundtab').hidden && local.page === 'sound') local.page = 'gametype';
    $('spotifytab').hidden = !S.spotify || !may('dj');
    if ($('spotifytab').hidden && local.page === 'spotify') local.page = 'gametype';
    $('enginetab').hidden = !may('dj');   // its health is every Engine's, its updates a kit's
    if ($('enginetab').hidden && local.page === 'engine' && !sending) local.page = 'gametype';
    const few = limited();
    if (few) local.page = 'screen';
    for (const b of $('subnav').children) { if (few || !b.id) b.hidden = few && b.dataset.page !== 'screen'; b.classList.toggle('on', b.dataset.page === local.page); }
    subMore();
    for (const p of document.querySelectorAll('.page')) p.hidden = p.dataset.page !== local.page;
    // The site that the game is on (#467), what feeds the game time and the match data, and the game.
    const site = shownSite(), name = SITES[site];
    for (const b of $('sites').children) b.classList.toggle('on', b.dataset.site === site);
    for (const b of $('feeds').querySelectorAll('[data-from]')) { b.dataset.feed = `${b.dataset.from}:${site}`; b.textContent = name; }
    // Genius Sports gives new data every 30 s, and it is asked every 10 s (#680)
    $('timenote').textContent = site === 'genius' ? tr('The score, the period, the clock and the penalties. {site} can be 40 seconds late: good to show, not to start music from.', { site: name })
      : tr('The score, the period, the clock and the penalties. {site} is some seconds late: good to show, not to start music from.', { site: name });
    $('gameon').textContent = tr('Game on {site}', { site: name });
    for (const b of $('feeds').querySelectorAll('[data-feed]')) {
      const [section, adapter] = b.dataset.feed.split(':');
      b.classList.toggle('on', feedOf(S.match, S.ovr, section).adapter === adapter);
    }
    // only where the Engine computer has an input for it (#533)
    $('feeds').querySelector('[data-feed="gametime:gpio"]').hidden = !S.match.scoreboard;
    for (const section of ['gametime', 'matchdata']) {
      const f = feedOf(S.match, S.ovr, section), el = $(`feed-${section}`);
      const runs = section === 'gametime' && S.match.scoreboard ? S.match.scoreboard.running : null;
      el.hidden = f.adapter === 'off';
      el.textContent = (SITES[f.adapter] && f.state === 'ok' ? tr('From {site}', { site: SITES[f.adapter] }) : feedText(f)) + (runs === null ? '' : ` · ${runs ? tr('the arena\'s clock runs') : tr('the arena\'s clock stands')}`);
      el.classList.toggle('late', f.state !== 'ok');
    }
    const own = site === siteOf(S.match, S.ovr), g = own && gameOf(), id = own && S.ovr.game;   // the engine's game is on its own site
    $('ovrgame').textContent = g ? `${g.home} – ${g.away} · ${tr('today')} ${g.time} · ${g.arena}` : id ? (S.match.home ? `${teamName(S.match.home)} – ${teamName(S.match.away)}` : tr('Game {id}', { id })) : tr('No game chosen');
    // Skin.
    for (const b of $('skin').children) b.classList.toggle('on', b.dataset.skin === local.skin);
    for (const b of $('standbyset').children) b.classList.toggle('on', b.dataset.standby === local.standby);
    if (local.page === 'presets') drawPresetSetup();
    if (local.page === 'gametype') drawGameType();
    if (local.page === 'game') { drawTeams(); drawFormats(); }
    if (local.page === 'sound') drawLevel();
    if (local.page === 'network') drawNetwork();
    if (local.page === 'engine') drawEngine();
    if (local.page === 'spotify') drawSpotify();
  }

  // ---------- a kit's update (#490) ----------
  // The engine says what its update is doing; a file chosen here is sent to its web port, and it installs it when nothing plays.
  let sending = null;   // {xhr, done}
  let notSent = '';     // why the last one was not
  const updateKey = u => `${u.state} ${u.version} ${u.at}`;
  function engineSays(u) {
    const v = u.version, now = u.running, stick = u.by === 'stick';
    const waits = tr('It is installed when the music has stopped and no game is on.'), nothing = tr('Nothing was changed.');
    if (sending) return { title: tr('Sending the update to OV DJ Engine'), text: `${Math.floor(sending.done * 100)} %. ${tr('The music plays as usual, and this device has to stay on.')}`, bar: sending.done, buttons: ['engstop'] };
    if (['signature', 'kind', 'damaged', 'nightly', 'arch', 'same', 'older', 'space'].includes(notSent)) return { ...refusedUpdate(notSent, now, false, nothing), tone: 'warn', buttons: ['engok'] };
    if (notSent) return { title: notSent === 'busy' ? tr('OV DJ Engine is busy with an update already') : tr('The update was not sent'), text: nothing, tone: 'warn', buttons: ['engok'] };
    switch (local.updateSeen === updateKey(u) ? 'none' : u.state) {
      case 'checking': return { title: tr('OV DJ Engine is getting an update'), text: tr('The music plays as usual.'), buttons: [] };
      case 'ready': return { title: tr('OV DJ {version} is ready for OV DJ Engine', { version: v }), text: tr('It has {version} now. It is installed when the music has stopped, and OV DJ Engine starts again once.', { version: now }), buttons: ['enginstall'] };
      case 'waiting': return { title: stick ? tr('The USB stick has OV DJ {version}', { version: v }) : tr('{version} is on OV DJ Engine, and waits', { version: v }), text: waits, buttons: ['englater'] };
      case 'installing': case 'restarting': return { title: tr('OV DJ Engine is being updated'), text: tr('It starts again when nothing plays. This device finds it by itself, in about 2 minutes.'), buttons: [] };
      case 'updated': return { title: tr('OV DJ Engine is updated to {version}', { version: v }), text: tr('Songs, shortcuts and settings are as before.'), tone: 'ok', buttons: ['engok'] };
      case 'back': return { title: tr('The update to {version} did not work', { version: v }), text: tr('OV DJ Engine is back on {version}, as before. Nothing is lost.', { version: now }), tone: 'warn', buttons: ['engok'] };
      case 'refused': return { ...refusedUpdate(u.why, now, stick, nothing), tone: 'warn', buttons: ['engok'] };
      default: return { title: tr('OV DJ {version}', { version: now }), text: tr('OV DJ Desktop looks for newer versions. An update that was fetched already can be sent from here.'), buttons: ['engfiles'] };
    }
  }
  function refusedUpdate(why, now, stick, nothing) {
    switch (why) {
      case 'signature': case 'kind': return { title: tr('That is not an update from OV DJ'), text: nothing };
      case 'damaged': return { title: tr('The update is damaged'), text: nothing };
      case 'nightly': return { title: tr('That is a nightly build'), text: tr('OV DJ Engine takes finished releases only. Nothing was changed.') };
      case 'arch': return { title: tr('That update is for another kind of computer'), text: nothing };
      case 'same': return { title: tr('OV DJ Engine has that version already'), text: nothing };
      case 'older': return { title: tr('OV DJ Engine has a newer version already'), text: nothing };
      case 'space': return { title: tr('There is no room for the update on OV DJ Engine'), text: tr('Remove songs from it that are not used. Nothing was changed.') };
      case 'failed-before': return { title: tr('That update did not work before'), text: tr('It is not tried again from the USB stick. Nothing was changed.') };
      default: return { title: tr('The update could not be installed'), text: tr('OV DJ Engine goes on with {version}, as before.', { version: now }) };
    }
  }
  // ---------- how it is (#737) ----------
  // Asked for when the page is opened, and then heard for as long as the connection lasts. Nothing of it is kept here.
  let health = null, healthFor = 'hour', healthAsked = false, healthWhy = '', healthView = null;
  const healthClock = ms => new Date(ms).toLocaleTimeString('sv-SE', { hour: '2-digit', minute: '2-digit' });
  function askHealth() {
    if (healthAsked || !S.up || !may('dj')) return;
    healthAsked = true;
    send('SUBSCRIBE HEALTH').then(r => {
      healthWhy = r.code === 201 ? '' : r.code === 503 || r.code === 403 ? tr('Only a DJ or an Admin can see how Engine is.') : tr('This Engine is too old to say how it is. Update it.');
      if (healthWhy) drawHealth();
    }).catch(() => { healthAsked = false; });
  }
  function onHealth(b) {
    health = HealthOf.take(health, b, Date.now());
    if (healthFor === 'game' && HealthOf.old(health) && local.page === 'engine') healthAsked = false;
    if (local.page === 'engine' && !$('setup').hidden) drawHealth();
  }
  function drawHealth() {
    askHealth();
    for (const b of $('healthfor').children) b.classList.toggle('on', b.dataset.for === healthFor);
    const why = healthWhy || (health ? '' : tr('Asking Engine …'));
    $('healthwhy').hidden = !why; $('healthwhy').textContent = why;
    $('healthfor').hidden = !!why; $('healthtop').hidden = $('healthbody').hidden = !!why;
    if (why) return;
    healthView = HealthOf.view(health, { game: healthFor === 'game', tr, site: s => SITES[s] || s, clock: healthClock });
    // the graphs as wide as a card is, in as many columns as there is room for
    const wide = $('health').clientWidth;
    if (!wide) return;   // chosen, but not shown before the next draw (#780)
    const n = Math.max(1, Math.min(3, Math.floor((wide + 12) / 312))), w = Math.floor((wide - 12 * (n - 1)) / n) - 31;
    $('healthbody').style.setProperty('--cols', n);
    const head = HealthOf.top(healthView);
    if ($('healthtop').dataset.k !== head) { $('healthtop').innerHTML = head; $('healthtop').dataset.k = head; }   // read out only when it is another
    const body = HealthOf.html(healthView, w, tr);
    if ($('healthbody').dataset.k !== body) { $('healthbody').innerHTML = body; $('healthbody').dataset.k = body; }
  }
  $('healthfor').onclick = e => {
    const b = e.target.closest('[data-for]');
    if (!b || b.dataset.for === healthFor) return;
    healthFor = b.dataset.for; healthAsked = false;   // when the game began is only in all of it
    drawHealth();
  };
  $('healthbody').onpointermove = $('healthbody').onpointerdown = e => {
    const el = e.target.closest('.hgraph');
    for (const p of $('healthbody').querySelectorAll('.point')) if (!el || !el.contains(p)) p.innerHTML = '';
    if (!el || !healthView) return;
    const g = healthView.graphs.find(g => g.is === el.dataset.graph), s = el.firstElementChild, w = +s.getAttribute('width');
    s.querySelector('.point').innerHTML = HealthOf.said(g, healthView, w, HealthOf.nearest(g, healthView, w, e.clientX - s.getBoundingClientRect().left), healthClock);
  };
  // a finger that is lifted leaves its answer there
  $('healthbody').onpointerleave = e => { if (e.pointerType === 'mouse') for (const p of $('healthbody').querySelectorAll('.point')) p.innerHTML = ''; };
  addEventListener('resize', () => { if (health && local.page === 'engine' && !$('setup').hidden) drawHealth(); });

  function drawEngine() {
    $('engupdate').hidden = !S.update && !sending;
    drawHealth();
    FreeSoftware.draw($, S.update);   // free.js
    const s = engineSays(S.update || {});
    $('engtitle').textContent = s.title; $('engtitle').className = s.tone || '';
    $('engtext').textContent = s.text;
    $('engbar').hidden = s.bar === undefined; $('engbar').firstElementChild.style.width = `${(s.bar || 0) * 100}%`;
    for (const id of ['engfiles', 'engstop', 'englater', 'engok', 'enginstall']) $(id).hidden = !s.buttons.includes(id);
  }
  $('engfiles').onclick = () => $('engfile').click();
  $('engfile').onchange = () => {
    const f = $('engfile').files[0];
    $('engfile').value = '';
    if (!f || sending) return;
    const xhr = new XMLHttpRequest();
    sending = { xhr, done: 0 }; notSent = '';
    xhr.open('POST', '/update');
    if (paired) xhr.setRequestHeader('Authorization', `Bearer ${paired.token}`);
    xhr.upload.onprogress = e => { if (e.lengthComputable && sending) { sending.done = e.loaded / e.total; if (local.page === 'engine') drawEngine(); } };
    xhr.onloadend = () => {
      const stopped = !sending;
      sending = null;
      let r = {};
      try { r = JSON.parse(xhr.responseText); } catch (x) { /* broken off */ }
      // what the engine says of it itself goes before
      if (!stopped && !r.ok && !(S.update && S.update.state === 'refused')) notSent = r.error || 'send';
      render();
    };
    xhr.send(f);
    render();
  };
  $('engstop').onclick = () => { const s = sending; sending = null; if (s) s.xhr.abort(); render(); };
  $('englater').onclick = () => act('UPDATE LATER', tr('The update'));
  $('enginstall').onclick = () => act('UPDATE INSTALL', tr('The update'));
  $('engok').onclick = () => { if (notSent) notSent = ''; else local.updateSeen = updateKey(S.update); render(); };

  /** The site chosen here, while the engine has not heard of it: it does with the first section taken from it. */
  let siteHere = '';
  const fed = () => ['matchdata', 'gametime'].find(s => SITES[feedOf(S.match, S.ovr, s).adapter]);
  function shownSite() {
    if (fed()) siteHere = '';
    return siteHere || siteOf(S.match, S.ovr);
  }
  $('sites').addEventListener('click', e => {
    const b = e.target.closest('[data-site]');
    if (!b || b.dataset.site === shownSite()) return;
    S.games = null; $('gamelist').hidden = true;   // they are the other site's
    if (fed()) takeFrom(fed(), b.dataset.site);   // one section takes the other along
    else { siteHere = b.dataset.site; render(); }
  });
  // What feeds each section; a site with no game chosen: the day's games open to pick one.
  $('feeds').addEventListener('click', async e => {
    const b = e.target.closest('[data-feed]');
    if (!b) return;
    takeFrom(...b.dataset.feed.split(':'));
  });
  async function takeFrom(section, adapter) {
    const was = siteOf(S.match, S.ovr);
    const r = await act(`MATCH ${section.toUpperCase()} ${adapter.toUpperCase()}`, section === 'gametime' ? tr('Game time') : tr('Match data'));
    if (r && r.code === 501) toast(tr('Engine is built without {site}', { site: SITES[adapter] }));
    else if (r && r.ok && SITES[adapter] && (adapter !== was || !S.ovr.game)) openGames();
  }
  $('gamebtn').onclick = () => {
    const site = shownSite();
    if ($('gamelist').hidden && site !== siteOf(S.match, S.ovr)) {   // the engine would give the other site's games
      $('gamelist').hidden = false;
      $('gamelist').innerHTML = `<div class="msg2">${tr('First take the game time or the match data from {site}.', { site: SITES[site] })}</div>`;
    } else if ($('gamelist').hidden) openGames(); else $('gamelist').hidden = true; };
  async function openGames() {
    const gl = $('gamelist');
    gl.hidden = false;
    gl.innerHTML = `<div class="msg2">${tr('Reading today\'s games…')}</div>`;
    const r = await act('MATCH GAMES', tr('Games'), null, 10000).catch(() => null);   // the server may read the site for up to 8 s
    if (!r || !r.ok) { gl.innerHTML = `<div class="msg2">${r && r.code === 501 ? tr('Engine reads no game list (built without {site}).', { site: siteName() }) : tr('No game list ({why}).', { why: r ? r.code + ' ' + esc(r.text) : tr('not connected') })}</div>`; return; }
    try { S.games = JSON.parse(r.line); } catch (e) { S.games = []; }
    if (!S.games.length) { gl.innerHTML = `<div class="msg2">${tr('No games today.')}</div>`; return; }
    gl.innerHTML = S.games.map(g => `<button data-game="${esc(g.id)}" class="${g.id === S.ovr.game ? 'cur' : ''}"><span>${esc(g.time)}</span>
      <span>${esc(g.home)} – ${esc(g.away)}<small>${esc(g.league)} · ${esc(g.arena)}</small></span><span class="st ${g.status === 'live' ? 'live' : ''}">${{ live: tr('live'), final: tr('final'), later: tr('later') }[g.status] || esc(g.status)}</span></button>`).join('');
  }
  $('gamelist').addEventListener('click', e => {
    const b = e.target.closest('[data-game]');
    if (!b) return;
    $('gamelist').hidden = true;
    act(`MATCH GAME ${quote(b.dataset.game)}`, tr('Choose game'));
  });
  $('skin').addEventListener('click', e => {
    const b = e.target.closest('[data-skin]');
    if (!b) return;
    local.skin = b.dataset.skin; localStorage.setItem('rinkdj.skin', local.skin); render();
  });
  // When the sound is lost (#60): ask (the default) or switch to the standby at once, kept on this screen.
  $('standbyset').addEventListener('click', e => {
    const b = e.target.closest('[data-standby]');
    if (!b) return;
    local.standby = b.dataset.standby; localStorage.setItem('rinkdj.standby', local.standby); render();
  });
  // Pad text: Small, Medium or Large, kept on this screen (the pads' font sizes in style.css follow it).
  function padText(v) {
    if (!['small', 'medium', 'large'].includes(v)) v = 'medium';
    document.documentElement.dataset.padtext = v;
    for (const b of $('padtext').children) b.classList.toggle('on', b.dataset.padtext === v);
  }
  padText(localStorage.getItem('rinkdj.padText'));
  $('padtext').addEventListener('click', e => {
    const b = e.target.closest('[data-padtext]');
    if (!b) return;
    localStorage.setItem('rinkdj.padText', b.dataset.padtext); padText(b.dataset.padtext);
  });

  // Sound effects: each a lane of the second group with one sound that loops (#264), picked here.
  const sfxClips = () => S.clips.filter(c => /^sfx\//i.test(c.clip));
  let presetKey = '';
  function drawPresetSetup() {
    const pre = effectLanes(), sfx = sfxClips(), others = S.clips.filter(c => !/^sfx\//i.test(c.clip));
    const opts = sel => `<option value="">${tr('Pick a sound…')}</option><optgroup label="${tr('Sound effects')}">${sfx.map(c => `<option value="${esc(c.clip)}" ${c.clip === sel ? 'selected' : ''}>${esc(title(c.clip))} · ${mmss(c.length)}</option>`).join('')}</optgroup>
      <optgroup label="${tr('All songs')}">${others.map(c => `<option value="${esc(c.clip)}" ${c.clip === sel ? 'selected' : ''}>${esc(title(c.clip))} · ${mmss(c.length)}</option>`).join('')}</optgroup>`;
    const html = pre.length ? pre.map(x => {
      const clip = laneSound(x.lane), [ic, col] = lookOf(x.lane);
      return `<div class="srow prow"><span class="ic" style="color:${col}">${svg(ic, 26)}</span><div class="lbl"><b>${esc(x.lane.name)}</b><span>${clip ? esc(title(clip)) : tr('No sound set')}</span></div>
        <select class="txt" data-psound="${x.addr}">${opts(clip)}</select><button class="btnx danger" data-premove="${x.addr}">${tr('Remove')}</button></div>`;
    }).join('') : `<div class="srow"><div class="lbl"><span>${tr('No sound effects yet.')}</span></div></div>`;
    if (html !== presetKey) { $('presetlist').innerHTML = html; presetKey = html; }
    const pc = $('pclip'), want = opts(pc.value);
    if (pc.dataset.k !== want) { const v = pc.value; pc.innerHTML = want; pc.value = v; pc.dataset.k = want; }
    const used = new Set(pre.map(x => laneSound(x.lane)));
    const fresh = sfx.filter(c => !used.has(c.clip));
    $('pdefaults').hidden = !fresh.length;
    $('pdefaultstxt').textContent = tr(fresh.length === 1 ? '1 sound in the media folder\'s sfx folder: one shortcut each.' : '{n} sounds in the media folder\'s sfx folder: one shortcut each.', { n: fresh.length });
  }
  async function addPreset(name, clip) {
    const addr = nextEffectAddr(S.channels);
    if (!addr) { toast(tr('Engine has one bus only: see default.toml')); return false; }
    const r = await act(`LANE ADD ${addr} ${quote(name)} LOOP ON`, tr('Add sound effect'));
    if (!r || !r.ok) return false;
    const ch = S.channels[addr.split('-')[0]];
    (ch.layers = ch.layers || {})[addr.split('-')[1]] = { name, loop: true, played: [], waiting: [] };   // until the server's state comes
    if (clip) await act(cueOnLane(addr, clip), tr('Sound'));
    return true;
  }
  $('padd').onclick = async () => {
    const name = $('pname').value.trim(), clip = $('pclip').value;
    if (!name) { toast(tr('Give the sound effect a name')); return; }
    if (await addPreset(name, clip)) { $('pname').value = ''; $('pclip').value = ''; }
  };
  $('pfromsfx').onclick = async () => {
    const used = new Set(effectLanes().map(x => laneSound(x.lane)));
    for (const c of sfxClips().filter(c => !used.has(c.clip)).slice(0, 12)) if (!(await addPreset(title(c.clip), c.clip))) break;
  };
  $('presetlist').addEventListener('change', e => {
    const s = e.target.closest('[data-psound]');
    if (s && s.value) act(cueOnLane(s.dataset.psound, s.value), tr('Sound'));
  });
  $('presetlist').addEventListener('click', e => {
    const b = e.target.closest('[data-premove]');
    if (b) act(`LANE REMOVE ${b.dataset.premove}`, tr('Remove')).then(r => { if (r && r.code === 403) toast(tr('Stop it first: it is playing')); });
  });

  // ---------- Setup › Game type (#49): load one (a preview, then confirm), save this setup as one ----------
  // The game types shipped with the screen (gametypes/index.json), read once.
  const GT = { list: null, prev: null, busy: false, show: false };
  async function shippedGameTypes() {
    if (GT.list) return GT.list;
    try { GT.list = await (await fetch('gametypes/index.json')).json(); } catch (e) { GT.list = []; }
    render();
    return GT.list;
  }
  async function shippedGameType(file) {
    const r = await fetch('gametypes/' + encodeURIComponent(file));
    if (!r.ok) throw new Error(`${file}: ${r.status}`);
    return JSON.stringify(gameTypeIn(await r.json(), (GT.list || []).find(g => g.file === file), LANG));
  }
  const chip = (l, cls = '') => { const [ic, col] = lookOf(l); return `<span class="chip ${cls}"><span style="color:${esc(col)}">${svg(ic, 18)}</span>${esc(l.name)}</span>`; };
  /** Whether there is anything of a game that a new one takes away. */
  const gameBegun = () => { const m = S.match, [h, a] = scoreOf(m); return !!(S.ovr.game || h || a || m.period || m.clock); };
  let gtKey = '';
  function drawGameType() {
    if (!GT.list) shippedGameTypes();
    const all = lanes();
    const nowTxt = all.length ? `${S.session && S.session.name ? esc(S.session.name) + ' · ' : ''}${tr(all.length === 1 ? '1 shortcut' : '{n} shortcuts', { n: all.length })}` : tr('No shortcuts yet: load a game type.');
    const empty = !all.length;
    const list = (GT.list || []).map(g => ({ ...g, ...gameTypeWords(g, LANG) })).map(g => `<div class="srow"><div class="lbl"><b>${esc(g.name)}</b><span data-gtdesc="${esc(g.file)}">${esc(g.description || '')}</span></div>
      <button class="btnx ${empty && g.standard ? 'go' : ''}" data-gtload="${esc(g.file)}">${empty && g.standard ? tr('Load') : tr('Load…')}</button></div>`).join('')
      || `<div class="srow"><div class="lbl"><span>${GT.list ? tr('No game types came with OV DJ Web.') : tr('Reading the game types…')}</span></div></div>`;
    const p = GT.prev;
    let prev = '';
    if (p && p.error) prev = `<div class="prev bad"><div class="gh">${esc(p.title || tr('NOT LOADED'))}</div><div class="err">${esc(p.error)}</div><div class="acts"><button class="btnx" data-gtcancel>${tr('Close')}</button></div></div>`;
    else if (p && p.done) prev = `<div class="prev"><div class="gh">${tr('LOADED')}</div><h3>${esc(p.name)}</h3>${p.missing.length ? `<div class="miss">${tr(p.missing.length === 1 ? '1 song is not in this computer\'s music folder: it shows as missing on its shortcut.' : '{n} songs are not in this computer\'s music folder: they show as missing on their shortcuts.', { n: p.missing.length })}<small>${esc(p.missing.join(' · '))}</small></div>` : `<div class="d">${tr('Every song was found.')}</div>`}<div class="acts"><button class="btnx" data-gtcancel>${tr('Close')}</button></div></div>`;
    else if (p) prev = `<div class="prev"><div class="gh">${tr('LOAD THIS GAME TYPE?')}</div><h3>${esc(p.name)}</h3>${p.description ? `<div class="d">${esc(p.description)}</div>` : ''}
      <div class="gh">${tr('THE SHORTCUTS AFTER')}</div><div class="gt-now">${p.after.map(l => chip(l, 'add')).join('') || `<span class="d">${tr('None')}</span>`}</div>
      ${p.gone.length ? `<div class="gh">${tr('GONE')}</div><div class="gt-now">${all.filter(x => p.gone.includes(x.addr)).map(x => chip(x.lane, 'del')).join('')}</div>` : ''}
      ${p.missing.length ? `<div class="miss">${tr(p.missing.length === 1 ? '1 song is not in this computer\'s music folder: it will show as missing on its shortcut.' : '{n} songs are not in this computer\'s music folder: they will show as missing on their shortcuts.', { n: p.missing.length })}<small>${esc(p.missing.join(' · '))}</small></div>` : ''}
      ${all.length && gameBegun() ? `<div class="miss">${tr('It is a new game: the score, the clock and the game followed are cleared.')}</div>` : ''}
      ${p.mustStop ? `<div class="err">${tr('Stop the music first: a game type loads only while nothing plays.')}</div>` : ''}
      <div class="acts"><button class="btnx go" data-gtconfirm ${p.mustStop ? 'disabled' : ''}>${tr('Load {name}', { name: esc(p.name) })}</button><button class="btnx" data-gtcancel>${tr('Cancel')}</button></div></div>`;
    const html = prev + '\u0000' + nowTxt + '\u0000' + all.map(x => chip(x.lane)).join('') + '\u0000' + list;
    if (html !== gtKey) {
      gtKey = html;
      const [a, b, c, d] = html.split('\u0000');
      morph($('gtprev'), a); $('gtnowtxt').innerHTML = b; morph($('gtnow'), c); morph($('gtlist'), d);
    }
    if (GT.show) { GT.show = false; $('gtprev').scrollIntoView({ block: 'start' }); }
    if (!$('gtname').value && document.activeElement !== $('gtname')) $('gtname').value = (S.session && S.session.name) || '';
  }
  /** Draw what Load says, and have it in sight: on a phone it is far above the list it was pressed in (#903). */
  function showPreview() {
    GT.show = true;
    render();
  }
  /** The preview of a game type file's text: the server says what it would do (GAMETYPE CHECK), changing nothing. */
  async function previewGameType(text) {
    let gt;
    try { gt = JSON.parse(text); } catch (e) { GT.prev = { error: tr('Not a game type file: {why}', { why: e.message }) }; showPreview(); return; }
    // the desktop app's own part of its preset files (#88): never the server's
    if (gt && typeof gt === 'object') delete gt.client;
    const json = JSON.stringify(gt);
    const r = await act(`GAMETYPE CHECK ${json}`, tr('Game type'), null, 8000);
    if (!r) return;
    GT.prev = r.ok ? { ...gameTypePreview(gt, JSON.parse(r.line)), json } : { error: refusalReason(r) || `${r.code}` };
    showPreview();
  }
  /** Load it: every pad replaced, all or nothing. What the music folder lacks is listed. */
  async function loadGameType(json, name) {
    if (GT.busy) return;
    GT.busy = true;
    try {
      const r = await act(`GAMETYPE LOAD ${json}`, tr('Load game type'), null, 8000);
      if (!r) return;
      if (!r.ok) { GT.prev = { title: (name ? tr('{name} WAS NOT LOADED', { name }) : tr('THE GAME TYPE WAS NOT LOADED')).toUpperCase(), error: r.code === 403 && (r.refusal === 'gametype.stop_music' || /stop the music/.test(r.text)) ? tr('Stop the music first: a game type loads only while nothing plays.') : refusalReason(r) }; showPreview(); return; }
      const done = JSON.parse(r.line);
      const missing = (done.missing || []).map(m => m.title || m.clip);
      GT.prev = { done: true, name: done.name, missing };
      GT.show = true;
      toast(tr('{name} loaded', done));
      refresh();
    } finally { GT.busy = false; }
  }
  /** The standard game type in one click: straight away on a server with no pads, else through the preview. */
  async function loadStandard() {
    const list = await shippedGameTypes(), std = list.find(g => g.standard) || list[0];
    if (!std) { toast(tr('No standard game type came with OV DJ Web')); return; }
    const text = await shippedGameType(std.file).catch(() => null);
    if (!text) { toast(tr('The standard game type could not be read')); return; }
    if (!lanes().length) return loadGameType(JSON.stringify(JSON.parse(text)), std.name);
    local.view = 'setup'; local.page = 'gametype';
    return previewGameType(text);
  }
  document.addEventListener('click', async e => {
    if (e.target.closest('[data-loadstd]')) { loadStandard(); return; }
    const b = e.target.closest('[data-gtload]');
    if (b) {
      const g = (GT.list || []).find(x => x.file === b.dataset.gtload);
      if (g && g.standard && !lanes().length) { loadStandard(); return; }
      const text = await shippedGameType(b.dataset.gtload).catch(() => null);
      if (text) previewGameType(text); else toast(tr('That game type could not be read'));
      return;
    }
    if (e.target.closest('[data-gtconfirm]') && GT.prev && GT.prev.json) { loadGameType(GT.prev.json, GT.prev.name); return; }
    if (e.target.closest('[data-gtcancel]')) { GT.prev = null; render(); }
  });
  $('gtchoose').onclick = () => $('gtfile').click();
  $('gtfile').onchange = async () => {
    const f = $('gtfile').files[0];
    $('gtfile').value = '';
    if (f) previewGameType(await f.text());
  };
  /** Save: the server gives the lanes as a game type (GAMETYPE GET), and the browser keeps it as a file. */
  $('gtsave').onclick = async () => {
    const name = $('gtname').value.trim() || tr('My game type');
    const r = await act(`GAMETYPE GET ${quote(name)}`, tr('Save game type'));
    if (!r || !r.ok) return;
    const text = JSON.stringify(JSON.parse(r.line), null, 2) + '\n';
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
    a.download = gameTypeFile(name);
    document.body.appendChild(a); a.click(); a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 10000);
    toast(tr('Saved as {file}', { file: a.download }));
  };

  // ---------- Queue (#803): the shortcuts' songs as covers, as the desk's Set list under Covers ----------
  // A frame is what one press plays. A song is put on a shortcut, and a frame moved, by dragging it, or by a tap on it and one on the shortcut.
  const COVER = 64, STEP = 41;
  const LIFT_MS = 280;       // a finger rests so long on a cover before it follows: sooner it scrolls
  let planTab = 'lanes', planShown = 60, planFind = '';
  let planLink = null;       // a link in the library's field: {url, clips, says}; neither while it is looked up
  const LINK_MOST = 200;     // as many as Engine gives of one
  let picked = null;         // tapped: {addr, mix, clips, name}; addr '' is the library's
  let hand = null;           // under the finger: {what, x, y, on (dragged), addr, before, bin}
  let droppedAt = 0, planKey = '', songsKey = '', drawnMixes = {};
  const mixesAt = addr => { const x = lanes().find(l => l.addr === addr); return x ? laneMixes(x.lane) : []; };
  const mixesKey = mixes => mixes.map(m => m.st + m.songs.map(s => s.clip).join('>')).join('|');
  const laneName = addr => (lanes().find(l => l.addr === addr) || { lane: {} }).lane.name || tr('Shortcut');
  /** Is what is picked or dragged still where it was, and not playing? */
  const isThere = w => { if (!w.addr) return w.clips.every(c => c in S.clipLen || S.tracks[c]); const m = mixesAt(w.addr)[w.mix]; return !!m && m.st !== 'p' && m.songs.map(s => s.clip).join('>') === w.clips.join('>'); };
  const coversHtml = clips => { const step = clips.length > 4 ? COVER * .36 : STEP; return `<span class="pl-cov" style="width:${COVER + (clips.length - 1) * step}px">${clips.map((c, i) => `<i style="left:${i * step}px;z-index:${50 - i};${esc(art(c))}"></i>`).join('')}</span>`; };
  const allOf = n => n < LINK_MOST ? tr('All {n} songs', { n }) : tr('The first {n} songs', { n });
  function planWhat(el) {
    if (el.dataset.all) return planLink && planLink.clips ? { addr: '', mix: -1, all: true, clips: planLink.clips, name: allOf(planLink.clips.length) } : null;
    if (el.dataset.song) return { addr: '', mix: -1, clips: [el.dataset.song], name: title(el.dataset.song) };
    const addr = el.closest('[data-lane]').dataset.lane, mix = +el.dataset.mix, m = (drawnMixes[addr] || [])[mix];
    return m && m.st !== 'p' ? { addr, mix, clips: m.songs.map(s => s.clip), name: m.songs.map(s => title(s.clip)).join(' → ') } : null;
  }
  // How a shortcut plays (#822): the first row of the desk's switches (LaneModes.qml), in its words. [the lane's field and flag, icon, on, off]
  const MODES = () => [['auto', 'goeson', tr('Plays on by itself'), tr('Each song waits for a press')],
    ['shuffle', 'shuffle', tr('Shuffle is on: its songs come in any order'), tr('Shuffle: its songs in any order')],
    ['loop', 'loop', tr('Repeat is on: after the last song, the first'), tr('Repeat: after the last song, the first')]];
  const modesHtml = lane => `<span class="pl-modes">${MODES().map(([flag, icon, on, off]) => `<button data-mode="${flag}" class="${lane[flag] ? 'on' : ''}" aria-pressed="${!!lane[flag]}" aria-label="${esc(lane[flag] ? on : off)}" title="${esc(lane[flag] ? on : off)}">${svg(icon, 22)}</button>`).join('')}</span>`;
  /** A finger sees no tooltip: what it did is said. */
  function setMode(addr, flag) {
    const x = lanes().find(l => l.addr === addr), mode = MODES().find(m => m[0] === flag);
    if (!x || !mode) return;
    const on = !x.lane[flag], says = on ? mode[2] : flag === 'auto' ? mode[3] : flag === 'shuffle' ? tr('Shuffle is off') : tr('Repeat is off');
    act(`LANE SET ${addr} ${flag.toUpperCase()} ${on ? 'ON' : 'OFF'}`, tr('Shortcut')).then(r => { if (r && r.ok) toast(`${laneName(addr)}: ${says}`); });
  }
  function drawPlan() {
    if (hand && hand.on) return;   // nothing moves under the finger: drawn when it lets go
    if (picked && !isThere(picked)) picked = null;
    $('plan').dataset.tab = planTab;
    for (const b of $('plantabs').children) b.classList.toggle('on', b.dataset.tab === planTab);
    const all = lanes();
    const head = picked ? `<span class="pl-cov one"><i style="${esc(art(picked.clips[0]))}"></i></span><span class="pl-says"><b>${esc(picked.name)}</b><small>${tr('Now tap a shortcut')}</small></span>${
      picked.addr ? `<button class="btnx" data-take>${tr('Take away')}</button>` : ''}<button class="btnx" data-unpick>${tr('Cancel')}</button>`
      : `<span class="pl-says"><small class="far">${tr('Drag a song to a shortcut, or tap it and then the shortcut. One frame is one press, the coloured one is next.')}</small><small class="near">${
        planTab === 'lanes' ? tr('Tap a cover to move it or take it away. The coloured one is next.') : tr('Tap a song, and then the shortcut to put it on.')}</small></span>`;
    const key = JSON.stringify([coverRev, picked, planTab, all.map(x => [x.addr, x.lane.name, x.lane.icon, x.lane.color, x.lane.foreground && x.lane.foreground.paused, !!x.lane.auto, !!x.lane.shuffle, !!x.lane.loop, laneMixes(x.lane)])]);
    if (planKey !== key) {
      planKey = key;
      morph($('planbar'), head);
      drawnMixes = Object.fromEntries(all.map(x => [x.addr, laneMixes(x.lane)]));
      morph($('planlanes'), groupsOf(S.channels).map(g => {
        const of = all.filter(x => x.ch === g.ch);
        return !of.length ? '' : `<h3 data-key="pl-g${g.ch}">${esc(g.name)}</h3>` + of.map(x => {
          const mixes = drawnMixes[x.addr], n = mixes.reduce((k, m) => k + m.songs.length, 0), [icon, color] = lookOf(x.lane), name = esc(x.lane.name || tr('Shortcut')), seen = {};
          const here = !!picked && picked.addr === x.addr;
          const top = picked && !here ? `<button class="pl-head go" data-putin="${x.addr}">${esc(tr(picked.addr ? 'Move to {name}' : 'Add to {name}', { name: x.lane.name || tr('Shortcut') }))}</button>`
            : `<div class="pl-head">${svg(icon, 22)}<b>${name}</b><small>${n === 1 ? tr('1 song') : tr('{n} songs', { n })}</small>${modesHtml(x.lane)}</div>`;
          return `<section class="pl-lane" data-key="pl-${x.addr}" data-lane="${x.addr}" style="--c:${esc(color)}">${top}<div class="pl-strip">${mixes.map((m, i) => {
            const clips = m.songs.map(s => s.clip), id = clips.join('>'), says = m.songs.map(s => title(s.clip)).join(' → ');
            seen[id] = (seen[id] || 0) + 1;
            const sign = m.st === 'p' ? (x.lane.foreground && x.lane.foreground.paused ? tr('Paused') : x.lane.foreground ? tr('Playing') : tr('Covered')) : m.songs.some(s => s.missing) ? tr('Missing') : '';
            return `<button class="pl-fr st-${m.st}${here && picked.mix === i ? ' sel' : ''}" data-key="pl-${esc(id)}#${seen[id]}" data-mix="${i}" title="${esc(says)}"${here && picked.mix === i ? ' aria-pressed="true"' : ''}>${coversHtml(clips)}<span class="pl-name">${esc(says)}</span>${sign ? `<em class="${m.st === 'p' ? '' : 'miss'}">${sign}</em>` : ''}</button>`;
          }).join('') || `<span class="pl-none"><span class="far">${tr('Drag a song here')}</span><span class="near">${tr('No songs')}</span></span>`}</div></section>`;
        }).join('');
      }).join('') || `<p class="pl-none">${tr('No shortcuts set up yet')}</p>`);
    }
    drawSongs();
  }
  /** The library beside it: so many as fit first, and more as it is scrolled, since each has a cover to ask for. */
  function drawSongs() {
    const found = planLink ? (planLink.clips || []).map(clip => ({ clip, length: (S.tracks[clip] || {}).length })) : S.clips.filter(c => !planFind || `${c.clip} ${title(c.clip)}`.toLowerCase().includes(planFind));
    const chosen = picked && !picked.addr ? picked.all ? '*' : picked.clips[0] : '';
    const key = JSON.stringify([coverRev, planShown, planFind, planLink, chosen, S.clips.length, found.slice(0, planShown)]);
    // on a phone it is not in sight until it is opened, and asks for no covers
    if (songsKey === key || !$('plansongs').offsetParent) return;
    songsKey = key;
    const n = planLink ? found.length : 0;
    const all = n < 2 ? '' : `<button class="pl-all${chosen === '*' ? ' sel' : ''}" data-key="pl-all" data-all="1"><span>${found.slice(0, 4).map(c => `<i style="${esc(art(c.clip))}"></i>`).join('')}</span><span><b>${esc(allOf(n))}</b><small>${
      n < LINK_MOST ? tr('of the link, in its order') : tr('of the link: no more are taken')}</small></span></button>`;
    morph($('plansongs'), all + found.slice(0, planShown).map(({ clip, length }, i) => `<button class="pl-song${chosen === clip ? ' sel' : ''}" data-key="pl-s ${planLink ? i : ''} ${esc(clip)}" data-song="${esc(clip)}" title="${esc(clip)}"><i style="${esc(art(clip))}"></i><b>${esc(title(clip))}</b><small>${mmss(length)}</small></button>`).join('')
      || `<p class="pl-none">${planLink ? esc(planLink.says || tr('Looking up the link …')) : tr('No songs')}</p>`);
  }
  let linkTimer = 0;
  /** The songs of a link, when no more is written for a moment. */
  function lookUp(url) {
    if (planLink && planLink.url === url && (planLink.clips || planLink.asked)) return;   // it has its songs, or they are on their way
    clearTimeout(linkTimer);
    const mine = planLink = { url };
    linkTimer = setTimeout(async () => {
      mine.asked = true;
      try {
        const r = await send(`STREAMING LINK ${quote(url)}`);
        if (r.ok) {
          const of = JSON.parse(r.line);
          for (const t of of) S.tracks[t.clip] = t;
          mine.clips = of.map(t => t.clip);
        } else mine.says = linkSays(r, S.spotify);
      } catch (e) { mine.says = tr('{what}: not delivered', { what: tr('Link') }); }
      mine.asked = false;
      if (planLink === mine) drawSongs();
    }, 350);
  }
  /** All songs of a link on a shortcut, one after the other, until one is refused. */
  async function putAll(w, to, now, before) {
    let n = 0;
    toast(tr('{song}: on their way to {name}', { song: w.name, name: laneName(to) }));
    for (const cmd of planAddAll(w.clips, to, now, before)) {
      const r = await act(cmd, tr('Add'));
      if (!r || !r.ok) break;
      n++;
    }
    if (n === w.clips.length) toast(tr('{song}: now on {name}', { song: w.name, name: laneName(to) }));
    else setTimeout(() => toast(tr('{n} of {of} songs are on {name}', { n, of: w.clips.length, name: laneName(to) })), 3000);   // after why
  }
  /** Put what is picked or dragged on a shortcut, before its frame `before`. */
  function putOn(w, to, before) {
    const now = mixesAt(to);
    if (!isThere(w) || mixesKey(now) !== mixesKey(drawnMixes[to] || [])) { toast(tr('The shortcuts have just changed. Try again.')); return; }
    if (w.all) { putAll(w, to, now, before); return; }
    const cmd = w.addr ? planMove(w.addr, mixesAt(w.addr), w.mix, to, now, before) : planAdd(w.clips[0], to, now, before);
    if (cmd) act(cmd, w.addr ? tr('Move') : tr('Add')).then(r => { if (r && r.ok) toast(tr('{song}: now on {name}', { song: w.name, name: laneName(to) })); });
  }
  function takeAway(w) {
    if (!isThere(w)) { toast(tr('The shortcuts have just changed. Try again.')); return; }
    act(planTake(w.addr, mixesAt(w.addr), w.mix), tr('Take away')).then(r => { if (r && r.ok) toast(tr('{song}: taken off {name}', { song: w.name, name: laneName(w.addr) })); });
  }
  $('plan').addEventListener('click', e => {
    if (Date.now() - droppedAt < 400) return;   // the end of a drag is no tap
    const at = q => e.target.closest(q);
    let b;
    if ((b = at('#plantabs [data-tab]'))) planTab = b.dataset.tab;
    else if (at('[data-unpick]')) picked = null;
    else if (at('[data-take]')) { const w = picked; picked = null; if (w) takeAway(w); }
    else if ((b = at('[data-mode]'))) { setMode(b.closest('[data-lane]').dataset.lane, b.dataset.mode); return; }
    else if ((b = at('[data-putin]'))) { const w = picked; picked = null; if (w) putOn(w, b.dataset.putin, Infinity); }
    else if ((b = at('[data-song],[data-all],[data-mix]'))) {
      const w = planWhat(b), same = w && picked && picked.addr === w.addr && picked.mix === w.mix && !picked.all === !w.all && picked.clips[0] === w.clips[0];
      if (!w) toast(tr('It is playing: stop it first'));
      picked = same ? null : w;
      if (picked && !picked.addr) planTab = 'lanes';   // on a phone: the shortcuts, to choose among
    } else if (picked && (b = at('[data-lane]')) && b.dataset.lane !== picked.addr) { const w = picked; picked = null; putOn(w, b.dataset.lane, Infinity); }
    else return;
    render();
  });
  $('plan').addEventListener('keydown', e => {
    const f = e.key === 'Delete' && e.target.closest('[data-mix]'), w = f && planWhat(f);
    if (w) { picked = null; takeAway(w); render(); }
  });
  $('planfilter').oninput = e => {
    const text = e.target.value.trim(), link = isLink(text);
    if (picked && !picked.addr && (planLink || link)) { picked = null; render(); }   // what it was of is no longer shown
    planFind = link ? '' : text.toLowerCase();
    if (link) lookUp(text); else { clearTimeout(linkTimer); planLink = null; }
    planShown = 60; $('plansongs').scrollTop = 0; drawSongs();
  };
  $('plansongs').addEventListener('scroll', e => { const l = e.target; if (l.scrollTop + l.clientHeight > l.scrollHeight - 300 && planShown < (planLink ? (planLink.clips || []).length : S.clips.length)) { planShown += 60; drawSongs(); } }, { passive: true });
  function letGo() {
    if (!hand) return;
    clearTimeout(hand.timer);
    hand = null;
    $('planheld').hidden = true; $('planbin').hidden = true; $('planmark').hidden = true;
    for (const l of document.querySelectorAll('.pl-lane.aim,.pl-bin.aim,.pl-fr.lifted')) l.classList.remove('aim', 'lifted');
    render();
  }
  function liftUp() {
    clearTimeout(hand.timer);
    if (!isThere(hand.what)) return letGo();
    hand.on = true; picked = null;
    hand.el.classList.add('lifted');
    $('planheld').innerHTML = coversHtml(hand.what.all ? hand.what.clips.slice(0, 4) : hand.what.clips); $('planheld').hidden = false;
    $('planbin').hidden = !hand.what.addr;
    requestAnimationFrame(carry);
  }
  /** Each frame of a drag: near an edge the shortcuts scroll, and then where it would land. */
  function carry() {
    if (!hand || !hand.on) return;
    const pull = (at, from, to) => at < from + 50 ? -Math.min(1, (from + 50 - at) / 50) : at > to - 50 ? Math.min(1, (at - to + 50) / 50) : 0;
    const box = $('planlanes'), r = box.getBoundingClientRect(), { x, y } = hand;
    $('planheld').style.transform = `translate(${x + 8}px,${y - (hand.touch ? COVER + 16 : -8)}px)`;
    const under = document.elementFromPoint(x, y);
    const lane = under && under.closest('.pl-lane'), bin = !!(hand.what.addr && under && under.closest('#planbin'));
    if (x > r.left && !bin) box.scrollTop += 10 * pull(y, r.top, r.bottom);
    for (const l of document.querySelectorAll('.pl-lane.aim')) if (l !== lane) l.classList.remove('aim');
    $('planbin').classList.toggle('aim', bin);
    hand.bin = bin; hand.addr = lane ? lane.dataset.lane : null;
    if (lane) {
      lane.classList.add('aim');
      const strip = lane.querySelector('.pl-strip'), s = strip.getBoundingClientRect(), frames = [...strip.querySelectorAll('[data-mix]')];
      if (x > s.left) strip.scrollLeft += 10 * pull(x, s.left, s.right);
      const i = frames.findIndex(f => { const b = f.getBoundingClientRect(); return x <= b.left + b.width / 2; });
      hand.before = i < 0 ? frames.length : i;
      const f = frames[hand.before], b = (f || frames[frames.length - 1] || strip).getBoundingClientRect(), mark = $('planmark');
      const at = f ? b.left - 6 : frames.length ? b.right + 3 : s.left + 6;
      mark.hidden = at < s.left - 4 || at > s.right;
      mark.style.cssText = `left:${at}px;top:${s.top + 6}px;height:${s.height - 12}px`;
    } else $('planmark').hidden = true;
    requestAnimationFrame(carry);
  }
  $('plan').addEventListener('pointerdown', e => {
    const el = e.target.closest('[data-song],[data-all],[data-mix]');
    if (!e.isPrimary) return;
    letGo();   // one whose end was never told
    if (!el || e.button > 0) return;
    const what = planWhat(el);
    if (!what) return;
    hand = { what, el, id: e.pointerId, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY, touch: e.pointerType !== 'mouse', on: false, addr: null, bin: false };
    if (hand.touch) hand.timer = setTimeout(() => { if (hand && !hand.on) liftUp(); }, LIFT_MS);
  });
  addEventListener('pointermove', e => {
    if (!hand || e.pointerId !== hand.id) return;
    hand.x = e.clientX; hand.y = e.clientY;
    if (hand.on) return;
    const dx = Math.abs(hand.x - hand.x0), dy = Math.abs(hand.y - hand.y0);
    if (!hand.touch) { if (dx + dy > 6) liftUp(); }
    else if (!hand.what.addr && dx > 10 && dx > dy) liftUp();   // out of the library at once: that list goes up and down only
    else if (dx + dy > 12) letGo();   // it scrolls
  });
  addEventListener('pointerup', e => {
    if (!hand || e.pointerId !== hand.id) return;
    const { on, what, addr, before, bin } = hand;
    if (on) droppedAt = Date.now();
    letGo();
    if (!on) return;
    if (bin) takeAway(what); else if (addr) putOn(what, addr, before);
  });
  addEventListener('pointercancel', e => { if (hand && e.pointerId === hand.id) letGo(); });
  addEventListener('blur', () => letGo());
  $('plan').addEventListener('touchmove', e => { if (hand && hand.on && e.cancelable) e.preventDefault(); }, { passive: false });
  $('plan').addEventListener('contextmenu', e => { if (hand) e.preventDefault(); });

  // ---------- Media drawer ----------
  $('nav-songs').onclick = async () => {
    const d = $('drawer');
    d.hidden = !d.hidden;
    $('nav-songs').classList.toggle('on', !d.hidden);
    render();
    if (!d.hidden) { await loadClips(); drawDrawer(); }
  };
  $('dclose').onclick = () => { closeDrawer(); render(); };
  $('dlane').onchange = e => { local.lane = e.target.value; localStorage.setItem('rinkdj.songLane', local.lane); drawDrawer(); };
  $('dfilter').oninput = e => { local.filter = e.target.value.toLowerCase(); drawDrawer(); };
  $('dclips').addEventListener('click', e => { const b = e.target.closest('[data-add]'); if (b) act(addToLane(local.lane, b.dataset.add), tr('Add')); });
  $('dqueue').addEventListener('click', e => {
    const b = e.target.closest('[data-rm]'), x = b && lanes().find(y => y.addr === local.lane);
    if (!x) return;
    const n = entryNow(drawnUp, comingUp(x.lane), +b.dataset.rm);   // the lane may have gone on since it was drawn
    if (n) act(removeFromLane(local.lane, n), tr('Remove')); else toast(tr('The list has changed: nothing was removed.'));
  });
  // While a button in the lists is held down nothing is drawn there: rows that come or go would move it from under the finger, and the
  // press would be lost (#884). What has changed meanwhile is drawn after the click.
  let drawnUp = [], press = null, heldDown = 0, tooLong = false;   // press: what began it, the pointer's id or the space bar
  const drawIn = (ms, held) => { clearTimeout(heldDown); heldDown = setTimeout(() => { heldDown = 0; tooLong = !!held; if (!$('drawer').hidden) drawDrawer(); }, ms); };
  // by the space bar too, which presses when it is let go of; should the end never be told, after 5 s. Another song may stand there then, so
  // a press that lasts longer counts no more (#941). Only its own end ends it: not another key, or a second finger (#963).
  for (const id of ['dqueue', 'dclips']) {
    for (const begin of ['pointerdown', 'keydown']) $(id).addEventListener(begin, e => {
      if (e.repeat || e.key && e.key !== ' ' || !e.target.closest('button')) return;
      // a finger or the mouse that is still down goes on being the press; the first finger down is no second one, so the end of the one before was lost
      if (typeof press === 'number' && e.pointerId !== press && !e.isPrimary) return;
      tooLong = false;
      press = e.key || e.pointerId;
      drawIn(5000, true);
    });
    $(id).addEventListener('click', e => {
      if (!tooLong) return;
      if (press === null) tooLong = false;   // else the one that is still down has its click to come
      e.stopImmediatePropagation();
      toast(tr('Held down for too long: nothing was done.'));
    }, true);
  }
  for (const end of ['pointerup', 'pointercancel', 'keyup']) addEventListener(end, e => {
    if (press === null || (e.key || e.pointerId) !== press) return;
    press = null;
    if (heldDown) drawIn(50); else setTimeout(() => { if (press === null) tooLong = false; }, 500);   // the click comes first
  });

  // an end that is never told, as of what is let go of in another window, presses nothing, and the next press counts: the window is left with
  // the space bar down, or the mouse moves with no button down. A finger's is known when the next one comes (`isPrimary` above)
  const lostPress = () => { if (press === null) return; press = null; tooLong = false; if (heldDown) drawIn(50); };
  addEventListener('blur', () => { if (press === ' ') lostPress(); });   // the click of a pointer that is down still comes (#1010)
  addEventListener('pointermove', e => { if (e.pointerId === press && !e.buttons) lostPress(); });

  /** Under the lane chosen in the drawer: how long it is and what is left (RW-28). */
  function drawLaneTime() {
    if ($('drawer').hidden) return;
    const x = lanes().find(y => y.addr === local.lane);
    $('dtime').textContent = x ? laneTime(x.lane, laneRuns(x.lane) ? Date.now() - S.readAt : 0) : '';
  }
  function drawDrawer() {
    if (heldDown) return;
    const all = lanes();
    if (!all.find(x => x.addr === local.lane) && all.length) local.lane = all[0].addr;
    const sel = $('dlane');
    const opts = all.map(x => `<option value="${x.addr}" ${x.addr === local.lane ? 'selected' : ''}>${esc(x.lane.name || tr('Shortcut'))}</option>`).join('');
    if (sel.dataset.k !== opts) { sel.innerHTML = opts; sel.dataset.k = opts; }
    const x = all.find(y => y.addr === local.lane);
    const items = [];
    const named = clip => { const who = accountOf(clip, S.spotify); return esc(title(clip)) + (who ? ` <small>${esc(who)}</small>` : ''); };
    if (x) {
      const l = x.lane;
      if (l.foreground) items.push(`<li><span class="n">${l.foreground.paused ? tr('Paused') : tr('Playing')}</span><span>${named(l.foreground.clip)}</span></li>`);
      if (l.suspended) items.push(`<li><span class="n">${tr('Covered')}</span><span>${named(l.suspended.clip)}</span></li>`);
      const cued = !!(l.background && l.background.clip);
      drawnUp = comingUp(l);
      drawnUp.forEach((clip, i) => items.push(`<li><span class="n">${cued ? i || tr('Next##song') : i + 1}</span><span title="${esc(clip)}">${named(clip)}</span><button data-rm="${i + 1}">${tr('Remove')}</button></li>`));
    }
    drawLaneTime();
    // in place, and only when something has changed
    const put = (id, html) => { const key = local.lane + html; if (drawDrawer[id] !== key) { morph($(id), html); drawDrawer[id] = key; } };
    put('dqueue', items.join('') || `<li class="none">${tr('Nothing cued or coming up.')}</li>`);
    put('dclips', S.clips.filter(c => !local.filter || c.clip.toLowerCase().includes(local.filter))
      .map(c => `<li><span title="${esc(c.clip)}">${esc(title(c.clip))} <small>${esc(c.clip)}</small></span><small>${mmss(c.length)}</small><button data-add="${esc(c.clip)}">+ ${tr('Add')}</button></li>`).join(''));
  }

  setInterval(() => { if (S.up) tick(); else drawSheetHead(); }, 250);
  // The line-up has no event: read it again every 30 s while a game is followed (the server re-reads OVR's page).
  setInterval(() => { if (S.up && sheetOn() && S.ovr.game) loadRoster(); }, 30000);
  render();
  if (paired) takeHere();
  claimName().then(() => { if (!elsewhere) connect(); });
}
