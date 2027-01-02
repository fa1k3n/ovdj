// The arena's sound: when it is gone (#915), and what is heard, drawn in In-game (#844), from the topic SPECTRUM (ovcp/OVCP.md): the landscape and the round level
// meter, as OV DJ Desktop's landscape.cpp and levelmeter.cpp have them. Pure but for the canvas: app.js asks for the topic,
// says when it is, and where to draw.
'use strict';

const SoundOf = (() => {
  const ROWS = 44, BANDS = 56, EVERY = 40;
  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));

  // ---------- the landscape: the newest sound is the line in front, and those before it move away and fade ----------
  const ramp = (green, yellow, red) => {   // by level: green, yellow, red
    const stops = [[0, green], [.26, green], [.42, yellow], [.54, yellow], [.70, red], [1.01, red]], t = new Uint8Array(303);
    for (let i = 0; i <= 100; i++) {
      let k = 0;
      while (i / 100 >= stops[k + 1][0]) k++;
      const f = (i / 100 - stops[k][0]) / (stops[k + 1][0] - stops[k][0]);
      for (let c = 0; c < 3; c++) t[i * 3 + c] = stops[k][1][c] + (stops[k + 1][1][c] - stops[k][1][c]) * f;
    }
    return t;
  };
  const DARK = ramp([74, 208, 122], [240, 201, 74], [255, 84, 72]), LIGHT = ramp([16, 112, 62], [176, 104, 0], [196, 24, 20]);
  // the ends of a line go down to the ground
  const ENDS = Float32Array.from({ length: BANDS }, (_, i) => Math.sin(Math.PI / 2 * Math.min(1, i / 3)) * Math.sin(Math.PI / 2 * Math.min(1, (BANDS - 1 - i) / 4)));

  class Landscape {
    constructor() { this.rows = Array.from({ length: ROWS }, () => new Uint8Array(BANDS)); this.heard = new Map(); this.moving = false; }
    /** A channel's levels came, 0 to 99. */
    hear(channel, bands) {
      if (!Array.isArray(bands) || bands.length !== BANDS) return;
      this.heard.set(channel, { bands, age: 0 });
      this.moving = true;
    }
    /** A step: the loudest of the channels becomes the line in front. `moving` is false once all is flat. */
    step() {
      const row = this.rows.pop().fill(0);
      // a level that is not renewed is over (the engine or the network is gone)
      for (const h of this.heard.values()) if (h.age++ < 5) for (let b = 0; b < BANDS; b++) row[b] = Math.max(row[b], clamp(h.bands[b] | 0, 0, 99));
      this.rows.unshift(row);
      this.moving = this.rows.some(r => r.some(v => v > 0));
      return this.moving;
    }
    /** All is over at once: it stands flat. */
    clear() { this.heard.clear(); for (const r of this.rows) r.fill(0); this.moving = false; }
    /**
     * The picture, W × H pixels, `scale` of them to a point, into `px` (RGBA, W·H·4, cleared here). Column by column, the front
     * line first: `top` is how high the lines so far reach in a column, and a line farther away shows only above it.
     */
    picture(px, W, H, scale, light) {
      px.fill(0);
      const base = H - 8 * scale, back = H * .2, far = 1 / 1.95, tint = light ? LIGHT : DARK, top = new Float32Array(W).fill(H), high = new Float32Array(BANDS + 2);
      // a colour under what is there already; the canvas wants it not multiplied by its alpha
      const under = (x, y, c, alpha) => {
        if (y < 0 || y >= H || alpha <= 0) return;
        const i = (y * W + x) * 4;
        c *= 3;
        if (!px[i + 3]) { px[i] = tint[c]; px[i + 1] = tint[c + 1]; px[i + 2] = tint[c + 2]; px[i + 3] = alpha * 255; return; }   // most are
        const was = px[i + 3] / 255, a = alpha * (1 - was), sum = was + a;
        if (a < .002) return;
        for (let k = 0; k < 3; k++) px[i + k] = (px[i + k] * was + tint[c + k] * a) / sum;
        px[i + 3] = sum * 255;
      };
      for (let r = 0; r < ROWS; r++) {
        const z = r / ROWS, s = 1 / (1 + z * .95), w = W * .97 * s, x0 = W / 2 - w / 2, y0 = back + (base - back) * ((s - far) / (1 - far)), amp = H * .56 * s;
        const alpha = !r ? 1 : light ? .28 + .67 * (1 - z) : .10 + .8 * (1 - z) ** 1.5, half = (r ? 1.1 * s + .2 : 2.4) * scale / 2, row = this.rows[r];
        for (let i = 0; i < BANDS; i++) high[i + 1] = row[i] ? (row[i] / 99) ** 1.9 * ENDS[i] : 0;
        const from = Math.max(0, Math.trunc(x0)), to = Math.min(W, Math.trunc(x0 + w));
        let was = 0;
        for (let x = from; x < to; x++) {
          // a smooth line along the bands
          const at = Math.max(0, (x - x0) / w * (BANDS - 1)) + .5, k = Math.floor(at), f = at - k, i = Math.min(BANDS, k + 1);
          const v = .5 * (1 - f) * (1 - f) * high[i - 1] + (.5 + f * (1 - f)) * high[i] + .5 * f * f * high[Math.min(BANDS + 1, i + 1)];
          const y = y0 - amp * v, last = x === from ? y : was, hi = Math.min(y, last), lo = Math.max(y, last);
          was = y;
          const a = hi - half, b = Math.min(lo + half, top[x]);
          for (let py = Math.floor(a); py < b; py++) under(x, py, clamp(Math.trunc((y0 - py) / amp * 100), 0, 100), alpha * (Math.min(b, py + 1) - Math.max(a, py)));
          if (!r) {   // the front line glows
            const c = clamp(Math.trunc((y0 - y) / amp * 100), 0, 100);
            for (let g = 1; g <= 6 * scale; g++) { const soft = .22 * (1 - g / (6 * scale + 1)); under(x, Math.trunc(a - g), c, soft); under(x, Math.trunc(lo + half + g), c, soft); }
          }
          if (a < top[x]) top[x] = a;
        }
      }
    }
  }

  // ---------- the round level meter: the loudness in the middle, a ring for the peaks, a line at the highest recent one ----------
  const LOW = -48, YELLOW = -18, RED = -6, HOLD = 1500, FALL = 8, QUIET = 300;
  class Meter {
    constructor() { this.clear(); }
    clear() { this.lufs = null; this.peak = this.top = LOW; this.held = this.fell = 0; this.at = -Infinity; }
    /** The channel's level came at `now` ms: LUFS and dBFS, null for none. */
    hear(lufs, peak, now) {
      this.lufs = typeof lufs === 'number' ? lufs : null;
      this.peak = typeof peak === 'number' ? Math.max(LOW, peak) : LOW;
      this.at = now;
      if (this.peak > LOW && this.peak >= this.top) { this.top = this.peak; this.held = now + HOLD; }
    }
    /** Time goes on: a level not renewed is over, and the highest peak falls once held long enough. */
    tick(now) {
      if (now - this.at > QUIET) { this.lufs = null; this.peak = LOW; }
      const from = Math.max(this.fell, this.held);
      this.fell = Math.max(this.fell, now);
      if (now <= from || this.top <= LOW) return;
      this.top = Math.max(LOW, this.peak, this.top - FALL * (now - from) / 1000);   // no further than the peak now
      if (this.top <= this.peak) this.held = now;
    }
    /** Something is shown that has yet to go. */
    get moving() { return this.top > LOW || this.lufs !== null; }
    get text() { return this.lufs === null ? '–' : this.lufs.toFixed(1).replace('-', '−'); }
    /** Into a canvas's context, `side` points wide and high. `aim`: the words under the number, or ''. */
    draw(g, side, light, aim) {
      const w = side * .07, r = side / 2 - w / 2 - side * .05, c = side / 2, colours = light ? ['#3d8b37', '#a07800', '#ad1c17'] : ['#4ad07a', '#f0c94a', '#e0605a'];
      const ink = light ? '#073642' : '#eef3f4', mute = light ? '#475c63' : '#9ab0b5', edges = [LOW, YELLOW, RED, 0];
      const angle = db => (135 + 270 * (clamp(db, LOW, 0) - LOW) / -LOW) * Math.PI / 180;   // 270°, the gap at the bottom
      const line = (db, from, to, width, colour, cap) => {
        const a = angle(db), x = Math.cos(a), y = Math.sin(a);
        g.lineWidth = width; g.strokeStyle = colour; g.lineCap = cap;
        g.beginPath(); g.moveTo(c + x * from, c + y * from); g.lineTo(c + x * to, c + y * to); g.stroke();
      };
      g.clearRect(0, 0, side, side);
      g.lineWidth = w; g.lineCap = 'butt';
      for (const lit of [false, true]) for (let i = 0; i < 3; i++) {
        const to = lit ? Math.min(edges[i + 1], this.peak) : edges[i + 1];
        if (to <= edges[i]) continue;
        g.globalAlpha = lit ? 1 : .16; g.strokeStyle = colours[i];
        g.beginPath(); g.arc(c, c, r, angle(edges[i]), angle(to)); g.stroke();
      }
      g.globalAlpha = .6;
      for (const db of [YELLOW, RED]) line(db, r + w / 2 + side * .01, r + w / 2 + side * .035, Math.max(1, side / 100), mute, 'butt');
      g.globalAlpha = 1;
      if (this.top > LOW) line(this.top, r - w / 2 - side * .025, r + w / 2 + side * .025, Math.max(2, side * .022), colours[this.top > RED ? 2 : this.top > YELLOW ? 1 : 0], 'round');
      const write = (text, weight, size, y, colour) => { g.font = `${weight} ${side * size}px Barlow, sans-serif`; g.fillStyle = colour; g.fillText(text, c, c + side * y); };
      g.textAlign = 'center'; g.textBaseline = 'alphabetic';
      write(this.text, 700, .21, .04, this.lufs === null ? mute : ink);
      write('LUFS', 600, .095, .16, mute);
      if (aim && this.lufs !== null) write(aim, 400, .085, .42, mute);
    }
  }

  // ---------- the sound that is gone ----------
  /** What to look at, by the name Engine gives an output: the device, and nothing for what has no cable. */
  const cableOf = name => {
    const n = (/^System default \((.*)\)$/.exec(name || '') || [, name || ''])[1];
    return ['default', 'an output', 'Desks on the network'].includes(n) ? '' : n;
  };
  /**
   * The arena's sound that is gone (#915), or null: buses whose outputs that are to be heard are all lost or missing. `all`: no other bus is
   * heard either. `names`: what to look at, each once. `why`: the computer's own words.
   */
  const gone = channels => {
    const all = Object.values(channels || {}), down = s => s === 'lost' || s === 'missing';
    const off = all.filter(c => c.output && down(c.output.state));
    if (!off.length) return null;
    const outs = off.flatMap(c => (Array.isArray(c.outputs) ? c.outputs : []).filter(o => !o.muted && down(o.state)));
    return { all: !all.some(c => c.output && c.output.state === 'ok'), names: [...new Set(outs.map(o => cableOf(o.name)).filter(Boolean))],
      why: off.map(c => c.output.error).find(Boolean) || '' };
  };
  return { Landscape, Meter, EVERY, BANDS, LOW, gone };
})();
if (typeof module !== 'undefined') module.exports = SoundOf;
