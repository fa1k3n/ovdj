// How OV DJ Engine is (#737), for Setup › OV DJ Engine: the topic HEALTH (ovcp/README.md) as graphs and rows. As OV DJ Desktop's
// enginehealth.cpp has it. Pure: app.js asks for it, gives `tr` and the time, and puts what comes from here on the page.
'use strict';

const HealthOf = (() => {
  const HOUR = 360, MINUTE = 6, WEAK = -70, FEW = 30;
  const known = v => typeof v === 'number', last = a => a && a.length ? a[a.length - 1] : null;
  const highest = a => Math.max(0, ...a.filter(known)), upTo = (x, by) => Math.ceil(x / by) * by;
  const esc = s => String(s).replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);

  /** What is kept, after one more `101 HEALTH`: `m` is what was, null the first time; `ours`: this device's time, ms. */
  function take(m, b, ours) {
    const next = { at: b.at, ours, now: b.now, limits: b.limits || {}, delays: Object.create(null), since: 0 };   // by name, and a device may be called anything (#779)
    if (b.hour) Object.assign(next, { hour: b.hour, game: b.game || {}, marks: b.marks || [] });
    else {
      if (!m) return null;
      const point = b.point || {}, hour = { every: m.hour.every }, had = Math.max(0, ...Object.values(m.hour).map(a => a.length || 0));
      for (const k of new Set([...Object.keys(m.hour), ...Object.keys(point)])) {
        if (k === 'every') continue;
        const a = m.hour[k] || Array(had).fill(null);   // known for the first time
        hour[k] = [...a, k in point ? point[k] : null].slice(-HOUR);
      }
      const marks = [...m.marks];
      for (const x of b.marks || []) {
        const i = marks.findIndex(y => y.at === x.at && y.what === x.what && y.name === x.name);
        if (i < 0) marks.push(x); else marks[i] = x;
      }
      Object.assign(next, { hour, marks, game: m.game, since: m.since + 1 });
    }
    // Engine only says how long it is to each device now
    for (const d of b.now.devices || []) {
      if (next.delays[d.name]) continue;
      const a = (m && m.delays[d.name]) || [];
      next.delays[d.name] = (b.hour && a.length ? a : [...a, d.delay]).slice(-HOUR);
    }
    return next;
  }
  /** When the game began, and its minutes, are Engine's to say: whether to ask for all of it again. */
  const old = m => !!m && m.since >= MINUTE;

  /** What the page shows, in words: {top, graphs, uses, outputs, devices, wifi, times, from, to}. */
  function view(m, { game, tr, site, clock }) {
    const from = game ? m.game : m.hour, every = from.every || (game ? 60000 : 10000), points = k => from[k] || [];
    const width = game ? Math.max(600000, Math.max(0, ...Object.values(from).map(a => a.length || 0)) * every) : 3600000;
    const at = t => clock(m.ours - m.at + t), n = x => String(Math.round(x)), now = m.now;
    const v = { graphs: [], uses: [], outputs: [], devices: [], wifi: null, from: m.ours - width, to: m.ours, times: [0, 1, 2, 3, 4].map(i => clock(m.ours - width * (4 - i) / 4)) };
    const gaps = (what, name) => m.marks.filter(x => x.what === what && (!name || x.name === name))
      .map(x => [(x.at - m.at + width) / width, ((known(x.for) ? x.at + x.for : m.at) - m.at + width) / width]).filter(g => g[1] > 0).map(([a, b]) => [Math.max(0, a), Math.min(1, b)]);
    const lastMark = what => m.marks.filter(x => x.what === what && (!known(x.for) || x.at + x.for > m.at - width)).pop();

    const text = [];
    if (now.is === 'ok') {
      if (known(last(m.hour.temp))) text.push(tr('{n} °C', { n: n(last(m.hour.temp)) }));
      const lost = (m.hour.dropouts || []).reduce((a, b) => a + (b || 0), 0), devices = (now.devices || []).length;
      text.push(lost === 0 ? tr('no dropouts in the last hour') : lost === 1 ? tr('1 dropout in the last hour') : tr('{n} dropouts in the last hour', { n: n(lost) }));
      text.push(devices === 1 ? tr('1 device') : tr('{n} devices', { n: devices }));
      if (known(last(m.hour.site))) text.push(tr('the live data is {n} s old', { n: n(last(m.hour.site)) }));
    }
    const all = text.join(', ');
    v.top = { is: now.is, title: now.says.map(s => s.text).join(' · '), text: now.is === 'ok' ? all.slice(0, 1).toUpperCase() + all.slice(1) : (now.says[0] || {}).do || '' };

    const graph = (is, title, unit, low, high, ticks, more = {}) => v.graphs.push({ is, title, unit, low, high, ticks, every, points: points(is), value: known(last(m.hour[is])) ? n(last(m.hour[is])) : '–', limits: [], empty: '', ...more });
    if (points('temp').length) {
      const l = m.limits.temp || [], p = points('temp').filter(known), low = Math.min(40, ...p.map(x => Math.floor(x / 10) * 10)), high = Math.max(upTo(highest(p), 10), l.length ? l[1] + 10 : 90);
      graph('temp', tr('Temperature'), '°C', low, high, [low, low + 20, high], { limits: l.length ? [{ at: l[0], text: tr('Hot, {n} °C', { n: n(l[0]) }) }, { at: l[1], text: tr('Slows down, {n} °C', { n: n(l[1]) }) }] : [] });
    }
    if (points('cpu').length) graph('cpu', tr('Processor'), '%', 0, 100, [0, 50, 100]);
    {   // by the minute, whatever is shown
      const a = points('dropouts'), by = [];
      if (game) by.push(...a);
      else for (let end = a.length; end > 0; end -= MINUTE) by.unshift(a.slice(Math.max(0, end - MINUTE), end).reduce((x, y) => x + (y || 0), 0));
      const most = highest(by), high = Math.max(4, upTo(most, 2));
      graph('dropouts', tr('Dropouts a minute'), tr('in the last minute'), 0, high, most ? [0, high / 2, high] : [0], { bars: true, every: 60000, points: by,
        value: n((m.hour.dropouts || []).slice(-MINUTE).reduce((x, y) => x + (y || 0), 0)), empty: most ? '' : game ? tr('No dropouts in this game') : tr('No dropouts in the last hour') });
    }
    {
      const p = points('press'), high = Math.max(200, upTo(highest(p), 200)), was = (m.hour.press || []).filter(known).pop();
      graph('press', tr('From a press to sound'), known(was) ? 'ms' : '', 0, high, [0, high / 2, high], { value: known(was) ? n(was) : '',
        empty: highest(p) ? '' : game ? tr('No song started by a press in this game') : tr('No song started by a press in the last hour') });
    }
    if (now.site && points('site').length) {
      const high = Math.max(90, upTo(highest(points('site')), 90)), late = (m.limits.site || [60])[0];
      graph('site', tr('How old the live data is'), `s · ${site(now.site)}`, 0, high, [0, high / 3, high], { limits: [{ at: late, text: tr('Late, {n} s', { n: n(late) }) }] });
    }

    const row = (is, name, high, unit) => { const p = points(is); if (p.length) v.uses.push({ is, name, points: p, high: Math.max(high, highest(p)), value: known(last(m.hour[is])) ? n(last(m.hour[is])) : '–', unit }); };
    row('cpu_engine', 'OV DJ Engine', 40, '%');
    row('cpu_spotify', 'Spotify', 40, '%');
    row('cpu_sound', tr('System sound'), 40, '%');
    row('memory', tr('Memory'), 100, tr('% of {n} GB', { n: Math.ceil((now.memory_mb || 0) / 1024) }));
    if (now.disk_mb) v.uses.push({ is: 'disk', name: now.power ? tr('Card') : tr('Disk'), text: tr('free'), value: String(Math.floor(now.disk_mb[0] / 1000)), unit: tr('of {n} GB', { n: n(now.disk_mb[1] / 1000) }) });
    if (now.power) v.uses.push({ is: 'power', name: tr('Power'), gaps: gaps('power'), value: now.power === 'weak' ? tr('Too weak') : tr('Good') });
    row('fan', tr('Fan'), 5000, tr('rpm'));

    v.outputs = (now.outputs || []).map(o => ({ name: o.channel === 'PFL' ? tr('Headphones') : o.name, gaps: gaps('output', o.name), wrong: o.state === 'lost' || o.state === 'missing',
      value: o.state === 'ok' ? tr('Ready') : o.state === 'lost' ? tr('Lost') : o.state === 'missing' ? tr('Not found') : tr('No sound') }));
    // Music and Effects on the same sound card are one row (#744), as wrong as the worse of them
    v.outputs = v.outputs.filter((o, i, all) => all.findIndex(x => x.name === o.name && x.wrong === (all.some(y => y.name === o.name && y.wrong))) === i);
    const lost = lastMark('output');
    v.outputNote = !lost ? '' : known(lost.for) ? tr('{name} was lost {at}, back after {n} s', { name: lost.name, at: at(lost.at), n: n(lost.for / 1000) }) : tr('{name} has been lost since {at}', { name: lost.name, at: at(lost.at) });
    v.devices = (now.devices || []).map(d => {
      const a = (known(d.delay) && m.delays[d.name]) || [], how = d.by === 'wifi' ? 'Wi-Fi' : d.by === 'cable' ? tr('Cable') : '';
      return { name: d.name, text: how + (known(d.signal) ? ` · ${d.signal < WEAK ? tr('weak') : tr('good')}` : ''), points: a.length ? [...Array(Math.max(0, FEW - a.length)).fill(null), ...a] : [], high: Math.max(60, highest(a)),
        value: known(d.delay) ? String(Math.ceil(d.delay)) : '–', unit: known(d.delay) ? 'ms' : '' };
    });
    if (now.wifi && now.wifi.is === 'own') v.wifi = { title: 'Wi-Fi', value: tr('Its own'), note: '', rows: [{ name: now.wifi.name, gaps: [], value: tr('On') }, { name: tr('Devices on it'), value: String((now.devices || []).filter(d => d.by === 'wifi').length) }] };
    else if (now.wifi) {
      const off = gaps('network'), signal = points('signal'), is = last(m.hour.signal), was = lastMark('network');
      v.wifi = { title: tr('The venue\'s Wi-Fi'), value: tr('Joined'), rows: [{ name: now.wifi.name, gaps: off, value: String(off.length), unit: off.length === 1 ? tr('drop') : tr('drops') }],
        note: was && known(was.for) ? tr('Last dropped {at}, back after {n} s', { at: at(was.at), n: n(was.for / 1000) }) : '' };
      // -100 dBm is nothing, -30 beside it
      if (signal.length) v.wifi.rows.push({ name: tr('Signal'), points: signal.map(x => known(x) ? Math.min(70, Math.max(0, x + 100)) : null), high: 70, value: !known(is) ? '–' : is < WEAK ? tr('Weak') : tr('Good') });
    }
    return v;
  }

  // ---------- drawing ----------
  const L = 34, R = 8, T = 8, H = 140, B = H - 22;
  /** Where point `i` is across a graph `w` wide, and which one is nearest to `x`. */
  const across = (g, v, w, i) => w - R - (g.points.length - 1 - i) * g.every / (v.to - v.from) * (w - L - R);
  function nearest(g, v, w, x) {
    const i = Math.round(g.points.length - 1 - (w - R - x) / (w - L - R) * (v.to - v.from) / g.every);
    return known(g.points[i]) ? i : -1;
  }
  const up = (g, y) => B - (y - g.low) / (g.high - g.low) * (B - T);
  const line = (points, x, y) => points.map((p, i) => !known(p) ? '' : `${known(points[i - 1]) ? 'L' : 'M'}${x(i).toFixed(1)} ${y(p).toFixed(1)}${known(points[i - 1]) || known(points[i + 1]) ? '' : 'h.01'}`).join('');
  const tone = (g, y) => g.bars ? 'warn' : g.limits[1] && y >= g.limits[1].at ? 'bad' : g.limits[0] && y >= g.limits[0].at ? 'warn' : 'fine';
  function svg(g, v, w) {
    const x = i => across(g, v, w, i), n = g.points.length;
    let s = g.ticks.map(t => `<path class="grid" d="M${L} ${up(g, t)}H${w - R}"/><text x="${L - 6}" y="${up(g, t) + 4}" text-anchor="end">${Math.round(t)}</text>`).join('');
    if (g.bars) {
      const wide = Math.max(2, Math.min(5, g.every / (v.to - v.from) * (w - L - R) - 1));
      s += g.points.map((p, i) => p > 0 ? `<rect class="warn" x="${(x(i) - wide).toFixed(1)}" y="${up(g, p).toFixed(1)}" width="${wide.toFixed(1)}" height="${(B - up(g, p)).toFixed(1)}"/>` : '').join('');
    } else {
      s += g.limits.map(l => `<path class="limit" d="M${L} ${up(g, l.at)}H${w - R}"/><text x="${L + 4}" y="${up(g, l.at) - 4}">${esc(l.text)}</text>`).join('');
      // the line once for each part of the scale, cut to it
      const cut = [B + 2, ...g.limits.map(l => up(g, l.at)), 0], d = line(g.points, x, p => up(g, p));
      for (let i = 0; i + 1 < cut.length; i++) s += `<clipPath id="h-${g.is}-${i}"><rect x="0" y="${cut[i + 1]}" width="${w}" height="${Math.max(0, cut[i] - cut[i + 1])}"/></clipPath><path class="line ${['fine', 'warn', 'bad'][i]}" clip-path="url(#h-${g.is}-${i})" d="${d}"/>`;
      if (known(g.points[n - 1])) s += `<circle class="${tone(g, g.points[n - 1])}" cx="${x(n - 1)}" cy="${up(g, g.points[n - 1])}" r="4.5"/>`;
    }
    s += v.times.map((t, i) => `<text x="${L + (w - L - R) * i / 4}" y="${H - 2}" text-anchor="${i === 0 ? 'start' : i === 4 ? 'end' : 'middle'}">${t}</text>`).join('');
    if (g.empty) s += `<text class="empty" x="${(w + L - R) / 2}" y="${(T + B) / 2 + 4}" text-anchor="middle">${esc(g.empty)}</text>`;
    return `<svg width="${w}" height="${H}" role="img" aria-label="${esc(`${g.title}: ${g.value} ${g.unit}`)}">${s}<g class="point"></g></svg>`;
  }
  /** What a graph says of its point `i`, as the inside of its `.point`. */
  function said(g, v, w, i, clock) {
    if (i < 0) return '';
    const x = across(g, v, w, i), p = g.points[i], words = `${clock(v.to - (g.points.length - 1 - i) * g.every)} · ${Math.round(p)}${g.bars ? '' : ' ' + g.unit.split(' ')[0]}`;
    const wide = words.length * 7 + 16, left = x + 8 + wide > w ? x - 8 - wide : x + 8;
    return `<path class="hair" d="M${x} ${T}V${B}"/>${g.bars ? '' : `<circle class="${tone(g, p)}" cx="${x}" cy="${up(g, p)}" r="5"/>`}<rect class="tip" x="${left}" y="${T}" width="${wide}" height="24" rx="6"/><text class="empty" x="${left + wide / 2}" y="${T + 16}" text-anchor="middle">${esc(words)}</text>`;
  }
  const spark = (r, w) => `<svg width="${w}" height="22"><path class="grid" d="M0 21H${w}"/><path class="line fine thin" d="${line(r.points, i => r.points.length > 1 ? w * i / (r.points.length - 1) : w, p => 20 - Math.min(1, p / r.high) * 18)}"/></svg>`;
  const strip = (g, w) => `<svg width="${w}" height="10"><rect class="whole" width="${w}" height="10" rx="3"/>${g.map(([a, b]) => { const wide = Math.max(5, (b - a) * w), x = Math.min(a * w, w - wide); return `<rect class="gap" x="${x - 2}" width="${wide + 4}" height="10"/><rect class="bad" x="${x}" width="${wide}" height="10"/>`; }).join('')}</svg>`;
  const rowHtml = r => `<div class="hrow${r.text && r.points ? ' three' : ''}"${r.is ? ` data-is="${r.is}"` : ''}><span>${esc(r.name)}</span>${r.text !== undefined && r.points ? `<span class="mute">${esc(r.text)}</span>` : ''}<span class="mid">${r.gaps ? strip(r.gaps, 110) : r.points ? r.points.length ? spark(r, r.text === undefined ? 110 : 72) : '' : `<i class="mute">${esc(r.text || '')}</i>`}</span><b${r.wrong ? ' class="bad"' : ''}>${esc(r.value)}${r.unit ? ` <small>${esc(r.unit)}</small>` : ''}</b></div>`;
  const card = (is, title, value, unit, inside, note = '') => `<div class="card hcard" data-card="${is}"><div class="hhead"><span>${esc(title)}</span><b>${esc(value)}${unit ? ` <small>${esc(unit)}</small>` : ''}</b></div>${inside}${note ? `<div class="hnote">${esc(note)}</div>` : ''}</div>`;
  const MARKS = { ok: '<path d="M5 13l5 5L20 7"/>', warn: '<path d="M12 4L2.5 20h19zM12 10v5M12 17.6v.4"/>', bad: '<circle cx="12" cy="12" r="9"/><path d="M12 7v6M12 16.4v.4"/>' };
  const top = v => `<div class="card htop ${v.top.is}"><svg width="28" height="28" viewBox="0 0 24 24">${MARKS[v.top.is] || MARKS.bad}</svg><div><b>${esc(v.top.title)}</b><span>${esc(v.top.text)}</span></div></div>`;
  /** The whole page, its graphs `w` px wide. */
  function html(v, w, tr) {
    const graph = is => { const g = v.graphs.find(g => g.is === is); return g ? card(is, g.title, g.value, g.unit, `<div class="hgraph" data-graph="${is}">${svg(g, v, w)}</div>`) : ''; };
    const rows = l => l.map(rowHtml).join('');
    return `<h3>${tr('The computer')}</h3><div class="hgrid">${graph('temp')}${graph('cpu')}${v.uses.length ? card('uses', tr('What uses it'), '', '', rows(v.uses)) : ''}</div>`
      + `<h3>${tr('Sound')}</h3><div class="hgrid">${graph('dropouts')}${graph('press')}${card('outputs', tr('Outputs'), '', '', rows(v.outputs), v.outputNote)}</div>`
      + `<h3>${tr('Network and game')}</h3><div class="hgrid">${card('devices', tr('Devices'), v.devices.length, '', rows(v.devices))}${v.wifi ? card('wifi', v.wifi.title, v.wifi.value, '', rows(v.wifi.rows), v.wifi.note) : ''}${graph('site')}</div>`;
  }
  return { take, old, view, html, top, nearest, said };
})();
if (typeof module !== 'undefined') module.exports = HealthOf;
