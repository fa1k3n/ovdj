// RinkDJ's first RCP screen: the in-game view and the OVR prompter, over RCP on a WebSocket.
// It draws only from the server's state (SUBSCRIBE, INFO, MATCH LOG) and its events, never from its own presses.
'use strict';

// ---------- RCP lines (as rcp/src/line.rs) ----------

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
        try { body = JSON.parse(line); } catch (e) { console.warn('RCP: bad event JSON', w.name, line); return; }
        this.onEvent(w.name, body);
      } else if (w.kind === 'one') {
        this.want = null; w.r.line = line; this.onReply(w.r);
      } else if (line === '') {
        this.want = null; this.onReply(w.r);
      } else w.r.list.push(line);
      return;
    }
    const m = /^(?:RES (\S+) )?(\d{3})(?: (.*))?$/.exec(line);
    if (!m) { console.warn('RCP: unexpected line', line); return; }
    const code = +m[2], rest = m[3] || '';
    if (code === 101 && !m[1]) { this.want = { kind: 'event', name: rest.trim() }; return; }
    const r = { req: m[1] || null, code, name: rest.split(' ')[0], ok: code < 300, text: rest, line: null, list: [] };
    if (code === 201 || code === 400) this.want = { kind: 'one', r };
    else if (code === 200) this.want = { kind: 'list', r };
    else this.onReply(r);
  }
}

// ---------- operator rules, kept apart so the unit test can check them ----------

/** New game: the session loaded, fresh (its music, Played cleared, 0–0, no OVR game); else a new one (lanes kept, emptied). */
function newGameCommand(session) {
  return session && session.name ? `SESSION LOAD ${quote(session.name)} FRESH` : 'SESSION NEW';
}

/**
 * Whether a command that was not delivered is sent again by itself after a reconnect. Only read marks: they are
 * idempotent and nothing goes wrong when they land late. Music commands (PLAY, STOP, PAUSE, DUCK…) are time-bound:
 * a goal song 20 s late is worse than none, so their button says "not delivered" and the operator presses again.
 */
function resendsItself(cmd) {
  return /^MATCH (UN)?READ /.test(cmd);
}

/**
 * The lanes that sound or are covered, as `ch-layer`, the lowest layer first on each channel. Stop music and Stop
 * now stop them one by one in this order: a covered lane is gone before the lane above it stops, so it never comes
 * back for a moment in between (a STOP takes one lane, as in CasparCG).
 */
function stoppableLanes(channels) {
  const out = [];
  for (const c of Object.keys(channels).sort((a, b) => a - b)) {
    const layers = (channels[c] && channels[c].layers) || {};
    for (const l of Object.keys(layers).sort((a, b) => a - b)) if (layers[l].foreground || layers[l].suspended) out.push(`${c}-${l}`);
  }
  return out;
}

/** Stop now: every sounding or covered lane at once, no fade (a wrong song is cut at once, crowd sound effects on channel 2 too). */
function stopNowCommands(channels) {
  return stoppableLanes(channels).map(a => `STOP ${a} MIX 0`);
}

/** How long the server remembers a reply to a REQ id (60 s); a resend within it keeps the id, so it runs once. */
const REMEMBER_MS = 55000;

// Stop and Announce act on every channel: music can play on any lane, crowd sound effects included (channel 2).
/** Is any channel ducked? `channels` is the state's channel map. */
function anyDucked(channels) {
  return Object.values(channels).some(c => c && c.duck !== undefined && c.duck < 0.999);
}
/** The commands for the Announce button: duck every channel to `pct` %, or bring every channel back. */
function announceCommands(channels, pct) {
  const all = Object.keys(channels);
  return anyDucked(channels) ? all.map(c => `MIXER ${c} DUCK 1.0 800`) : all.map(c => `MIXER ${c} DUCK ${(pct / 100).toFixed(2)} 300`);
}
/** STOP commands once each, a lane's first one kept, the lowest layer first on each channel. */
function stopOrder(cmds) {
  const lane = c => c.split(' ')[1].split('-').map(Number);
  const seen = new Set(), out = [];
  for (const c of cmds) { const a = c.split(' ')[1]; if (!seen.has(a)) { seen.add(a); out.push(c); } }
  return out.sort((x, y) => { const [a, b] = [lane(x), lane(y)]; return a[0] - b[0] || a[1] - b[1]; });
}

/** The commands for Stop music: fade out every sounding or covered lane, the lowest first (as a tap on a playing pad does). */
function stopCommands(channels) {
  return stoppableLanes(channels).map(a => `STOP ${a} MIX 800`);
}

/** Songs drawer: add a song to a lane (the first is the cue, later ones wait behind it). */
function addToLane(lane, clip) {
  return `LOADBG ${lane} ${quote(clip)}`;
}
/** Songs drawer: take entry n off a lane (1 is the cue, 2… wait behind it). */
function removeFromLane(lane, n) {
  return `CLEAR ${lane} ${n}`;
}

/** What a tap on a pad sends: a playing pad stops (fading as Stop music does); any other starts or resumes. */
function padCommand(state, addr) {
  return state === 'playing' ? `STOP ${addr} MIX 800` : `PLAY ${addr}`;
}

if (typeof module !== 'undefined') { module.exports = { split, quote, Framer, anyDucked, announceCommands, stopCommands, padCommand, newGameCommand, resendsItself, stopNowCommands, stoppableLanes, stopOrder, addToLane, removeFromLane }; }
if (typeof document === 'undefined') { /* loaded by the unit test */ } else main();

function main() {
  // ---------- state, from the server only ----------
  const S = {
    up: false,
    channels: {},          // channel → {duck, layers: {n: lane}, output}
    match: {},             // MATCH INFO object, merged with MATCHINFO events
    matchAt: Date.now(),   // when the match's clock was last given
    ovr: {},               // {game, polling, connected, last_update}
    events: new Map(),     // id → MATCH event, kept in the order given
    seen: new Map(),       // id → assist count first seen, for "ASSIST ADDED"
    pos: {},               // "1-60" → {pos, at, length, running}
    duck: {},              // channel → the DUCK level last given in a MIXER event (INFO gives the level mid-fade)
    clips: [],
    games: null,
  };
  const local = {
    hidden: localStorage.getItem('rinkdj.ovrHidden') === '1',
    duck: +(localStorage.getItem('rinkdj.duck') || 20),
    lastGame: localStorage.getItem('rinkdj.lastGame') || null,
    lane: localStorage.getItem('rinkdj.songLane') || '1-60',
    hold: null,            // {id, t0}
    filter: '',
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
    const bc = new BroadcastChannel('rinkdj.names'), base = NAME, taken = new Set();
    let mine = null;
    bc.onmessage = e => {
      if (e.data.ask && e.data.ask === mine) bc.postMessage({ have: mine });
      if (e.data.have) taken.add(e.data.have);
    };
    for (let i = 1; ; i++) {
      const n = i === 1 ? base : `${base}-${i}`;
      bc.postMessage({ ask: n });
      await new Promise(r => setTimeout(r, 150));
      if (!taken.has(n)) { mine = NAME = n; return; }
    }
  }
  // A screen on another computer is paired once: the server's token, under the name it was paired with.
  let paired = null;
  try { paired = JSON.parse(localStorage.getItem('rinkdj.pairing') || 'null'); } catch (e) { /* none */ }
  let access = null;   // full, readonly or none, as HELLO said
  let pairing = false; // the pairing view is up: the connection is fine, the screen just may not act yet

  // ---------- connection ----------
  // A PING every 2 s. Nothing heard for 4 s (a PONG 2 s late), or no connection within 4 s: the connection is
  // dropped, "Offline — reconnecting" shows, and the screen connects again, says HELLO and SUBSCRIBEs again.
  const PING_MS = 2000, SILENT_MS = 4000, OPEN_MS = 4000, LATE_MS = 3000;
  let ws = null, backoff = 500, reqN = 0, refreshTimer = null, heard = 0, opened = 0, wasUp = false, retry = null;
  const pending = new Map();
  const ND = new Map();       // button key → {id, cmd, at}: a press whose reply did not come
  const resend = [];          // {id, cmd, at}: idempotent commands to send again after a reconnect
  // REQ ids new for each page load: the server remembers a screen's replies by its name for 60 s, so after a
  // reload "w1" would get the old page's reply.
  const REQ = 'w' + Math.random().toString(36).slice(2, 8) + '-';
  const framer = new Framer(onReply, onEvent);

  function connect() {
    retry = null;
    const proto = location.protocol === 'https:' ? 'wss' : 'ws';
    const sock = ws = new WebSocket(`${proto}://${location.host}/rcp`);
    framer.buf = ''; framer.want = null;
    opened = Date.now(); heard = 0;
    sock.onopen = () => {
      heard = Date.now();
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
    for (const p of pending.values()) p.rej(new Error('disconnected'));
    pending.clear();
    render();
    if (!retry) { retry = setTimeout(connect, backoff); backoff = Math.min(backoff * 2, 4000); }
  }

  setInterval(() => {
    if (!ws) return;
    if (ws.readyState === 1 && heard) send('PING').catch(() => {});
  }, PING_MS);
  setInterval(() => {
    if (!ws) return;
    if (ws.readyState !== 1 && Date.now() - opened > OPEN_MS) drop();
    else if (ws.readyState === 1 && heard && Date.now() - heard > SILENT_MS) drop();
  }, 250);

  /** Say who this screen is; a screen the server does not know from another computer pairs first. */
  async function start() {
    try {
      const h = await send(`HELLO 0.1 ${quote(paired ? paired.name : NAME)}` + (paired ? ` TOKEN ${paired.token}` : ''));
      // The server forgot this screen (UNPAIR): pair again.
      if (h.code === 503) { forgetLocally(); return showPair(); }
      access = 'full';
      try { access = JSON.parse(h.line).access || 'full'; } catch (e) { /* an older server */ }
      if (access === 'none') return showPair();
      $('pairview').hidden = true;
      const st = await send('SUBSCRIBE');
      S.duck = {};
      // The state as the server has it now, nothing kept from before: the game may have changed meanwhile.
      resetMatch();
      if (st.line) applyState(JSON.parse(st.line));
      await loadLog();
      pairing = false;
      S.up = true; wasUp = true; backoff = 500;
      render();
      for (const r of resend.splice(0)) if (Date.now() - r.at < REMEMBER_MS) send(r.cmd, r.id).catch(() => {});
    } catch (e) { console.warn('RCP: start failed', e); drop(); }
  }

  // ---------- pairing (setup: shown only on a screen the server does not know yet) ----------
  function showPair() {
    backoff = 500;
    pairing = true; render();   // the connection stays and keeps its PING; no "Offline" banner over the pairing view
    const v = $('pairview');
    if (v.hidden) {
      v.hidden = false;
      $('pairerr').textContent = '';
      $('pairgo').disabled = false;
      $('pin').value = '';
      $('pin').focus();
    }
  }
  function forgetLocally() { paired = null; localStorage.removeItem('rinkdj.pairing'); }
  $('pin').oninput = e => { e.target.value = e.target.value.replace(/\D/g, '').slice(0, 6); };
  $('pairform').onsubmit = async e => {
    e.preventDefault();
    const pin = $('pin').value, name = $('pairname').value.trim();
    const err = $('pairerr');
    if (!/^\d{6}$/.test(pin)) { err.textContent = 'The PIN has 6 digits.'; return; }
    if (!name) { err.textContent = 'Give this screen a name, such as "Bench tablet".'; return; }
    $('pairgo').disabled = true;
    try {
      const r = await send(`PAIR ${pin} ${quote(name)}${$('pairro').checked ? ' READONLY' : ''}`);
      if (r.code === 201) {
        const p = JSON.parse(r.line);
        paired = { name: p.name, token: p.token };
        localStorage.setItem('rinkdj.pairing', JSON.stringify(paired));
        err.textContent = '';
        await start();
      } else if (r.code === 503) err.textContent = 'Too many wrong PINs. Wait for the next PIN on the RinkDJ computer (at most 5 minutes).';
      else err.textContent = 'Wrong PIN. It changes every 5 minutes and after each pairing: check the RinkDJ computer.';
    } catch (x) { err.textContent = 'Not connected to RinkDJ. Trying again…'; }
    $('pairgo').disabled = false;
  };

  // The corner menu: pair another screen (its PIN), forget this one.
  $('menubtn').onclick = () => {
    const m = $('menu');
    m.hidden = !m.hidden;
    $('pinout').hidden = true;
    $('forget').hidden = !paired;
    $('pairother').hidden = access !== 'full';
  };
  $('pairother').onclick = async () => {
    const out = $('pinout');
    out.hidden = false;
    out.textContent = 'Asking RinkDJ…';
    try {
      const r = await send('PAIR');
      const p = r.code === 201 ? JSON.parse(r.line) : null;
      const mins = p ? Math.max(1, Math.ceil(p.seconds / 60)) : 0;
      out.innerHTML = !p ? 'Only a paired screen can show the PIN.'
        : p.pin ? `Type this PIN on the new screen<b>${esc(p.pin)}</b>Good for ${mins} min, and for one screen.`
          : `Pairing is closed after wrong PINs. A new PIN in ${mins} min.`;
    } catch (x) { out.textContent = 'Not connected.'; }
  };
  $('forget').onclick = async () => {
    if (!paired) return;
    try { await send(`UNPAIR ${quote(paired.name)}`); } catch (x) { /* forgotten here anyway */ }
    forgetLocally();
    location.reload();
  };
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
   * server's 60 s), so if the first did arrive it does not run twice. Music commands are never resent by
   * themselves (see resendsItself).
   */
  async function act(cmd, what, key, wait = LATE_MS) {
    const old = key && ND.get(key);
    const again = old && old.cmd === cmd && Date.now() - old.at < REMEMBER_MS;
    const id = again ? old.id : REQ + (++reqN);
    const at = again ? old.at : Date.now();
    if (key) { ND.delete(key); render(); }
    const late = () => {
      if (key) { ND.set(key, { id, cmd, at }); render(); } else toast(`${what || cmd}: not delivered`);
      if (resendsItself(cmd) && !resend.some(r => r.id === id)) resend.push({ id, cmd, at });
    };
    const t = setTimeout(late, wait);
    try {
      const r = await send(cmd, id);
      clearTimeout(t);
      if (key && ND.get(key)?.id === id) { ND.delete(key); render(); }
      if (r.code === 503) { toast(access === 'readonly' ? 'This screen is view only' : 'Not allowed: this screen is not paired'); return r; }
      if (!r.ok) toast(r.code === 404 && cmd.startsWith('PLAY') ? `${what}: nothing cued` : `${what || cmd}: ${r.code} ${r.text}`);
      return r;
    } catch (e) { clearTimeout(t); late(); return null; }
  }

  function onReply(r) {
    if (r.req && resend.length) { const i = resend.findIndex(x => x.id === r.req); if (i >= 0) resend.splice(i, 1); }
    const p = r.req && pending.get(r.req);
    if (!p) return;
    pending.delete(r.req);
    p.res(r);
  }

  async function loadLog() {
    const r = await send('MATCH LOG');
    if (!r.ok) return;
    const list = [];
    for (const l of r.list) { try { list.push(JSON.parse(l)); } catch (e) { /* skip */ } }
    setEvents(list);
  }

  function setEvents(list) {
    S.events = new Map();
    for (const e of list) if (!e.removed) { S.events.set(e.id, e); if (!S.seen.has(e.id)) S.seen.set(e.id, assists(e)); }
  }
  const assists = e => (e.details && Array.isArray(e.details.assists)) ? e.details.assists.length : 0;

  function applyState(st) {
    if (st.channels) {
      S.channels = st.channels;
      for (const [c, d] of Object.entries(S.duck)) if (S.channels[c]) S.channels[c].duck = d;
      const now = Date.now();
      S.pos = {};
      for (const [c, ch] of Object.entries(S.channels)) {
        for (const [l, lane] of Object.entries(ch.layers || {})) {
          const fg = lane.foreground || lane.suspended;
          if (fg) S.pos[`${c}-${l}`] = { pos: fg.position || 0, at: now, length: fg.length || 0, running: !!lane.foreground && !lane.foreground.paused };
        }
      }
    }
    if (st.match) applyMatch(st.match, true);
    if ('session' in st) S.session = st.session;
  }

  /** Forget everything of the game followed: events, teams, score, clock, penalties, read marks, OVR's link. */
  function resetMatch() {
    S.match = {};
    S.matchAt = Date.now();
    S.ovr = {};
    S.events = new Map();
    S.seen = new Map();
    local.hold = null;
    local.edit = null;   // a score correction was for the old game
  }

  function applyMatch(m, full) {
    S.match = full ? { ...m } : { ...S.match, ...m };
    if ('clock' in m) S.matchAt = Date.now();
    // OVR's link: in the match as an object, or as fields of the match.
    const o = (m.ovr && typeof m.ovr === 'object') ? m.ovr : m;
    for (const k of ['game', 'polling', 'connected', 'last_update']) if (k in o) S.ovr[k] = o[k];
    if (!('connected' in o) && typeof m.ovr === 'boolean') S.ovr.connected = m.ovr;
    if (!('last_update' in o) && 'updated' in m) S.ovr.last_update = m.updated;
    if (Array.isArray(m.events)) setEvents(m.events);
  }

  function onEvent(name, b) {
    switch (name) {
      case 'TIME': {
        const p = S.pos[b.layer] || (S.pos[b.layer] = { length: 0 });
        p.pos = b.position; p.at = Date.now(); p.running = true;
        return;   // the tick draws it
      }
      case 'MATCH': {
        if (b.removed) S.events.delete(b.id);
        else {
          if (!S.seen.has(b.id)) S.seen.set(b.id, assists(b));
          S.events.set(b.id, { ...S.events.get(b.id), ...b });
        }
        renderOvr(true);
        return;
      }
      case 'MATCHINFO': applyMatch(b, false); if (local.edit && !editing) local.edit = scoreDraft(); render(); return;
      case 'SESSION': S.session = { name: b.name, modified: b.modified }; return;
      case 'STATE': S.duck = {}; applyState(b); render(); return;   // after a new game or a session loaded
      // Another game is followed: drop the old one, take the new one's whole state.
      case 'MATCHGAME': resetMatch(); applyMatch(b, true); renderOvr(true); render(); return;
      case 'OVR': for (const k of ['game', 'polling', 'connected', 'last_update']) if (k in b) S.ovr[k] = b[k]; render(); return;
      case 'OUTPUT': {
        const ch = S.channels[b.channel];
        if (ch) ch.output = { state: b.output, error: b.error };
        render();
        return;
      }
      case 'MIXER': {
        const ch = S.channels[b.channel];
        if (b.property === 'DUCK' && b.layer === undefined) { S.duck[b.channel] = b.level; if (ch) ch.duck = b.level; render(); }
        else refresh();
        return;
      }
      default: refresh();   // PLAY, LOADBG, WAITING, END, SUSPEND, RESUME, PAUSE, …: read the lanes again
    }
  }

  /** Many events come at once (an END, a LOADBG, a WAITING): read the state once after them. */
  function refresh() {
    clearTimeout(refreshTimer);
    refreshTimer = setTimeout(async () => {
      try {
        const r = await send('INFO');
        if (r.ok && r.line) { const st = JSON.parse(r.line); applyState({ channels: st.channels }); render(); }
      } catch (e) { /* reconnect reads it all */ }
    }, 40);
  }

  // ---------- helpers ----------
  const mmss = ms => { const s = Math.max(0, Math.round(ms / 1000)); return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`; };
  const secs = t => { if (!t) return null; const m = /^(\d+):(\d\d)$/.exec(t); return m ? +m[1] * 60 + +m[2] : null; };
  const title = clip => {
    if (!clip) return '';
    const base = clip.replace(/^spotify:.*/, 'Spotify track').split('/').pop().replace(/\.[a-z0-9]{2,4}$/i, '').replace(/[-_]+/g, ' ').trim();
    return base.charAt(0).toUpperCase() + base.slice(1);
  };
  const teamCode = t => (t && typeof t === 'object') ? (t.code || t.name || '') : (t || '');
  const scoreOf = m => {
    const s = m.score;
    if (Array.isArray(s)) return [s[0], s[1]];
    if (s && typeof s === 'object') return [s.home, s.away];
    return [0, 0];
  };
  const posNow = a => {
    const p = S.pos[a];
    if (!p) return 0;
    return p.pos + (p.running ? Date.now() - p.at : 0);
  };
  function lanes() {
    const out = [];
    for (const [c, ch] of Object.entries(S.channels)) {
      for (const [l, lane] of Object.entries(ch.layers || {})) out.push({ addr: `${c}-${l}`, ch: +c, layer: +l, lane });
    }
    return out.sort((a, b) => a.ch - b.ch || b.layer - a.layer);
  }
  function laneView(x) {
    const { lane } = x;
    if (lane.foreground && !lane.foreground.paused) return { st: 'playing', clip: lane.foreground.clip, label: 'Playing' };
    if (lane.foreground && lane.foreground.paused) return { st: 'suspended', clip: lane.foreground.clip, label: 'Paused' };
    if (lane.suspended) return { st: 'suspended', clip: lane.suspended.clip, label: 'Covered' };
    if (lane.background && lane.background.clip) return { st: 'cued', clip: lane.background.clip, label: 'Cued' };
    if (lane.waiting && lane.waiting.length) return { st: 'cued', clip: lane.waiting[0].clip, label: 'Queued' };
    return { st: 'empty', clip: null, label: 'Empty' };
  }
  let toastT;
  function toast(t) { const el = $('toast'); el.textContent = t; el.classList.add('on'); clearTimeout(toastT); toastT = setTimeout(() => el.classList.remove('on'), 2600); }

  // ---------- drawing ----------
  let frame = 0;
  function render() { if (!frame) frame = requestAnimationFrame(() => { frame = 0; draw(); }); }

  function draw() {
    document.body.classList.toggle('hidden', local.hidden);
    $('down').hidden = S.up || pairing;
    document.body.classList.toggle('offline', !S.up);
    $('down').textContent = wasUp ? 'Offline — reconnecting… The screen shows what it last knew.' : 'Connecting to RinkDJ… The screen shows what it last knew.';
    const conn = $('conn');
    conn.textContent = S.up ? '● Connected' : wasUp ? '○ Offline' : '○ Connecting…';
    conn.className = 'conn' + (S.up ? ' ok' : '');
    drawSound();
    drawPads();
    drawAnn();
    drawEdit();
    drawNewGame();
    renderOvr(false);
    if (!$('drawer').hidden) drawDrawer();
    tick();
    const nd = [...ND.keys()];
    for (const el of document.querySelectorAll('[data-key]')) {
      const k = el.dataset.key;
      el.classList.toggle('undelivered', nd.some(x => x === k || x.startsWith(k + '#')));
    }
  }

  function drawSound() {
    let bad = null, any = null;
    for (const [c, ch] of Object.entries(S.channels)) {
      const o = ch.output; if (!o) continue;
      any = any || o.state;
      if ((o.state === 'missing' || o.state === 'lost') && !bad) bad = { c, ...o };
    }
    const el = $('sound');
    el.hidden = !bad || !S.up;
    if (bad) el.textContent = (bad.state === 'lost' ? 'Sound output lost' : 'No sound output found') + (bad.error ? ` — ${bad.error}` : ' — trying again');
    const ss = $('soundstate');
    ss.textContent = bad ? (bad.state === 'lost' ? 'Lost' : 'Missing') : any === 'ok' ? 'Online' : any === 'off' ? 'Off' : '–';
    ss.className = bad ? 'bad' : any === 'ok' ? 'ok' : 'mute';
  }

  function padHtml(x, cls) {
    const v = laneView(x);
    // A playing pad says that a tap stops it; the song's title stays in the now-playing card.
    const sub = v.st === 'playing' ? '<small class="tapstop">■ Tap to stop</small>' : `<small>${esc(v.clip ? title(v.clip) : 'Nothing cued')}</small>`;
    return `<button class="card pad ${cls || ''} ${v.st}" data-play="${x.addr}" data-st="${v.st}" data-key="pad:${x.addr}">
      <span class="fill"></span><span class="st">${esc(v.label)} <span class="left" data-left="${v.st === 'playing' || v.st === 'suspended' ? x.addr : ''}"></span></span>
      <b>${esc(x.lane.name || x.addr)}</b>${sub}</button>`;
  }

  function drawPads() {
    const all = lanes();
    const ch1 = all.filter(x => x.ch === 1 && x.layer > 10);   // goal, penalty, power play, break music: the main pads
    const rest = all.filter(x => !ch1.includes(x));             // intermission, sound effects: the side column
    $('pads').innerHTML = ch1.map((x, i) => padHtml(x, i === 0 ? 'big' : '')).join('');
    $('sidepads').innerHTML = rest.map(x => padHtml(x)).join('');
    // A pad marked "not delivered" whose tap would now send something else: its state changed (the press did
    // land, its reply was lost, or another screen acted), so the mark goes.
    for (const x of all) {
      const nd = ND.get(`pad:${x.addr}`);
      if (nd && nd.cmd !== padCommand(laneView(x).st, x.addr)) ND.delete(`pad:${x.addr}`);
    }
  }

  function drawAnn() {
    const on = anyDucked(S.channels);
    const duck = Math.min(1, ...Object.values(S.channels).map(c => c.duck ?? 1));
    const a = $('ann');
    a.classList.toggle('on', on);
    a.innerHTML = on ? `<b>Announcing</b>Music at ${Math.round(duck * 100)}%. Tap to bring it back` : `<b>Announce</b>Tap to lower the music to ${local.duck}%`;
    $('duck').value = local.duck;
    $('duckpct').textContent = local.duck + '%';
  }

  function drawScore() {
    const m = S.match;
    const [h, a] = scoreOf(m);
    const home = teamCode(m.home) || 'HOME', away = teamCode(m.away) || 'AWAY';
    // The game clock is the total time (mm:ss); shown within the period.
    let clock = m.clock || '––:––';
    const per = m.period;
    const c = secs(m.clock);
    if (c !== null) {
      const start = per === 'OT' ? 60 * 60 : (typeof per === 'number' && per > 1 ? (per - 1) * 20 * 60 : 0);
      clock = mmss((c - (c >= start ? start : 0)) * 1000);
    }
    const perTxt = m.final ? 'Final' : per === 'OT' ? 'Overtime' : per ? `Period ${per}` : 'Not started';
    const src = S.ovr.connected ? ' · from OVR' : '';
    // Running penalties, counted down here between updates.
    const gone = (Date.now() - S.matchAt) / 1000;
    const now = secs(m.clock);
    const pens = { home: [], away: [] };
    for (const p of (m.penalties || [])) {
      const end = secs(p.end);
      let left = end !== null && now !== null ? end - now : (p.minutes || 2) * 60;
      left -= gone;
      if (left <= 0) continue;
      (pens[p.side] || pens.home).push(`<span class="pen">${p.number ? '#' + esc(p.number) : 'Bench'} · ${mmss(left * 1000)}</span>`);
    }
    const pp = side => (pens[side].length < pens[side === 'home' ? 'away' : 'home'].length) ? '<span class="pen pp">POWER PLAY</span>' : '';
    const html = `<div class="side2 l">${pp('home')}${pens.home.join('')}</div>
      <span class="t">${esc(home)}</span><span class="n">${h ?? 0}</span>
      <div class="clk"><small>${perTxt}${src}</small>${esc(clock)}</div>
      <span class="n">${a ?? 0}</span><span class="t">${esc(away)}</span>
      <div class="side2">${pens.away.join('')}${pp('away')}</div>`;
    if (html !== lastScore) { $('score').innerHTML = html; lastScore = html; }   // only when it changed, so a tap is not lost
  }
  let lastScore = '';

  /** Now playing: the top lane with a song playing or paused, and its Pause or Resume (never a toggle: the
   * button sends what it says, so two screens pressing at once agree). Drawn in place, so a press is not lost. */
  function drawNow() {
    const all = lanes();
    const top = all.find(x => x.lane.foreground && !x.lane.foreground.paused) || all.find(x => x.lane.foreground);
    const pz = $('pz');
    $('npcover').className = 'cover' + (top ? '' : ' idle');
    if (!top) {
      $('nptitle').className = 'idle'; $('nptitle').textContent = 'Nothing playing';
      $('npbar').style.width = '0'; $('nptm').textContent = '';
      pz.hidden = true;
      return;
    }
    const fg = top.lane.foreground;
    const pos = posNow(top.addr), len = fg.length || S.pos[top.addr]?.length || 0;
    $('nptitle').className = '';
    $('nptitle').innerHTML = `${esc(title(fg.clip))}<span>${esc(top.lane.name || top.addr)}${fg.paused ? ' · Paused' : ''}</span>`;
    $('npbar').style.width = (len ? Math.min(100, pos / len * 100) : 0) + '%';
    $('nptm').textContent = `${mmss(pos)} / ${mmss(len)}`;
    pz.hidden = false;
    pz.textContent = fg.paused ? '▶ Resume' : '❚❚ Pause';
    pz.dataset.cmd = `${fg.paused ? 'RESUME' : 'PAUSE'} ${top.addr}`;
  }

  // ---------- the score by hand (only while OVR is not connected: then the score is OVR's) ----------
  let editing = 0;   // corrections sent and not answered yet
  const scoreDraft = () => { const [h, a] = scoreOf(S.match); return { home: h ?? 0, away: a ?? 0 }; };
  function drawEdit() {
    const el = $('scoreedit');
    el.hidden = !local.edit;
    if (!local.edit) return;
    if (S.ovr.connected) {
      el.innerHTML = `<p>The score comes from OVR while OVR is connected, so it can't be changed here.</p><button class="btn" data-edit="close">Close</button>`;
      return;
    }
    const m = S.match, row = side => `<div class="er"><span>${esc(teamCode(m[side]) || side.toUpperCase())}</span>
      <button class="pm" data-edit="${side}:-1" data-key="score:${side}:-">−</button><b>${local.edit[side]}</b><button class="pm" data-edit="${side}:1" data-key="score:${side}:+">+</button></div>`;
    el.innerHTML = `${row('home')}${row('away')}<button class="btn" data-edit="close">Done</button>`;
  }

  // ---------- New game: two presses ----------
  const ARM_MS = 4000;
  function drawNewGame() {
    const b = $('newgame'), armed = Date.now() - local.armed < ARM_MS;
    b.classList.toggle('armed', armed);
    b.innerHTML = armed ? 'Press again<small>New game: 0–0</small>' : 'New game';
  }

  /** What changes by the second: clocks, progress, "updated N s ago", the hold bar. */
  function tick() {
    drawScore();
    drawNow();
    for (const el of document.querySelectorAll('[data-left]')) {
      const a = el.dataset.left;
      if (!a) { el.textContent = ''; continue; }
      const p = S.pos[a], pos = posNow(a), len = p ? p.length : 0;
      el.textContent = len ? '· ' + mmss(len - pos) + ' left' : '';
      const pad = el.closest('.pad'), fill = pad.querySelector('.fill');
      if (pad.classList.contains('playing') && len) fill.style.width = Math.min(100, pos / len * 100) + '%';
    }
    drawOvrHead();
    if (local.hold) {
      const row = document.querySelector(`.row[data-id="${CSS.escape(local.hold.id)}"]`);
      const f = Math.min(1, (Date.now() - local.hold.t0) / 3000);
      if (row) row.querySelector('.hold').style.width = (f * 100) + '%';
      if (f >= 1) { const id = local.hold.id; local.hold = null; act(`MATCH UNREAD ${quote(id)}`, 'Undo'); }
    }
  }

  function drawOvrHead() {
    const o = S.ovr, m = S.match;
    const polling = o.polling ?? (o.game != null);
    const live = $('ovrlive');
    const state = !polling ? 'off' : o.connected ? 'live' : 'wait';
    live.innerHTML = `<span class="d ${state === 'live' ? '' : state}"></span>${state === 'live' ? 'OVR LIVE' : state === 'wait' ? 'OVR WAITING' : 'OVR OFF'}`;
    const g = (S.games || []).find(x => x.id === o.game);
    const parts = [];
    if (m.home || m.away) parts.push(`${teamCode(m.home)} – ${teamCode(m.away)}`);
    if (g && g.league) parts.push(g.league);
    if (o.game) parts.push(`match ${o.game}`);
    if (o.last_update) {
      const t = new Date(o.last_update.replace(' ', 'T'));
      const ago = Math.max(0, Math.round((Date.now() - t) / 1000));
      if (!isNaN(ago)) parts.push(`updated ${ago < 120 ? ago + ' s' : Math.round(ago / 60) + ' min'} ago`);
    }
    if (!parts.length) parts.push('no game chosen');
    $('ovrmeta').textContent = parts.join(' · ');
    const p = $('poller');
    p.classList.toggle('on', !!polling);
    $('pollertxt').textContent = polling ? 'On' : 'Off';
    const unread = [...S.events.values()].filter(e => !e.read).length;
    $('unread').textContent = `${unread} not read`;
    const chip = $('ovrchip');
    chip.hidden = !local.hidden;
    chip.innerHTML = polling
      ? `<span class="d ${state === 'live' ? '' : state}"></span>OVR ${state === 'live' ? 'live' : 'waiting'}<span class="cnt">${unread}</span><span class="mute">Show</span>`
      : `<span class="d off"></span>OVR off<span class="mute">Show</span>`;
  }

  const TYPES = { goal: 'GOAL', penalty: 'PENALTY', timeout: 'TIMEOUT', gk_in: 'GK IN', gk_out: 'GK OUT', other: 'OTHER' };
  const player = p => p ? `#${esc(p.number)} ${esc([p.first, p.last].filter(Boolean).join(' '))}` : '';

  function rowHtml(e, next) {
    const d = e.details || {};
    let who = '';
    if (e.type === 'goal') {
      who = player(d.scorer);
      if (d.assists && d.assists.length) who += ` <em>ass ${d.assists.map(player).join(', ')}</em>`;
      if (d.situation && d.situation !== 'EQ') who += `<span class="tag">${esc(d.situation)}</span>`;
    } else if (e.type === 'penalty') {
      who = (d.player ? player(d.player) : 'Team penalty') + ` <em>${esc([d.penalty || (d.minutes ? d.minutes + ' min' : ''), d.reason].filter(Boolean).join(', '))}</em>`;
    } else if (d.player) who = player(d.player);
    else if (e.type === 'other' && d.text) who = `<em>${esc(d.text)}</em>`;
    if (e.changed) {
      const added = e.type === 'goal' && assists(e) > (S.seen.get(e.id) ?? assists(e));
      who += `<span class="tag ch">${added ? 'ASSIST ADDED' : 'CHANGED'}</span>`;
    }
    const cls = ['row', e.read ? 'read' : '', next ? 'next' : ''].join(' ');
    return `<div class="${cls}" data-id="${esc(e.id)}"><span class="hold"></span><span>${esc(e.clock || '')}</span><span class="ty">${TYPES[e.type] || esc(String(e.type).toUpperCase())}</span><span>${esc(e.team || '')}</span><span class="who">${who}</span></div>`;
  }

  let lastCount = 0;
  function renderOvr(scroll) {
    const rows = $('rows');
    const list = [...S.events.values()];
    const atBottom = rows.scrollTop + rows.clientHeight >= rows.scrollHeight - 8;
    const first = list.find(e => !e.read);
    rows.innerHTML = list.length ? list.map(e => rowHtml(e, e === first)).join('')
      : `<div class="empty-rows">${S.ovr.game ? 'No events yet.' : 'Pick a game to follow its events on OVR.'}</div>`;
    if ((scroll && atBottom) || list.length !== lastCount) rows.scrollTop = rows.scrollHeight;
    lastCount = list.length;
    drawOvrHead();
  }

  // ---------- presses ----------
  document.addEventListener('click', e => {
    const pad = e.target.closest('[data-play]');
    if (pad) {
      act(padCommand(pad.dataset.st, pad.dataset.play), `${pad.querySelector('b').textContent}`, pad.dataset.key).then(r => { if (r && !r.ok) { pad.classList.remove('flash'); void pad.offsetWidth; pad.classList.add('flash'); } });
      return;
    }
    if (!e.target.closest('.games')) $('gamelist').hidden = true;
    if (local.edit && !e.target.closest('#scoreedit, #score')) { local.edit = null; render(); }
  });
  // Every channel (one command each, each with its own mark on the one button).
  const markOf = (key, c) => `${key}#${c.split(' ')[1]}`;
  $('ann').onclick = () => { for (const c of announceCommands(S.channels, local.duck)) act(c, 'Announce', markOf('ann', c)); };
  $('duck').oninput = e => { local.duck = +e.target.value; localStorage.setItem('rinkdj.duck', local.duck); $('duckpct').textContent = local.duck + '%'; drawAnn(); };
  /** A press again sends a button's undelivered commands again too (same REQ id), even for lanes that stopped since. */
  const withUndelivered = (key, cmds) => stopOrder([...[...ND].filter(([k]) => k.startsWith(key + '#')).map(([, v]) => v.cmd), ...cmds]);
  $('stop').onclick = () => { for (const c of withUndelivered('stop', stopCommands(S.channels))) act(c, 'Stop music', markOf('stop', c)); };
  $('stopnow').onclick = () => { for (const c of withUndelivered('stopnow', stopNowCommands(S.channels))) act(c, 'Stop now', markOf('stopnow', c)); };
  $('pz').onclick = e => { const c = e.currentTarget.dataset.cmd; if (c) act(c, c.startsWith('PAUSE') ? 'Pause' : 'Resume', 'pause'); };
  $('newgame').onclick = async () => {
    if (Date.now() - local.armed >= ARM_MS) {
      local.armed = Date.now(); render();
      setTimeout(render, ARM_MS + 50);
      return;
    }
    local.armed = 0; render();
    const r = await act(newGameCommand(S.session), 'New game', 'newgame');
    if (r && r.code === 403) toast('Stop the music first, then press New game');
    else if (r && r.ok) toast('New game: 0–0');
  };
  $('score').onclick = () => { local.edit = local.edit ? null : scoreDraft(); render(); };
  $('scoreedit').addEventListener('click', async e => {
    const b = e.target.closest('[data-edit]');
    if (!b) return;
    if (b.dataset.edit === 'close') { local.edit = null; render(); return; }
    const [side, d] = b.dataset.edit.split(':');
    const n = Math.max(0, local.edit[side] + +d);
    if (n === local.edit[side]) return;
    local.edit[side] = n; render();
    editing++;
    const r = await act(`MATCH SET ${side.toUpperCase()} ${n}`, 'Score', b.dataset.key).finally(() => editing--);
    if (r && r.code === 403) toast('OVR is connected: the score comes from OVR');
    if (r && local.edit && !editing) { local.edit = scoreDraft(); render(); }
  });
  $('hide').onclick = () => { local.hidden = true; localStorage.setItem('rinkdj.ovrHidden', '1'); render(); };
  $('ovrchip').onclick = () => { local.hidden = false; localStorage.setItem('rinkdj.ovrHidden', '0'); render(); };
  $('poller').onclick = () => {
    const polling = S.ovr.polling ?? (S.ovr.game != null);
    if (polling) return act('MATCH GAME OFF');
    const g = S.ovr.game || local.lastGame;
    if (g) act(`MATCH GAME ${quote(g)}`); else openGames();
  };
  $('gamebtn').onclick = () => { if ($('gamelist').hidden) openGames(); else $('gamelist').hidden = true; };

  async function openGames() {
    const gl = $('gamelist');
    gl.hidden = false;
    gl.innerHTML = '<div class="msg">Reading today\'s games…</div>';
    const r = await act('MATCH GAMES', 'Games', null, 10000).catch(() => null);   // the server may read the site for up to 8 s
    if (!r || !r.ok) { gl.innerHTML = `<div class="msg">${r && r.code === 501 ? 'This server reads no game list (built without OVR).' : `No game list (${r ? r.code + ' ' + r.text : 'not connected'}).`}</div>`; return; }
    try { S.games = JSON.parse(r.line); } catch (e) { S.games = []; }
    if (!S.games.length) { gl.innerHTML = '<div class="msg">No games today.</div>'; return; }
    gl.innerHTML = S.games.map(g => `<button data-game="${esc(g.id)}" class="${g.id === S.ovr.game ? 'cur' : ''}"><span>${esc(g.time)}</span>
      <span>${esc(g.home)} – ${esc(g.away)}<small>${esc(g.league)} · ${esc(g.arena)}</small></span><span class="st ${g.status === 'live' ? 'live' : ''}">${esc(g.status)}</span></button>`).join('');
  }
  $('gamelist').addEventListener('click', e => {
    const b = e.target.closest('[data-game]');
    if (!b) return;
    local.lastGame = b.dataset.game; localStorage.setItem('rinkdj.lastGame', local.lastGame);
    $('gamelist').hidden = true;
    act(`MATCH GAME ${quote(b.dataset.game)}`, 'Follow game');
  });

  // Prompter rows: a click marks read; holding a read row 3 s marks it unread (letting go early cancels).
  const rowsEl = $('rows');
  rowsEl.addEventListener('pointerdown', e => {
    const row = e.target.closest('.row');
    if (!row) return;
    const ev = S.events.get(row.dataset.id);
    if (ev && ev.read) { local.hold = { id: ev.id, t0: Date.now() }; row.classList.add('holding'); }
  });
  const endHold = () => {
    if (!local.hold) return;
    const row = document.querySelector(`.row[data-id="${CSS.escape(local.hold.id)}"]`);
    if (row) row.querySelector('.hold').style.width = '0';
    local.hold = null;
  };
  rowsEl.addEventListener('pointerup', endHold);
  rowsEl.addEventListener('pointerleave', endHold);
  rowsEl.addEventListener('pointercancel', endHold);
  rowsEl.addEventListener('click', e => {
    const row = e.target.closest('.row');
    if (!row) return;
    const ev = S.events.get(row.dataset.id);
    if (ev && !ev.read) act(`MATCH READ ${quote(ev.id)}`, 'Mark read');
  });

  // ---------- songs drawer ----------
  $('nav-songs').onclick = async () => {
    const d = $('drawer');
    d.hidden = !d.hidden;
    $('nav-songs').classList.toggle('on', !d.hidden);
    $('nav-game').classList.toggle('on', d.hidden);
    if (!d.hidden) {
      const r = await act('CLS', 'Library').catch(() => null);
      if (r && r.ok) S.clips = r.list.map(l => split(l) || []).filter(p => p.length).map(p => ({ clip: p[0], length: +p[1] || 0 }));
      drawDrawer();
    }
  };
  $('nav-game').onclick = $('dclose').onclick = () => { $('drawer').hidden = true; $('nav-songs').classList.remove('on'); $('nav-game').classList.add('on'); };
  $('dlane').onchange = e => { local.lane = e.target.value; localStorage.setItem('rinkdj.songLane', local.lane); drawDrawer(); };
  $('dfilter').oninput = e => { local.filter = e.target.value.toLowerCase(); drawDrawer(); };
  $('dclips').addEventListener('click', e => { const b = e.target.closest('[data-add]'); if (b) act(addToLane(local.lane, b.dataset.add), 'Add'); });
  $('dqueue').addEventListener('click', e => { const b = e.target.closest('[data-rm]'); if (b) act(removeFromLane(local.lane, b.dataset.rm), 'Remove'); });

  function drawDrawer() {
    const all = lanes();
    if (!all.find(x => x.addr === local.lane) && all.length) local.lane = all[0].addr;
    const sel = $('dlane');
    sel.innerHTML = all.map(x => `<option value="${x.addr}" ${x.addr === local.lane ? 'selected' : ''}>${esc(x.lane.name || x.addr)} (${x.addr})</option>`).join('');
    const x = all.find(y => y.addr === local.lane);
    const items = [];
    if (x) {
      const l = x.lane;
      if (l.foreground) items.push(`<li><span class="n">${l.foreground.paused ? 'Paused' : 'Playing'}</span><span>${esc(title(l.foreground.clip))}</span></li>`);
      if (l.suspended) items.push(`<li><span class="n">Covered</span><span>${esc(title(l.suspended.clip))}</span></li>`);
      // Entry 1 is the cue, 2… wait behind it (CLEAR lane n takes entry n off).
      if (l.background && l.background.clip) items.push(`<li><span class="n">Cued</span><span>${esc(title(l.background.clip))}</span><button data-rm="1">Remove</button></li>`);
      (l.waiting || []).forEach((q, i) => items.push(`<li><span class="n">${i + 1}</span><span title="${esc(q.clip)}">${esc(title(q.clip))}</span><button data-rm="${i + 2}">Remove</button></li>`));
    }
    $('dqueue').innerHTML = items.join('') || '<li class="none">Nothing cued or queued.</li>';
    $('dclips').innerHTML = S.clips.filter(c => !local.filter || c.clip.toLowerCase().includes(local.filter))
      .map(c => `<li><span title="${esc(c.clip)}">${esc(title(c.clip))} <small>${esc(c.clip)}</small></span><small>${mmss(c.length)}</small><button data-add="${esc(c.clip)}">+ Add</button></li>`).join('');
  }

  setInterval(() => { if (S.up) tick(); else drawOvrHead(); }, 250);
  render();
  claimName().then(connect);
}
