// RinkDJ web client: a controller of the engine. The engine owns the game and pushes it over /ws (docs/protocol.md);
// this page draws it and sends commands. Skin, cover art and the open view are this controller's own.
{
const app = document.getElementById("app"), toastEl = document.getElementById("toast");

// ---------- pictures ----------
const IC = {
  goal:`<path d="M3 20V9a5 5 0 0 1 5-5h8a5 5 0 0 1 5 5v11"/><path d="M3 20h18"/><path d="M7 8l10 8M17 8L7 16M12 4v16" opacity=".55"/>`,
  puck:`<ellipse cx="12" cy="9" rx="8" ry="3"/><path d="M4 9v5c0 1.7 3.6 3 8 3s8-1.3 8-3V9"/>`,
  box:`<circle cx="12" cy="13" r="7.5"/><path d="M12 13V9M10 3h4M12 3v2.5M18 6.5l1.5-1.5"/>`,
  pp:`<path d="M3 7h5M3 7v4h4a2.5 2.5 0 0 1 0 5H3"/><path d="M10 10l2 6 2-6"/><path d="M20 7l-4 7h5M20 7v10"/>`,
  timeout:`<path d="M4 5h16M12 5v14"/><path d="M8 19h8" opacity=".55"/>`,
  zamboni:`<path d="M2 16V9h9l2-4h5v11z"/><path d="M18 16h3v-3h-3"/><circle cx="6" cy="17.5" r="2"/><circle cx="15" cy="17.5" r="2"/>`,
  skate:`<path d="M5 3h5v8l7 2a3 3 0 0 1 3 3v1H5z"/><path d="M3 20h18"/>`,
  fade:`<path d="M3 9h4l5-4v14l-5-4H3z"/><path d="M16 9l5 6M21 9l-5 6"/>`,
  whistle:`<circle cx="9" cy="14" r="5"/><path d="M12 10l9-3v4l-7 2"/>`,
  next:`<path d="M5 5l9 7-9 7zM17 5v14"/>`, play:`<path d="M7 5l12 7-12 7z"/>`, pause:`<path d="M8 5v14M16 5v14"/>`,
  auto:`<path d="M4 12a8 8 0 0 1 14-5.3M20 3v4.5h-4.5M20 12a8 8 0 0 1-14 5.3M4 21v-4.5h4.5"/>`, vol:`<path d="M3 9h4l5-4v14l-5-4H3z"/><path d="M16 9a4 4 0 0 1 0 6"/>`,
};
const icon = (k, px=22) => k && IC[k] ? `<svg class="ic" viewBox="0 0 24 24" width="${px}" height="${px}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${IC[k]}</svg>` : "";

// made-up cover art: an abstract picture from a hash of the title
const coverCache = {};
function coverURI(t){
  if (coverCache[t]) return coverCache[t];
  let h=2166136261; for(const ch of t){h^=ch.charCodeAt(0);h=Math.imul(h,16777619)>>>0}
  const a=h%360, b=(a+40+(h>>9)%140)%360, kind=(h>>3)%4, l1=28+(h>>12)%22, l2=48+(h>>16)%22;
  const c1=`hsl(${a} 32% ${l1}%)`, c2=`hsl(${b} 38% ${l2}%)`, c3=`hsl(${(a+180)%360} 30% ${80-(h>>20)%15}%)`;
  const art=[`<circle cx="${30+(h>>5)%40}" cy="${35+(h>>7)%30}" r="${22+(h>>11)%14}" fill="${c3}" opacity=".85"/>`,
    [0,1,2,3,4,5].map(i=>`<rect x="${-40+i*22}" y="-10" width="10" height="140" fill="${c3}" opacity=".5" transform="rotate(35 50 50)"/>`).join(""),
    `<circle cx="50" cy="62" r="22" fill="${c3}"/><rect y="62" width="100" height="38" fill="${c1}"/>`,
    [38,28,18,8].map((r,i)=>`<circle cx="50" cy="50" r="${r}" fill="none" stroke="${i%2?c3:c1}" stroke-width="6"/>`).join("")][kind];
  const svg=`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="${c1}"/><stop offset="1" stop-color="${c2}"/></linearGradient></defs><rect width="100" height="100" fill="url(#g)"/>${art}</svg>`;
  return coverCache[t] = "data:image/svg+xml,"+encodeURIComponent(svg);
}
const cover = (t, px, played=false) => S.covers ? `<img class="cv ${played?"pl":""}" src="${coverURI(t)}" width="${px}" height="${px}" alt="">` : "";
const LOGO = "data:image/svg+xml,"+encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><rect width="256" height="256" rx="56" fill="#0e1d24"/><path d="M44 170 C40 196 70 214 112 212" fill="none" stroke="#3dd6c4" stroke-width="5" stroke-linecap="round" opacity=".85"/><circle cx="116" cy="124" r="76" fill="#0a1519" stroke="#eef3f4" stroke-width="9"/><g fill="none" stroke="#eef3f4" stroke-linecap="round" opacity=".8" stroke-width="5"><path d="M76 116 A42 42 0 0 1 112 80"/><path d="M62 114 A56 56 0 0 1 110 66" opacity=".75"/><path d="M90 118 A28 28 0 0 1 114 94" opacity=".9"/></g><circle cx="116" cy="124" r="20" fill="#eef3f4"/><path d="M206 36 L160 168" stroke="#3dd6c4" stroke-width="11" stroke-linecap="round"/><circle cx="206" cy="36" r="9" fill="#3dd6c4"/><path d="M154 160 L176 172 C178 186 168 200 148 206 L96 214 C88 215 86 206 94 202 L140 186 Z" fill="#3dd6c4"/><path d="M104 208 L146 196" stroke="#0e1d24" stroke-width="3" stroke-linecap="round" opacity=".5"/></svg>`);

// ---------- state: the engine's, pushed over the WebSocket, plus this controller's own view settings ----------
let S = {view:"in-game", skin:"lcars", covers:true, sel:{slot:"home", track:0, key:0}, conn:false,
  score:{home:0, away:0}, period:1, clock:0, clockRun:false, auto:true, slots:[], queue:[], now:null, resume:null};
const LOCAL = ["view","skin","covers","sel","conn","sessions","arm","spotify","wantLogin","deck"];
S.sessions = []; S.arm = null; S.spotify = {}; S.wantLogin = false; S.deck = {connected:false, skin:"lcars", brightness:70, keys:[]}; S.teams = {home:{name:"Home", short:"HOM"}, away:{name:"Away", short:"AWY"}};
// SE-16: what people typed (titles, names) is shown as text: escaped once, when it arrives
const esc = v => String(v ?? "").replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
function clean(m){
  for (const s of m.slots || []){ s.name = esc(s.name); for (const t of s.tracks){ t.t = esc(t.t); t.a = esc(t.a); } }
  for (const t of m.queue || []){ t.t = esc(t.t); t.a = esc(t.a); }
  if (m.teams) for (const k of ["home","away"]){ m.teams[k].name = esc(m.teams[k].name); m.teams[k].short = esc(m.teams[k].short); }
  if (m.session) m.session = esc(m.session);
}
const slot = id => S.slots.find(s => s.id === id);
const trackOf = n => n.kind === "queue" ? S.queue[n.i] : slot(n.id).tracks[n.i];
const endOf = t => t.len ? Math.min(t.dur, t.start + t.len) : t.dur;
const isNow = (kind, id, i) => S.now && S.now.kind === kind && (kind === "queue" || S.now.id === id) && S.now.i === i;
const fmt = s => { s = Math.max(0, Math.round(s)); return `${Math.floor(s/60)}:${String(s%60).padStart(2,"0")}`; };
const fmt1 = s => `${Math.floor(s/60)}:${(s%60).toFixed(1).padStart(4,"0")}`;

// ---------- the engine connection ----------
let sock, retry = 500;
function send(cmd){ if (sock && sock.readyState === 1) sock.send(JSON.stringify(cmd)); else toast("Not connected to the engine"); }
function connect(){
  sock = new WebSocket(`${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/ws`);
  sock.onopen = () => { S.conn = true; retry = 500; };
  sock.onmessage = e => {
    const m = JSON.parse(e.data);
    if (m.type === "state"){ clean(m); for (const k in m) if (k !== "type" && !LOCAL.includes(k)) S[k] = m[k]; render(); }
    else if (m.type === "sessions"){ S.sessions = m.list.map(x => ({...x, name:esc(x.name), home:esc(x.home), away:esc(x.away)})); render(); }
    else if (m.type === "spotify"){
      S.spotify = {...m, user:esc(m.user), text:esc(m.text)};
      // this page pressed Log in: open Spotify's sign-in page when the engine gives it (SP-03)
      if (S.wantLogin && m.state === "login" && m.url){ S.wantLogin = false; window.open(m.url, "_blank", "noopener"); }
      render();
    }
    else if (m.type === "audio"){ S.audio = {output:m.output, error:esc(m.error || "")}; render(); }
    else if (m.type === "deck"){
      for (const k of m.keys) for (const f of ["label","sub","big"]) if (k[f]) k[f] = esc(k[f]);
      const was = S.deck.connected; S.deck = m;
      if (S.view === "deck" || was !== m.connected) render();
    }
    else if (m.type === "tick"){ if (S.now && m.pos != null){ S.now.pos = m.pos; S.now.fade = m.fade || 0; } S.clock = m.clock; live(); }
    else if (m.type === "toast" || m.type === "error"){
      if (m.code === "exists") arm("overwrite:" + m.name);
      const f = document.getElementById("session-name");
      if (f && m.type === "toast" && m.text === "Saved " + f.value.trim()){ f.value = ""; delete f.dataset.dirty; }
      toast(m.text);
    }
  };
  sock.onclose = () => { if (S.conn){ S.conn = false; render(); } setTimeout(connect, retry); retry = Math.min(retry * 2, 5000); };
}

// ---------- views ----------
const tag = src => `<span class="tag src-${src} u">${src}</span>`;
const NAV = [["01","In-game","in-game","--acc"],["02","Planning","planning","--away"],["03","Tracks","tracks","--pause"],["04","Deck","deck","--home"],["05","Sessions","sessions","--warn"],["06","Phone","phone","--blue"]];

function scoreboard(small=false){
  return `<div class="match sb ${small?"sm":""}">
    <span class="tm h"><span class="dot" style="background:var(--home)"></span><b class="u">${S.teams.home.short}</b></span>
    <span class="led sc num" data-act="score" data-team="home" title="Click +1, right-click −1">${S.score.home}</span>
    <span class="mid"><span class="u per" data-act="period" title="Next period">${S.period > 3 ? "Overtime" : "Period " + S.period}</span><span class="led clk num" id="clk" data-act="clock" title="Start or stop the clock">${fmt(S.clock)}</span></span>
    <span class="led sc num" data-act="score" data-team="away" title="Click +1, right-click −1">${S.score.away}</span>
    <span class="tm a"><b class="u">${S.teams.away.short}</b><span class="dot" style="background:var(--away)"></span></span></div>`;
}
// No sound comes out, though the engine runs: every screen must show it (#1).
function silent(){
  const o = S.conn && S.audio && S.audio.output;
  if (o !== "missing" && o !== "lost") return "";
  return `<div class="banner u" id="sound-banner" role="alert"><b>No sound:</b> ${o === "lost" ? "the output was lost." : "no output device."} ${S.audio.error}</div>`;
}
function frame(inner){
  const nav = NAV.map(([n,l,v,c]) => `<a class="u ${v===S.view?"on":""}" style="--c:var(${c})" data-act="nav" data-v="${v}" tabindex="0"><i class="lc">${n}</i>${l}</a>`).join("");
  return `<header class="head">
    <div class="lc elbow"><b>RINK-DJ 2.0</b></div>
    <div class="lc hbar"><i style="width:38%"></i><i style="width:7%;background:var(--pause)"></i><i style="width:12%;background:var(--away)"></i><i style="flex:1;background:var(--home)"></i></div>
    <div class="brand u"><img src="${LOGO}" alt="">RinkDJ</div>
    ${scoreboard()}
    <div class="status u"><span><span class="dot" style="background:var(${S.conn?"--ok":"--danger"})"></span>${S.conn?"Engine":"Engine offline"}</span>${spotifyDot()}<span id="status-deck"><span class="dot" style="background:var(${S.deck.connected?"--ok":"--mute"})"></span>${S.deck.connected?"Deck":"No deck"}</span></div>
  </header>
  <nav class="nav">${nav}<div class="grow lc"></div></nav>
  <main class="main">${silent()}${inner}</main>
  <footer class="foot">
    <div class="lc elbow"></div><div class="lc fbar"><i style="width:20%"></i><i style="width:9%;background:var(--blue)"></i><i style="flex:1;background:var(--acc)"></i></div>
    <span class="u">Skin <select id="skin" aria-label="Skin">${["lcars","solarized-dark","solarized-light"].map(k=>`<option ${k===S.skin?"selected":""}>${k}</option>`).join("")}</select></span>
    <span class="toggle u" data-act="covers"><span class="sw ${S.covers?"":"off"}"></span>Cover art</span>
    <span class="u" data-act="nav" data-v="sessions" title="Sessions">Session <b>${S.session || "not saved"}</b>${S.dirty ? ` <span class="sim">· unsaved changes</span>` : ""}</span>
    <span class="u ${S.conn?"":"sim"}">${S.conn?"Engine "+location.host:"Connecting to the engine…"}</span>
    <a class="u credits" href="img/slots/credits.html" target="_blank" rel="noopener">Photo credits</a>
    <span class="u" style="margin-left:auto">F1–F8 slots · Space pause · Esc fade</span>
  </footer>`;
}

function nowPlaying(){
  const n = S.now, t = n && trackOf(n);
  const ctrl = `<div class="ctrl"><button class="btn u" data-act="pause" ${t?"":"disabled"}>${n&&n.paused?"▶ Play":"❚❚ Pause"}</button><button class="btn u" data-act="next">⏭ Next</button><button class="btn red u" data-act="fade" ${t?"":"disabled"}>Fade out</button></div>`;
  if (!t) return `<section class="panel now"><div><div class="ptitle u" style="justify-content:flex-start">Now playing</div><div class="title u idle">Silence</div></div>${ctrl}
    <div class="tl"><div class="tlb"></div></div><div class="times num"><span>Press a slot, or Next to start the queue</span></div></section>`;
  const from = n.kind === "queue" ? ["Queue","--acc"] : [slot(n.id).name, slot(n.id).c];
  const res = S.resume ? `<div class="resume u">↩ then back to ${trackOf(S.resume).t}</div>` : "";
  const end = endOf(t);
  return `<section class="panel now ${n.fade?"fading":""}">
    <div><div class="ptitle u" style="justify-content:flex-start;gap:10px">Now playing ${tag(t.src)}<span class="tag u" style="background:color-mix(in srgb,var(${from[1]}) 25%,transparent);color:var(${from[1]})">${from[0]}${n.preview?" · preview":""}</span>${n.fade?`<span class="tag u" style="color:var(--danger)">fading</span>`:""}</div>
      <div class="np">${cover(t.t,52)}<div><div class="title u">${t.t}</div><div class="artist u">${t.a}</div>${res}</div></div></div>
    ${ctrl}
    <div class="tl"><div class="tlb"><i class="win" style="left:${t.start/t.dur*100}%;width:${(end-t.start)/t.dur*100}%"></i><i class="fill" id="np-fill"></i><i class="st" style="left:${t.start/t.dur*100}%"></i></div></div>
    <div class="times num"><span>Start <b>${fmt1(t.start)}</b></span><span><b id="np-pos">${fmt(n.pos)}</b> / ${fmt(t.dur)}</span><span>${t.len?"Stops at "+fmt(end)+" · ":""}Remaining <b id="np-rem">−${fmt(end-n.pos)}</b></span></div>
  </section>`;
}

function counts(s){ return {played: s.tracks.filter(t => t.st === "x").length, total: s.tracks.length}; }
function stateOf(s, i){ return isNow("slot", s.id, i) && !S.now.preview ? "p" : s.tracks[i].st === "x" ? "x" : i === s.next ? "n" : "w"; }

function game(){
  const pads = S.slots.map(s => {
    const {played,total} = counts(s), playing = S.now && S.now.kind === "slot" && S.now.id === s.id ? s.tracks[S.now.i] : null;
    const nx = s.next != null ? s.tracks[s.next] : null, done = !playing && !nx;
    const pips = total <= 12 ? s.tracks.map((t,i) => `<i class="pip ${stateOf(s,i)}"></i>`).join("") : "";
    const show = playing || nx;
    return `<div class="pad big ${playing?"live":""} ${done?"done":""}${photo(s)}" style="--c:var(${s.c})" data-act="slot" data-id="${s.id}" tabindex="0">
      <div class="ph"><span class="name u">${icon(s.ic,24)}${s.name}</span><span class="key num">${s.team?`<b class="u">${S.teams[s.team].name}</b> · `:""}${s.keys}</span></div>
      <div class="next">${done ? "All played · press to start over" : `<div class="cvrow">${cover(show.t,42)}<div class="ell">${playing?`<b>▶ ${playing.t}</b><br>`:""}${nx?`Next: <b>${nx.t}</b>`:"Last one"}</div></div>`}</div>
      <div class="meta u"><span class="pips">${pips}</span><span>${played} / ${total} played</span></div></div>`;
  }).join("") + `<div class="pad big stop" style="--c:var(--danger)" data-act="fade" tabindex="0"><div class="ph"><span class="name u">${icon("fade",24)}Fade out</span><span class="key num">Esc · K5</span></div>
      <div class="next">Fades whatever plays over 3 s, then stops</div><div class="meta u"><span></span><span>Space: pause</span></div></div>`;
  const up = S.queue.map((q,i) => [q,i]).filter(([q,i]) => q.st === "w" && !isNow("queue", null, i)).slice(0,3).map(([q]) => `${cover(q.t,20)}<b>${q.t}</b>`).join(" · ") || "empty";
  return frame(`<div style="display:grid;grid-template-rows:auto 1fr auto;gap:12px;min-height:0">${nowPlaying()}
    <div class="rinkbox"><div class="pads ingame"><i class="mk bl1"></i><i class="mk bl2"></i><i class="mk rl"></i><i class="mk gl1"></i><i class="mk gl2"></i>${pads}</div></div>
    <div class="upnext u">Queue up next: ${up} <span class="toggle" data-act="auto"><span class="sw ${S.auto?"":"off"}"></span>Auto-advance</span></div></div>`);
}

function plan(){
  const MARK = {x:"✓", p:"▶", n:"›", w:"·"};
  const cards = S.slots.map(s => {
    const {played,total} = counts(s);
    const li = s.tracks.map((t,i) => { const st = stateOf(s,i);
      return `<li class="${{x:"played",p:"playing",n:"next",w:""}[st]}" data-act="setnext" data-id="${s.id}" data-i="${i}" title="${st==="x"?"Click to mark as not played":"Click to make it next"}"><span class="m">${MARK[st]}</span>${cover(t.t,18,st==="x")}<span class="tt">${t.t}</span></li>`; }).join("");
    return `<section class="slot ${played===total?"done":""}" style="--c:var(${s.c})">
      <div class="sh"><span class="name u">${icon(s.ic,18)}${s.name}</span></div>
      <div class="sm u"><span class="ell">${s.mode} · ${played}/${total} played</span><span class="key num">${s.keys}</span></div><ul class="pl">${li}</ul></section>`;
  }).join("");
  const rows = S.queue.map((q,i) => { const p = isNow("queue", null, i), x = q.st === "x" && !p;
    return `<div class="row ${x?"played":p?"playing":""}" data-act="qrow" data-i="${i}" title="${x?"Click to mark as not played":"Click to play now"}"><span class="i num">${x?"✓":p?"▶":"·"}</span>
      <div class="cvrow">${cover(q.t,34,x)}<div class="ell"><div class="t">${q.t}</div><div class="a">${q.a} · start ${fmt(q.start)}</div></div></div><div class="r">${tag(q.src)}<div class="num">${fmt(q.dur)}</div></div></div>`; }).join("");
  return frame(`<div style="display:grid;grid-template-rows:auto 1fr;gap:12px;min-height:0">
    <div class="planbar"><span class="u ptitle" style="margin:0">Slots in play order</span><span class="legend">✓ played · ▶ playing · › next · click a track to make it next, or a played one to un-gray it</span>
      <button class="btn u" style="margin-left:auto" data-act="reshuffle">⤮ Reshuffle waiting</button><button class="btn acc u" data-act="newgame">↺ New game</button></div>
    <div class="planwrap"><div class="slots">${cards}</div>
    <section class="panel" style="display:flex;flex-direction:column;overflow:auto"><div class="ptitle u">Queue <span class="toggle u" data-act="auto"><span class="sw ${S.auto?"":"off"}"></span>Auto-advance</span></div>
    <div class="list">${rows}</div>
    <div class="hint">Click a waiting track to play it now. Played tracks stay grayed until New game. A goal interrupts and then resumes what played.</div></section></div></div>`);
}

// Spotify (requirements/03-sp-spotify.md): its status in the header, logging in and adding links in Tracks
function spotifyDot(){
  const st = S.spotify.state || "";
  const c = st === "ready" ? "--ok" : st === "error" ? "--danger" : st === "login" || st === "connecting" ? "--warn" : "--mute";
  const t = st === "ready" ? "Spotify" : st === "off" || !st ? "No Spotify" : st === "error" ? "Spotify failed" : st === "out" ? "Spotify: log in" : "Spotify …";
  return `<span id="status-spotify"><span class="dot" style="background:var(${c})"></span>${t}</span>`;
}
function spotifyBox(s){
  const sp = S.spotify, st = sp.state, sim = sp.sim ? " (simulated)" : "";
  const say = {ready:`Logged in as ${sp.user}${sim}`, login:`Sign in to Spotify in the page that opened.${sim}`, connecting:"Connecting to Spotify …", error:(sp.text || "Spotify failed") + sim,
    off:sp.text || "This engine is built without Spotify", out:`Not logged in. The engine plays Spotify itself and needs Spotify Premium.${sim}`}[st] || "Waiting for the engine…";
  const login = st === "out" || st === "error" ? `<button class="btn acc u" data-act="splogin">Log in to Spotify</button>`
    : st === "login" ? `<button class="btn u" data-act="spopen">Open the sign-in page again</button>` : st === "ready" ? `<button class="btn u" data-act="splogout">Log out</button>` : "";
  const paste = st === "login" ? `<div class="hint">When the browser is on another computer than the engine, it ends up at a page that does not load. Copy its address (it starts with ${esc(sp.redirect)}) and paste it here.</div>
      <div class="pair"><input class="inp" id="spotify-paste" placeholder="${esc(sp.redirect)}?code=…"><button class="btn u" data-act="spcode">Done</button></div>` : "";
  const add = st === "ready" ? `<div class="pair"><input class="inp" id="add-link" placeholder="Spotify link: track, album or playlist"><button class="btn acc u" data-act="addlink">＋ Add</button></div>` : "";
  return `<div class="spbox"><div class="hint" id="spotify-status">${say}</div><div class="bar">${login}</div>${paste}${add}</div>`;
}

function tracks(){
  const s = slot(S.sel.slot) || S.slots[0]; if (!s) return frame(`<p class="hint">Waiting for the engine…</p>`);
  const t = s.tracks[S.sel.track] || s.tracks[0];
  const tabs = S.slots.map(x => `<span class="u ${x.id===s.id?"on":""}" style="--c:var(${x.c})" data-act="tab" data-id="${x.id}">${icon(x.ic,16)}${x.name}</span>`).join("");
  const rows = s.tracks.map((x,i) => `<tr class="${x===t?"sel":""}"><td class="t" data-act="seltrack" data-i="${i}"><div class="cvrow">${cover(x.t,34,x.st==="x")}<div>${x.t}<div style="font-weight:400;color:var(--mute)">${x.a}</div></div></div></td><td>${tag(x.src)}</td><td class="num">${fmt1(x.start)}</td><td class="num">${x.len?x.len+" s":"full"}</td><td class="num">${x.st==="x"?"✓":""}</td></tr>`).join("");
  return frame(`<div style="display:grid;grid-template-rows:auto 1fr;gap:14px;min-height:0">
    <div class="tabs">${tabs}</div>
    <div class="tracks">
      <section class="panel" style="overflow:auto"><div class="ptitle u">${s.name} · pool <span>Play order: <b style="color:var(--strong)">${s.mode}</b></span></div>
        <table><tr><th class="u">Track</th><th class="u">Source</th><th class="u">Start</th><th class="u">Play</th><th class="u">Played</th></tr>${rows}</table>
</section>
      <section class="panel"><div class="ptitle u"><span class="cvrow">${cover(t.t,24)}Start point · ${t.t}</span>${tag(t.src)}</div>
        <div class="wave"><canvas id="wave"></canvas></div>
        <div class="times num"><span>0:00</span><span>Start <b>${fmt1(t.start)}</b></span><span>${fmt(t.dur)}</span></div>
        <div class="fields">
          <div class="field"><div class="l u">Start</div><div class="v num">${fmt1(t.start)}</div></div>
          <div class="field"><div class="l u">Play length</div><div class="v num">${t.len?t.len.toFixed(1)+" s":"Full track"}</div></div>
          <div class="field"><div class="l u">Fade out</div><div class="v num">2.5 s</div></div>
        </div>
        <div class="bar"><button class="btn acc u" data-act="preview">▶ Preview from start</button><button class="btn u" data-act="setstart">⇥ Start = playhead</button><button class="btn u num" data-act="nudge" data-d="-0.5">−0.5 s</button><button class="btn u num" data-act="nudge" data-d="0.5">+0.5 s</button></div>
        <div class="hint">${t.src==="spotify"?"Spotify gives no audio to draw: the timeline shows position only, and the start is sent as position_ms.":"Preview doesn't mark the track as played. Start = playhead works while this track plays."}</div>
        ${spotifyBox(s)}</section>
    </div></div>`);
}

// Sessions: save, load and delete; the teams (requirements/01-se-sessions.md)
const when = secs => new Date(secs * 1000).toLocaleString(undefined, {dateStyle:"medium", timeStyle:"short"});
function sessions(){
  const armed = k => S.arm === k;
  const rows = S.sessions.map(x => { const cur = x.name === S.session;
    return `<div class="row srow ${cur?"playing":""}"><span class="i">${cur?"●":""}</span>
      <div class="ell"><div class="t">${x.name}</div><div class="a">${x.home} vs ${x.away} · ${x.tracks} tracks · saved ${when(x.saved)}</div></div>
      <div class="sbtn"><button class="btn u ${armed("load:"+x.name)?"red":""}" data-act="sload" data-name="${x.name}">${armed("load:"+x.name)?"Click again":"Continue"}</button>
        <button class="btn u ${armed("fresh:"+x.name)?"red":"acc"}" data-act="sload" data-fresh="1" data-name="${x.name}">${armed("fresh:"+x.name)?"Click again":"New game"}</button>
        <button class="btn u ${armed("del:"+x.name)?"red":""}" data-act="sdel" data-name="${x.name}" title="Delete">${armed("del:"+x.name)?"Delete?":"✕"}</button></div></div>`; }).join("")
    || `<p class="hint">No saved sessions yet. Save this one to start.</p>`;
  const team = k => `<div class="fld2"><label class="l u" for="team-${k}-name">${k === "home" ? "Home team" : "Away team"}</label>
      <div class="pair"><input class="inp" id="team-${k}-name" maxlength="40" value="${S.teams[k].name}"><input class="inp short" id="team-${k}-short" maxlength="4" value="${S.teams[k].short}" aria-label="Short form"></div></div>`;
  return frame(`<div class="sesswrap">
    <section class="panel">
      <div class="ptitle u">Current session</div>
      <div class="sessname">${S.session || "Not saved yet"}</div>
      <div class="hint" style="margin-top:2px">${S.dirty ? `<span class="sim">● Changes since it was last saved.</span> The engine keeps them anyway, until you load another session.` : S.session ? "Saved: no changes since." : "Give it a name to keep it."}</div>
      <div class="bar"><button class="btn acc u" data-act="ssave" ${S.session ? "" : "disabled"}>Save</button></div>
      <div class="fld2" style="margin-top:14px"><label class="l u" for="session-name">Save as</label>
        <div class="pair"><input class="inp" id="session-name" maxlength="60" placeholder="For example Norrby U16"><button class="btn u ${S.arm && S.arm.startsWith("overwrite:") ? "red" : ""}" data-act="ssaveas">${S.arm && S.arm.startsWith("overwrite:") ? "Replace it" : "Save as"}</button></div></div>
      <div class="ptitle u" style="margin-top:22px">Teams</div>
      ${team("home")}${team("away")}
      <div class="bar"><button class="btn u" data-act="teams">Use these teams</button></div>
      <div class="hint">The scoreboard shows the short forms (up to 4 letters); the goal buttons show the names.</div>
    </section>
    <section class="panel" style="overflow:auto">
      <div class="ptitle u">Saved sessions <span>${S.sessions.length}</span></div>
      <div class="list">${rows}</div>
      <div class="hint">Continue loads a session as it was saved. New game loads its setup with the played marks cleared and the score 0–0. Loading stops the music.</div>
    </section></div>`);
}
let armTimer;
function arm(k){ S.arm = k; clearTimeout(armTimer); armTimer = setTimeout(() => { S.arm = null; render(); }, 4000); render(); }

// A photo per slot, by its role: the team for goal slots, otherwise its icon (img/slots/credits.html)
const PHOTO_BY_ICON = {puck:"pause", box:"pen", pp:"pp", zamboni:"int"};
const photo = s => { const f = s.team || PHOTO_BY_ICON[s.ic]; return f ? ` photo" data-ph="${f}` : ""; };

// ---------- the Stream Deck XL: the engine's 32 keys (SD-08), pressed here as on the deck ----------
function deckKey(k, i){
  if (!k || (!k.label && !k.big && !k.icon)) return `<div class="dk blank" id="deck-key-${i}"></div>`;
  const cls = ["dk", k.lit?"lit":"", k.gray?"gray":"", k.press?"":"info", k.hold?"hold":""].join(" ");
  return `<div class="${cls}" id="deck-key-${i}" style="--c:var(--${k.gray?"mute":k.color||"acc"})" ${k.press?`data-dk="${i}"`:""}>
    ${k.icon ? icon(k.icon, 30) : ""}${k.label ? `<span class="l">${k.label}</span>` : ""}${k.big ? `<b class="num">${k.big}</b>` : ""}${k.sub ? `<small>${k.sub}</small>` : ""}</div>`;
}
function deck(){
  const D = S.deck, keys = Array.from({length:32}, (_, i) => deckKey(D.keys[i], i)).join("");
  const skins = [["lcars","LCARS"],["solarized-dark","Solarized Dark"],["solarized-light","Solarized Light"]];
  return frame(`<div class="deckwrap">
    <section><div class="ptitle u" id="deck-status"><span><span class="dot" style="background:var(${D.connected?"--ok":"--mute"})"></span> ${D.connected?"Stream Deck XL connected":"No Stream Deck connected"}</span></div>
      <div class="deck"><div class="keys xl">${keys}</div></div>
      <div class="hint">Click a key to press it, as on the deck. Hold New game for two seconds. The deck draws these keys in its own skin.</div></section>
    <section class="panel"><div class="ptitle u">The deck</div>
      <div class="field"><div class="l u">Skin</div><div class="bar" style="margin-top:6px">${skins.map(([k,l]) => `<button class="btn u ${D.skin===k?"acc":""}" data-act="deckskin" data-v="${k}">${l}</button>`).join("")}</div></div>
      <div class="field" style="margin-top:10px"><div class="l u">Brightness</div><div class="bar" style="margin-top:6px">${[10,40,70,100].map(b => `<button class="btn u ${D.brightness===b?"acc":""}" data-act="deckbright" data-v="${b}">${b} %</button>`).join("")}</div></div>
    </section></div>`);
}

function phone(){
  const pads = S.slots.map(s => {
    const {played,total} = counts(s), playing = S.now && S.now.kind === "slot" && S.now.id === s.id ? s.tracks[S.now.i] : null;
    const nx = s.next != null ? s.tracks[s.next] : null, done = !playing && !nx, show = playing || nx;
    return `<div class="pp ${playing?"live":""} ${done?"done":""}${photo(s)}" style="--c:var(${s.c})" data-act="slot" data-id="${s.id}"><div class="name u">${icon(s.ic,20)}${s.name}</div>
      <div class="nx2 cvrow">${done?"All played":`${cover(show.t,28)}<span class="ell">${playing?"▶ "+playing.t:nx.t}</span>`}</div><div class="cnt u num">${played}/${total}</div></div>`;
  }).join("");
  const n = S.now, t = n && trackOf(n), end = t ? endOf(t) : 1;
  return `<div class="ph-top"><div class="lc ph-elbow"></div><span class="brand u"><img src="${LOGO}" alt="">RinkDJ</span>
      <span class="ph-st u">${S.session || "Not saved"}${S.dirty ? " ·" : ""}</span>
      <details class="ph-set"><summary aria-label="Settings">⚙</summary><div class="menu">
        <label class="u">Skin <select id="skin">${["lcars","solarized-dark","solarized-light"].map(k=>`<option ${k===S.skin?"selected":""}>${k}</option>`).join("")}</select></label>
        <span class="toggle u" data-act="covers"><span class="sw ${S.covers?"":"off"}"></span>Cover art</span>
        ${innerWidth >= 1000 ? `<button class="btn u" data-act="nav" data-v="in-game">Desktop view</button>` : ""}
        <span class="u ${S.conn?"":"sim"}" style="font-size:11px">${S.conn?"Engine "+location.host:"Engine offline"}</span></div></details></div>
    ${scoreboard(true)}
    <section class="ph-now"><div class="u lbl">${t ? `Now playing · <span style="color:var(${n.kind==="queue"?"--acc":slot(n.id).c})">${n.kind==="queue"?"Queue":slot(n.id).name}</span>${n.fade?" · fading":""}` : "Silence"}</div>
      <div class="cvrow" style="margin-top:4px">${t?cover(t.t,44):""}<div class="t u">${t?t.t:"Press a slot"}</div></div><div class="bar"><i id="np-fill" style="width:0"></i></div>
      <div class="tm num"><span id="np-pos">${t?fmt(n.pos):""}</span><span id="np-rem">${t?"−"+fmt(end-n.pos):""}</span></div></section>
    <div class="rinkbox v"><div class="ph-pads"><i class="mk vb1"></i><i class="mk vrl"></i><i class="mk vb2"></i>${pads}</div></div>
    <div class="ph-foot"><button class="btn u" data-act="pause">${n&&n.paused?"▶":"❚❚"}</button><button class="btn u" data-act="next">⏭ Next</button><button class="btn red u" style="flex:1" data-act="fade">Fade out</button></div>`;
}

// ---------- render ----------
const narrow = () => innerWidth < 1000;
function render(){
  document.documentElement.dataset.skin = S.skin;
  const ph = narrow() || S.view === "phone";
  document.body.classList.toggle("phone", ph);
  document.body.classList.toggle("nocovers", !S.covers);
  const open = app.querySelector(".ph-set")?.open;
  const typed = {}, focus = document.activeElement?.id;
  for (const i of app.querySelectorAll("input")) if (i.id && i.dataset.dirty) typed[i.id] = i.value;
  if (ph && !narrow()){
    app.className = "phwrap";
    app.innerHTML = `<button class="btn u" data-act="nav" data-v="in-game">← Desktop view</button><div class="phoneframe"><div class="app">${phone()}</div></div>
      <div class="hint">The phone remote, as it looks on a phone. Open this page on a phone to get it full screen.</div>`;
  } else {
    app.className = "app";
    app.innerHTML = ph ? phone() : ({"in-game":game, planning:plan, tracks, deck, sessions}[S.view] || game)();
  }
  if (open && app.querySelector(".ph-set")) app.querySelector(".ph-set").open = true;
  for (const [id, v] of Object.entries(typed)){ const i = document.getElementById(id); if (i){ i.value = v; i.dataset.dirty = 1; } }
  if (focus && document.getElementById(focus)?.tagName === "INPUT") document.getElementById(focus).focus();
  drawWave(); live();
}
function live(){
  const n = S.now, t = n && trackOf(n), f = document.getElementById("np-fill");
  if (t && f){
    f.style.width = (n.pos / t.dur * 100) + "%";
    f.style.opacity = n.fade ? Math.max(.15, n.fade / 3) : 1;
    const p = document.getElementById("np-pos"), r = document.getElementById("np-rem");
    if (p) p.textContent = fmt(n.pos); if (r) r.textContent = "−" + fmt(endOf(t) - n.pos);
  }
  const c = document.getElementById("clk"); if (c) c.textContent = fmt(S.clock);
}
function drawWave(){
  const c = document.getElementById("wave"); if (!c) return;
  const t = slot(S.sel.slot)?.tracks[S.sel.track]; if (!t) return;
  const w = c.clientWidth, h = c.clientHeight, d = devicePixelRatio; c.width = w*d; c.height = h*d;
  const g = c.getContext("2d"); g.scale(d,d);
  const css = n => getComputedStyle(document.documentElement).getPropertyValue(n).trim();
  const st = t.start / t.dur, en = endOf(t) / t.dur;
  if (t.src === "spotify"){
    g.fillStyle = css("--line"); g.fillRect(0, h/2-5, w, 10);
    g.fillStyle = css("--warn"); g.fillRect(st*w, h/2-5, (en-st)*w, 10);
  } else {
    let s = 0; for (const ch of t.t) s = (s*31 + ch.charCodeAt(0)) % 2147483647; s = s || 7;
    const rnd = () => (s = (s*16807) % 2147483647) / 2147483647, n = 200, bw = w/n;
    for (let i = 0; i < n; i++){
      const x = i/n, env = .35 + .65*Math.abs(Math.sin(x*9.3 + s%5))*(.6 + .4*Math.sin(x*3.1 + 1));
      const a = Math.max(.06, env*(.55 + .45*rnd()))*h*.9;
      g.fillStyle = x >= st && x <= en ? css("--warn") : css("--line");
      g.fillRect(i*bw + 1, (h-a)/2, Math.max(1, bw-2), a);
    }
  }
  g.fillStyle = css("--strong"); g.fillRect(st*w - 1, 0, 3, h);
  g.font = "bold 11px " + css("--font"); g.fillText("START", st*w + 5, 12);
  if (S.now && trackOf(S.now) === t){ g.fillStyle = css("--danger"); g.fillRect(S.now.pos / t.dur * w - 1, 0, 2, h); }
}
let tt;
function toast(msg){ toastEl.textContent = msg; toastEl.classList.add("on"); clearTimeout(tt); tt = setTimeout(() => toastEl.classList.remove("on"), 2400); }

// ---------- input: what changes the game goes to the engine; view settings stay here ----------
function act(el, e){
  const a = el.dataset.act, d = el.dataset;
  const cmd = {slot:{cmd:"play_slot", slot:d.id}, fade:{cmd:"fade"}, next:{cmd:"next"}, pause:{cmd:"pause"}, panic:{cmd:"panic"},
    auto:{cmd:"auto", on:!S.auto}, clock:{cmd:"clock_toggle"}, period:{cmd:"period_next"}, reshuffle:{cmd:"reshuffle"}, newgame:{cmd:"new_game"},
    setnext:{cmd:"set_next", slot:d.id, i:+d.i}, qrow:{cmd:"queue_row", i:+d.i},
    score:{cmd:"score", team:d.team, delta:e.type === "contextmenu" ? -1 : 1},
    nudge:{cmd:"nudge_start", slot:S.sel.slot, i:S.sel.track, delta:+d.d}, preview:{cmd:"preview", slot:S.sel.slot, i:S.sel.track}}[a];
  if (cmd) return send(cmd);
  if (a === "teams"){
    const v = id => document.getElementById(id).value;
    for (const i of app.querySelectorAll("input[id^=team-]")) delete i.dataset.dirty;
    return send({cmd:"teams", home:{name:v("team-home-name"), short:v("team-home-short")}, away:{name:v("team-away-name"), short:v("team-away-short")}});
  }
  if (a === "ssave") return send({cmd:"session_save"});
  if (a === "splogin"){ S.wantLogin = true; return send({cmd:"spotify_login"}); }
  if (a === "spopen"){ if (S.spotify.url) window.open(S.spotify.url, "_blank", "noopener"); return; }
  if (a === "splogout") return send({cmd:"spotify_logout"});
  if (a === "spcode" || a === "addlink"){
    const i = document.getElementById(a === "spcode" ? "spotify-paste" : "add-link"), v = i.value.trim();
    if (!v) return toast(a === "spcode" ? "Paste the address the browser ended up at" : "Paste a Spotify link");
    i.value = ""; delete i.dataset.dirty;
    return send(a === "spcode" ? {cmd:"spotify_code", url:v} : {cmd:"add_link", slot:S.sel.slot, link:v});
  }
  if (a === "ssaveas"){
    const i = document.getElementById("session-name"), name = i.value.trim();
    if (!name) return toast("Type a name for the session");
    const overwrite = S.arm === "overwrite:" + name;
    if (overwrite){ S.arm = null; }
    return send({cmd:"session_save", name, overwrite});
  }
  if (a === "sload"){
    const k = (d.fresh ? "fresh:" : "load:") + d.name;
    if ((S.now || S.dirty) && S.arm !== k){ arm(k); return toast(S.now ? "Music is playing: click again to stop it and load" : "This session has unsaved changes: click again to load anyway"); }
    S.arm = null;
    return send({cmd:"session_load", name:d.name, fresh:!!d.fresh});
  }
  if (a === "sdel"){
    const k = "del:" + d.name;
    if (S.arm !== k){ arm(k); return toast("Click again to delete " + d.name); }
    S.arm = null;
    return send({cmd:"session_delete", name:d.name});
  }
  if (a === "nav"){ S.view = d.v; if (location.hash !== "#" + S.view) history.replaceState(null, "", "#" + S.view); }
  else if (a === "covers"){ S.covers = !S.covers; save(); }
  else if (a === "tab"){ S.sel.slot = d.id; S.sel.track = 0; }
  else if (a === "seltrack"){ S.sel.track = +d.i; }
  else if (a === "setstart"){
    const t = slot(S.sel.slot).tracks[S.sel.track];
    if (S.now && trackOf(S.now) === t) return send({cmd:"set_start", slot:S.sel.slot, i:S.sel.track, start:S.now.pos});
    return toast("Preview the track first, then set the start while it plays");
  }
  else if (a === "deckskin") return send({cmd:"deck_skin", skin:d.v});
  else if (a === "deckbright") return send({cmd:"deck_brightness", value:+d.v});
  else if (a === "todo") return toast("Not yet");
  render();
}
document.addEventListener("click", e => { const el = e.target.closest("[data-act]"); if (el) act(el, e); });
// deck keys go down and up, so that New game can be held (SD-06)
let dkDown = null;
document.addEventListener("pointerdown", e => { const el = e.target.closest("[data-dk]"); if (el && e.button === 0){ dkDown = +el.dataset.dk; send({cmd:"deck_press", key:dkDown, down:true}); } });
addEventListener("pointerup", () => { if (dkDown != null){ send({cmd:"deck_press", key:dkDown, down:false}); dkDown = null; } });
addEventListener("pointercancel", () => { if (dkDown != null){ send({cmd:"deck_press", key:dkDown, down:false}); dkDown = null; } });
document.addEventListener("contextmenu", e => { const el = e.target.closest('[data-act="score"]'); if (el){ e.preventDefault(); act(el, e); } });
document.addEventListener("input", e => { if (e.target.matches("input")){ e.target.dataset.dirty = 1; if (e.target.id === "session-name" && S.arm?.startsWith("overwrite:")){ S.arm = null; render(); } } });
// Enter in a field presses its button
document.addEventListener("keydown", e => {
  const enter = {"add-link":"addlink", "spotify-paste":"spcode", "session-name":"ssaveas"}[e.target.id];
  if (e.key === "Enter" && enter){ e.preventDefault(); app.querySelector(`[data-act="${enter}"]`)?.click(); }
}, true);
document.addEventListener("change", e => { if (e.target.id === "skin"){ S.skin = e.target.value; save(); render(); } });
document.addEventListener("keydown", e => {
  if (e.target.closest("input,select,textarea")) return;
  const f = /^F([1-8])$/.exec(e.key);
  if (f){ e.preventDefault(); if (S.slots[+f[1]-1]) send({cmd:"play_slot", slot:S.slots[+f[1]-1].id}); }
  else if (e.key === "Escape") send({cmd:"fade"});
  else if (e.key === " "){ e.preventDefault(); send({cmd:"pause"}); }
  else if (e.key === "Enter" && e.target.dataset?.act){ act(e.target, e); }
});
addEventListener("resize", () => render());
addEventListener("hashchange", () => { const v = location.hash.slice(1); if (NAV.some(n => n[2] === v)){ S.view = v; render(); } });

// ---------- boot: skin and cover art are this controller's own, remembered in this browser ----------
function save(){ try { localStorage.setItem("rinkdj-web", JSON.stringify({skin:S.skin, covers:S.covers})); } catch {} }
try { const p = JSON.parse(localStorage.getItem("rinkdj-web") || "{}"); if (p.skin) S.skin = p.skin; if (typeof p.covers === "boolean") S.covers = p.covers; } catch {}
{ const v = location.hash.slice(1); if (NAV.some(n => n[2] === v)) S.view = v; }
render();
connect();
}
