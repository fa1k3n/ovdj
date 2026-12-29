#!/usr/bin/env node
// A browser with a made-up Spotify, for the engine to start as its player (OVDJ_BROWSER, #591): it runs the engine's own player page, and its
// player sounds a tone where the page's sound goes. $FAKE_SPOTIFY is a file with how the network is:
//   up               all is well
//   not_ready        the internet is gone, and the player says so, as Spotify's documentation has it ("not_ready")
//   playback_error   the same, and the player says that the track failed ("playback_error")
// What was fetched before plays on for BUFFER ms.
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const BUFFER = 3000, RATE = 44100;
const url = new URL(process.argv.at(-1));
const net = () => readFileSync(process.env.FAKE_SPOTIFY, "utf8").trim();
const html = await (await fetch(url)).text();
const script = html.slice(html.indexOf("<script>") + 8, html.lastIndexOf("</script>"));

const on = {};
let state = null, began = 0, pacat = null, dry = false;
const tell = (name, x) => on[name] && on[name](x);
const position = () => (state.paused || dry ? state.position : state.position + performance.now() - began);
const now = () => state && { ...state, position: position() };

function sound() {
  const wanted = state && !state.paused && !dry;
  if (wanted && !pacat) {
    pacat = spawn("pacat", ["--playback", "--raw", "--format=s16le", `--rate=${RATE}`, "--channels=1", "--latency-msec=50"], { stdio: ["pipe", "ignore", "ignore"] });
    pacat.stdin.on("error", () => {});
    let i = 0;
    const part = () => {
      const b = Buffer.alloc(RATE / 25 * 2);
      for (let n = 0; n < b.length / 2; n++) b.writeInt16LE(Math.round(8000 * Math.sin(i++ / 12)), n * 2);
      return b;
    };
    const p = pacat;
    p.feed = setInterval(() => p.stdin.write(part()), 40);
    p.stdin.write(part());
  } else if (!wanted && pacat) {
    clearInterval(pacat.feed);
    pacat.kill();
    pacat = null;
  }
}

function set(change) {
  if (state) state = { ...now(), ...change };
  began = performance.now();
  sound();
  tell("player_state_changed", now());
}

class Player {
  addListener(name, f) { on[name] = f; }
  connect() { setTimeout(() => net() === "up" && tell("ready", { device_id: "D" }), 200); }
  async getCurrentState() { return now(); }
  async pause() { set({ paused: true }); }
  async resume() { set({ paused: false }); }
  async seek(ms) { set({ position: ms }); }
}

let was = "up", drops = null;
setInterval(() => {
  const is = net();
  if (is === was) return;
  [was] = [is];
  clearTimeout(drops);
  if (is === "up") {
    dry = false;
    // the player registers again by itself; what had stopped does not go on
    if (state) set({ paused: true });
    tell("ready", { device_id: "D" });
    return;
  }
  if (is === "not_ready") tell("not_ready", { device_id: "D" });
  drops = setTimeout(() => {
    if (!state || state.paused) return;
    state = { ...now(), loading: true };
    dry = true;
    sound();
    if (is === "playback_error") tell("playback_error", { message: "Failed to load the track" });
  }, BUFFER);
}, 50);

const el = () => ({ childNodes: [], prepend() {} });
const window = {};
vm.runInNewContext(script, {
  window, location: { host: url.host, search: url.search }, URLSearchParams, setTimeout, clearTimeout, setInterval, clearInterval, performance, Promise, AbortSignal, WebSocket, console,
  document: { getElementById: el, createElement: el, head: { appendChild() {} } }, Spotify: { Player },
  fetch: async (_url, o) => {
    if (net() !== "up") throw new TypeError("NetworkError when attempting to fetch resource.");
    const { uris, position_ms } = JSON.parse(o.body);
    setTimeout(() => {
      state = { track_window: { current_track: { uri: uris[0] } }, position: position_ms, paused: false, loading: false };
      dry = false;
      set({});
    }, 150);
    return { ok: true, status: 204, text: async () => "", headers: { get: () => null } };
  },
});
process.on("unhandledRejection", (e) => console.error("the page did not catch:", String(e)));
window.onSpotifyWebPlaybackSDKReady();
for (const s of ["SIGTERM", "SIGINT"]) process.on(s, () => { if (pacat) pacat.kill(); process.exit(0); });
