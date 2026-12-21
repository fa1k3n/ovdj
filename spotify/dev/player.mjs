// The player page's script (src/player.html) with a made-up Spotify: node spotify/dev/player.mjs
import assert from "node:assert";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const html = readFileSync(new URL("../src/player.html", import.meta.url), "utf8");
const script = html.slice(html.indexOf("<script>") + 8, html.lastIndexOf("</script>"));
const A = "spotify:track:a", B = "spotify:track:b";
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

// `answers`: the status of each request to the Web API, in turn (200 after the last); `slow`: ms each takes
async function page({ answers = [], slow = 5 } = {}) {
  const t = { requests: [], said: [], state: null, calls: [] };
  const el = () => ({ childNodes: [], prepend() {}, set textContent(_) {} });
  class Player {
    addListener(name, f) { if (name === "ready") t.ready = f; if (name === "player_state_changed") t.changed = f; }
    connect() {}
    async getCurrentState() { return t.state && { ...t.state }; }
    async pause() { t.calls.push("pause"); if (t.state) t.state.paused = true; }
    async resume() { t.calls.push("resume"); if (t.state) t.state.paused = false; }
    async seek(ms) { t.calls.push(`seek ${ms}`); await wait(5); if (!t.stuck) t.state.position = ms; }
  }
  class Socket {
    constructor() { this.readyState = 1; t.ws = this; }
    send(x) { const m = JSON.parse(x); t.said.push(m); if (m.ev === "token") setTimeout(() => t.tell({ op: "token", token: "T" })); }
  }
  const window = {};
  t.tell = (m) => t.ws.onmessage({ data: JSON.stringify(m) });
  vm.runInNewContext(script, {
    window, location: { host: "x", search: "?key=k" }, URLSearchParams, setTimeout, clearTimeout, setInterval, clearInterval, performance, Promise, WebSocket: Socket,
    document: { getElementById: el, createElement: el, head: { appendChild() {} } }, Spotify: { Player },
    fetch: async (_url, o) => {
      const body = JSON.parse(o.body), status = answers.shift() || 200;
      t.requests.push(body);
      await wait(slow);
      if (status === 200) t.state = { track_window: { current_track: { uri: body.uris[0] } }, position: body.position_ms, paused: false, loading: false };
      if (status === 200) t.changed({ ...t.state });
      return { ok: status === 200, status, text: async () => "no", headers: { get: () => (status === 429 ? "0.02" : null) } };
    },
  });
  window.onSpotifyWebPlaybackSDKReady();
  t.ready({ device_id: "D" });
  t.load = (uri, ms, play) => t.tell({ op: "load", uri, ms, play });
  t.loaded = () => t.said.filter((m) => m.ev === "loaded").length;
  t.errors = () => t.said.filter((m) => m.ev === "error");
  return t;
}

// a cue, then its start point moved: one request, the rest in the player
let p = await page();
p.load(A, 40000, false);
await wait(60);
assert(p.state.paused && p.requests.length === 1);
for (const ms of [39500, 39000, 38500]) p.load(A, ms, false);
await wait(120);
assert.equal(p.requests.length, 1, "no more requests");
assert(p.state.position === 38500 && p.state.paused);
p.load(A, 20000, true);
await wait(80);
assert(p.state.position === 20000 && !p.state.paused && p.requests.length === 1);
// another track is a request
p.load(B, 1000, true);
await wait(60);
assert(p.requests.length === 2 && p.requests[1].uris[0] === B && p.loaded() === 4);

// a player that does not move is asked the long way
p = await page();
p.load(A, 0, false);
await wait(60);
p.stuck = true;
p.load(A, 9000, true);
await wait(700);
assert(p.requests.length === 2 && p.state.position === 9000 && !p.state.paused);

// PLAY while its cue still loads: it plays, and is not paused again
p = await page({ slow: 40 });
p.load(A, 0, false);
await wait(10);
p.tell({ op: "resume" });
await wait(120);
assert(!p.state.paused, "plays");
// and STOP while it loads: silent
p = await page({ slow: 40 });
p.load(A, 0, true);
await wait(10);
p.tell({ op: "pause" });
await wait(120);
assert.equal(p.loaded(), 0);

// too many requests: again, then it plays; refused every time: it fails
p = await page({ answers: [429, 429] });
p.load(A, 0, true);
await wait(150);
assert(p.requests.length === 3 && p.errors().length === 0 && !p.state.paused);
p = await page({ answers: [429, 429, 429] });
p.load(A, 0, true);
await wait(150);
assert(p.requests.length === 3 && p.errors().length === 1);

console.log("spotify player page: seek, resume while loading, too many requests ok");
process.exit(0);
