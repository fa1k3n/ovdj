// RinkDJ clickable prototype: the engine's behaviour simulated in the page (no audio).
// State lives in S; every action changes S and calls render(); a timer moves the playhead and the clock.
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
  next:`<path d="M5 5l9 7-9 7zM17 5v14"/>`, vol:`<path d="M3 9h4l5-4v14l-5-4H3z"/><path d="M16 9a4 4 0 0 1 0 6"/>`,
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
const LOGO = "data:image/svg+xml,"+encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><rect width="256" height="256" rx="56" fill="#151b23"/><path d="M34 92 V62 a26 26 0 0 1 26 -26 H150 v14 H64 a14 14 0 0 0 -14 14 V92 Z" fill="#b48a5a"/><rect x="158" y="36" width="30" height="14" rx="7" fill="#8a7fa3"/><rect x="196" y="36" width="26" height="14" rx="7" fill="#6f8f8c"/><path d="M62 118 v20 a42 14 0 0 0 84 0 v-20 Z" fill="#2b333e"/><ellipse cx="104" cy="118" rx="42" ry="14" fill="#3d4754"/><g fill="none" stroke="#c9a46e" stroke-width="7" stroke-linecap="round"><path d="M162 104 a40 40 0 0 1 0 44"/><path d="M180 92 a60 60 0 0 1 0 68" opacity=".7"/><path d="M198 80 a80 80 0 0 1 0 92" opacity=".45"/></g><rect x="34" y="186" width="44" height="30" rx="15" fill="#b07a62"/><rect x="86" y="186" width="44" height="30" rx="15" fill="#6f8f8c"/><rect x="138" y="186" width="44" height="30" rx="15" fill="#8a7fa3"/><rect x="192" y="188" width="30" height="26" rx="13" fill="none" stroke="#4a5563" stroke-width="4" stroke-dasharray="7 5"/></svg>`);

// ---------- state (all made up) ----------
const T = (t,a,src,dur,start=0,len=0,st="w") => ({t,a,src,dur,start,len,st});
function seed(){
  return {
    view:"in-game", skin:"lcars", covers:true, speed:1, auto:true,
    score:{home:2, away:1}, period:2, clock:767, clockRun:false,
    sel:{slot:"home", track:0, key:0},
    slots:[
      {id:"home",name:"Home goal",c:"--home",mode:"sequence",keys:"F1 · K1",ic:"goal",team:"home",interrupt:true,next:2,tracks:[
        T("Goal Horn Anthem","The Ice Kings","local",167,42.5,20,"x"),T("Light the Lamp","Norrby Brass","local",150,65,18,"x"),T("Top Shelf","Pale Harbour","spotify",201,58.2,22)]},
      {id:"away",name:"Away goal",c:"--away",mode:"random",keys:"F2 · K2",ic:"goal",team:"away",interrupt:true,next:1,tracks:[
        T("Polite Applause","Sundby Brass","local",95,3,15,"x"),T("Quiet Clap","Marlow & Fisk","spotify",120,10,15)]},
      {id:"pause",name:"Pause music",c:"--pause",mode:"shuffle",keys:"F3 · K3",ic:"puck",next:5,tracks:[
        T("Faceoff Fever","Sundby Brass","local",118,0,0,"x"),T("Crosscheck","Iron Valley","local",135,5,0,"x"),T("Icebreaker","Lena Brask","spotify",190,12,0,"x"),
        T("Neutral Zone","Pale Harbour","spotify",204,0,0,"x"),T("Blue Line Blues","Marlow & Fisk","spotify",201),T("Northern Engine","The Ice Kings","local",167,12),
        T("Zamboni Dreams","Pale Harbour","spotify",242,31),T("Overtime Heart","Lena Brask","stream",228,44),T("Slapshot Swing","Norrby Brass","local",176),
        T("Glass Rattle","Iron Valley","local",149,8),T("Bench Clearer","The Ice Kings","spotify",188),T("Odd-Man Rush","Sundby Brass","local",161,4)]},
      {id:"pen",name:"Penalty",c:"--pen",mode:"random",keys:"F4 · K6",ic:"box",next:1,tracks:[
        T("Two Minutes","Iron Valley","local",140,20,25,"x"),T("Sin Bin Shuffle","Norrby Brass","local",132,15,25),T("Hooking Blues","Marlow & Fisk","spotify",210,40,25),
        T("Boarding Pass","Pale Harbour","spotify",188,22,25),T("Delay of Game","Lena Brask","local",171,9,25)]},
      {id:"pp",name:"Power play",c:"--warn",mode:"sequence",keys:"F5 · K7",ic:"pp",next:0,tracks:[
        T("Full Strength","The Ice Kings","local",180,30,30),T("Man Up","Iron Valley","spotify",199,12,30),T("Five on Four","Sundby Brass","local",155,0,30),T("Extra Skater","Pale Harbour","spotify",211,48,30)]},
      {id:"to",name:"Timeout",c:"--blue",mode:"random",keys:"F6 · K8",ic:"timeout",next:1,tracks:[
        T("Breather","Lena Brask","local",120,0,30,"x"),T("Catch Your Breath","Marlow & Fisk","spotify",203,35,30),T("Thirty Seconds","Norrby Brass","local",98,0,30),
        T("Huddle","Iron Valley","local",143,14,30),T("Clipboard","Pale Harbour","spotify",176,20,30),T("Regroup","The Ice Kings","local",160,6,30)]},
      {id:"int",name:"Intermission",c:"--ok",mode:"playlist",keys:"F7 · K11",ic:"zamboni",continuous:true,next:0,tracks:[
        T("Long Break Mix","Various","stream",612),T("Ice Resurface","Pale Harbour","spotify",233),T("Hot Dog Line","Sundby Brass","local",187),
        T("Chuck-a-Puck","Norrby Brass","local",165),T("Kiss Cam","Lena Brask","spotify",214),T("Fifty-Fifty Draw","Iron Valley","local",178)]},
      {id:"warm",name:"Warm-up",c:"--warm",mode:"playlist",keys:"F8 · K12",ic:"skate",continuous:true,next:null,tracks:[
        T("Skate Out","The Ice Kings","local",190,0,0,"x"),T("Line Rush","Iron Valley","local",172,0,0,"x"),T("Pucks Out","Pale Harbour","spotify",205,0,0,"x"),T("Stretch","Lena Brask","local",160,0,0,"x")]},
    ],
    queue:[
      T("Rink Rat Rock","Iron Valley","local",171,0,0,"x"),T("Twig and Twine","Lena Brask","spotify",196,6,0,"x"),
      T("Mezzanine Lights","Pale Harbour","spotify",224,12),T("Last Shift","The Ice Kings","local",183,0),
      T("Sweater Weather Waltz","Sundby Brass","stream",205,20),T("Backcheck Boogie","Norrby Brass","local",158,4),
    ],
    now:{kind:"slot", id:"pause", i:4, pos:72, paused:false, fade:0, preview:false},
    resume:null,
  };
}
let S;

// ---------- engine (simulated) ----------
const slot = id => S.slots.find(s => s.id === id);
const trackOf = n => n.kind === "queue" ? S.queue[n.i] : slot(n.id).tracks[n.i];
const endOf = t => t.len ? Math.min(t.dur, t.start + t.len) : t.dur;
const isNow = (kind, id, i) => S.now && S.now.kind === kind && (kind === "queue" || S.now.id === id) && S.now.i === i;
const fmt = s => { s = Math.max(0, Math.round(s)); return `${Math.floor(s/60)}:${String(s%60).padStart(2,"0")}`; };
const fmt1 = s => `${Math.floor(s/60)}:${(s%60).toFixed(1).padStart(4,"0")}`;

function pickNext(s){
  const w = s.tracks.map((t,i) => i).filter(i => s.tracks[i].st === "w" && !isNow("slot", s.id, i));
  s.next = !w.length ? null : (s.mode === "random" || s.mode === "shuffle") ? w[Math.floor(Math.random()*w.length)] : w[0];
}
function markPlayed(n){ if (n && !n.preview) trackOf(n).st = "x"; }
function start(n){
  S.now = {...n, pos: trackOf(n).start, paused:false, fade:0, preview: !!n.preview};
  if (n.kind === "slot" && !n.preview) pickNext(slot(n.id));
}
function playSlot(id){
  const s = slot(id);
  if (isNow("slot", id, S.now?.i) && !S.now.preview){ S.now.pos = trackOf(S.now).start; return toast(`${s.name}: restarted`); }
  if (s.next == null){ s.tracks.forEach(t => t.st = "w"); pickNext(s); toast(`${s.name}: all played, starting from the top`); }
  if (s.interrupt && S.now && !(S.now.kind === "slot" && slot(S.now.id).interrupt)) S.resume = {...S.now};
  else markPlayed(S.now);
  if (s.team) S.score[s.team]++;
  start({kind:"slot", id, i:s.next});
}
function playQueue(i){
  if (i == null) i = S.queue.findIndex((q, j) => q.st === "w" && !isNow("queue", null, j));
  if (i < 0){ S.now = null; return toast("The queue is empty"); }
  markPlayed(S.now); S.resume = null;
  start({kind:"queue", i});
}
function finish(){
  const n = S.now; markPlayed(n); S.now = null;
  if (S.resume){ S.now = {...S.resume, paused:false, fade:0}; S.resume = null; return toast(`Back to ${trackOf(S.now).t}`); }
  if (n.kind === "slot" && slot(n.id).continuous && slot(n.id).next != null) return start({kind:"slot", id:n.id, i:slot(n.id).next});
  if (S.auto && !n.preview) playQueue();
}
function next(){
  const n = S.now;
  if (n && n.kind === "slot" && slot(n.id).continuous && slot(n.id).next != null){ markPlayed(n); return start({kind:"slot", id:n.id, i:slot(n.id).next}); }
  markPlayed(n); S.now = null; S.resume = null; playQueue();
}
function fade(){ if (S.now && !S.now.fade){ S.now.fade = 3; S.now.paused = false; } }
function panic(){ markPlayed(S.now); S.now = null; S.resume = null; toast("Stopped"); }
function newGame(){
  S.slots.forEach(s => { s.tracks.forEach(t => t.st = "w"); });
  S.queue.forEach(q => q.st = "w");
  S.now = null; S.resume = null; S.score = {home:0, away:0}; S.period = 1; S.clock = 1200; S.clockRun = false;
  S.slots.forEach(pickNext);
  toast("New game: played marks cleared, score 0–0");
}
function reshuffle(){
  S.slots.filter(s => s.mode === "random" || s.mode === "shuffle").forEach(s => {
    const keep = s.tracks.filter((t,i) => t.st !== "w" || isNow("slot", s.id, i)), wait = s.tracks.filter((t,i) => t.st === "w" && !isNow("slot", s.id, i));
    for (let i = wait.length - 1; i > 0; i--){ const j = Math.floor(Math.random()*(i+1)); [wait[i], wait[j]] = [wait[j], wait[i]]; }
    const playing = S.now && S.now.kind === "slot" && S.now.id === s.id ? s.tracks[S.now.i] : null;
    s.tracks = keep.concat(wait);
    if (playing) S.now.i = s.tracks.indexOf(playing);
    pickNext(s);
  });
  toast("Waiting tracks reshuffled");
}

// ---------- views ----------
const tag = src => `<span class="tag src-${src} u">${src}</span>`;
const NAV = [["01","In-game","in-game","--acc"],["02","Planning","planning","--away"],["03","Tracks","tracks","--pause"],["04","Deck","deck","--home"],["05","Phone","phone","--blue"]];

function scoreboard(small=false){
  return `<div class="match sb ${small?"sm":""}">
    <span class="tm h"><span class="dot" style="background:var(--home)"></span><b class="u">NOR</b></span>
    <span class="led sc num" data-act="score" data-team="home" title="Click +1, right-click −1">${S.score.home}</span>
    <span class="mid"><span class="u per" data-act="period" title="Next period">${S.period > 3 ? "Overtime" : "Period " + S.period}</span><span class="led clk num" id="clk" data-act="clock" title="Start or stop the clock">${fmt(S.clock)}</span></span>
    <span class="led sc num" data-act="score" data-team="away" title="Click +1, right-click −1">${S.score.away}</span>
    <span class="tm a"><b class="u">HAM</b><span class="dot" style="background:var(--away)"></span></span></div>`;
}
function frame(inner){
  const nav = NAV.map(([n,l,v,c]) => `<a class="u ${v===S.view?"on":""}" style="--c:var(${c})" data-act="nav" data-v="${v}" tabindex="0"><i class="lc">${n}</i>${l}</a>`).join("");
  return `<header class="head">
    <div class="lc elbow"><b>RINK-DJ 2.0</b></div>
    <div class="lc hbar"><i style="width:38%"></i><i style="width:7%;background:var(--pause)"></i><i style="width:12%;background:var(--away)"></i><i style="flex:1;background:var(--home)"></i></div>
    <div class="brand u"><img src="${LOGO}" alt="">RinkDJ</div>
    ${scoreboard()}
    <div class="status u"><span><span class="dot" style="background:var(--ok)"></span>Engine</span><span><span class="dot" style="background:var(--ok)"></span>Spotify</span><span><span class="dot" style="background:var(--ok)"></span>Deck</span></div>
  </header>
  <nav class="nav">${nav}<div class="grow lc"></div></nav>
  <main class="main">${inner}</main>
  <footer class="foot">
    <div class="lc elbow"></div><div class="lc fbar"><i style="width:20%"></i><i style="width:9%;background:var(--blue)"></i><i style="flex:1;background:var(--acc)"></i></div>
    <span class="u">Skin <select id="skin" aria-label="Skin">${["lcars","solarized-dark","solarized-light"].map(k=>`<option ${k===S.skin?"selected":""}>${k}</option>`).join("")}</select></span>
    <span class="toggle u" data-act="covers"><span class="sw ${S.covers?"":"off"}"></span>Cover art</span>
    <span class="toggle u" data-act="speed"><span class="sw ${S.speed>1?"":"off"}"></span>Time ×10</span>
    <span class="u sim">Prototype: playback is simulated, no audio</span>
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
    return `<div class="pad big ${playing?"live":""} ${done?"done":""}" style="--c:var(${s.c})" data-act="slot" data-id="${s.id}" tabindex="0">
      <div class="ph"><span class="name u">${icon(s.ic,24)}${s.name}</span><span class="key num">${s.team?`<b class="u">${s.team==="home"?"Norrby":"Hammarvik"}</b> · `:""}${s.keys}</span></div>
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

function tracks(){
  const s = slot(S.sel.slot), t = s.tracks[S.sel.track] || s.tracks[0];
  const tabs = S.slots.map(x => `<span class="u ${x.id===s.id?"on":""}" style="--c:var(${x.c})" data-act="tab" data-id="${x.id}">${icon(x.ic,16)}${x.name}</span>`).join("");
  const rows = s.tracks.map((x,i) => `<tr class="${x===t?"sel":""}"><td class="t" data-act="seltrack" data-i="${i}"><div class="cvrow">${cover(x.t,34,x.st==="x")}<div>${x.t}<div style="font-weight:400;color:var(--mute)">${x.a}</div></div></div></td><td>${tag(x.src)}</td><td class="num">${fmt1(x.start)}</td><td class="num">${x.len?x.len+" s":"full"}</td><td class="num">${x.st==="x"?"✓":""}</td></tr>`).join("");
  return frame(`<div style="display:grid;grid-template-rows:auto 1fr;gap:14px;min-height:0">
    <div class="tabs">${tabs}</div>
    <div class="tracks">
      <section class="panel" style="overflow:auto"><div class="ptitle u">${s.name} · pool <span>Play order: <b style="color:var(--strong)">${s.mode}</b></span></div>
        <table><tr><th class="u">Track</th><th class="u">Source</th><th class="u">Start</th><th class="u">Play</th><th class="u">Played</th></tr>${rows}</table>
        <div class="bar"><button class="btn acc u" data-act="todo">＋ Local file</button><button class="btn u" data-act="todo">＋ Spotify</button><button class="btn u" data-act="todo">＋ Stream URL</button></div></section>
      <section class="panel"><div class="ptitle u"><span class="cvrow">${cover(t.t,24)}Start point · ${t.t}</span>${tag(t.src)}</div>
        <div class="wave"><canvas id="wave"></canvas></div>
        <div class="times num"><span>0:00</span><span>Start <b>${fmt1(t.start)}</b></span><span>${fmt(t.dur)}</span></div>
        <div class="fields">
          <div class="field"><div class="l u">Start</div><div class="v num">${fmt1(t.start)}</div></div>
          <div class="field"><div class="l u">Play length</div><div class="v num">${t.len?t.len.toFixed(1)+" s":"Full track"}</div></div>
          <div class="field"><div class="l u">Fade out</div><div class="v num">2.5 s</div></div>
        </div>
        <div class="bar"><button class="btn acc u" data-act="preview">▶ Preview from start</button><button class="btn u" data-act="setstart">⇥ Start = playhead</button><button class="btn u num" data-act="nudge" data-d="-0.5">−0.5 s</button><button class="btn u num" data-act="nudge" data-d="0.5">+0.5 s</button></div>
        <div class="hint">${t.src==="spotify"?"Spotify gives no audio to draw: the timeline shows position only, and the start is sent as position_ms.":"Preview doesn't mark the track as played. Start = playhead works while this track plays."}</div></section>
    </div></div>`);
}

const KEYS = [["Home<br>goal","--home","goal","slot:home","Play pool “Home goal”, +1 home score, then resume"],["Away<br>goal","--away","goal","slot:away","Play pool “Away goal”, +1 away score"],["Pause<br>music","--pause","puck","slot:pause","Next track from “Pause music”"],["Next","--blue","next","next","Skip to the next track"],["Fade<br>out","--danger","fade","fade","Fade 3 s, then stop"],
  ["Penalty","--pen","box","slot:pen","Play pool “Penalty”"],["Power<br>play","--warn","pp","slot:pp","Play pool “Power play”"],["Timeout","--blue","timeout","slot:to","Play pool “Timeout”"],["Vol −","--mute","vol","vol","Volume down"],["Vol +","--mute","vol","vol","Volume up"],
  ["Inter-<br>mission","--ok","zamboni","slot:int","Start the intermission playlist"],["Warm-up","--warm","skate","slot:warm","Start the warm-up playlist"],[null],["Page<br>2","--line",null,"page","Next page of keys"],["Panic<br>stop","--danger","whistle","panic","Stop everything now"]];
function deck(){
  const keys = KEYS.map(([l,c,ic,act],i) => {
    if (!l) return `<div class="k empty">+</div>`;
    const sid = act.startsWith("slot:") ? act.slice(5) : null, s = sid && slot(sid);
    const live = s && S.now && S.now.kind === "slot" && S.now.id === sid;
    const nx = s && s.next != null ? s.tracks[s.next].t : "";
    if (sid === "pause" && S.covers && nx) return `<div class="k cvk ${i===S.sel.key?"sel":""} ${live?"on":""}" data-act="key" data-k="${i}" style="background-image:linear-gradient(rgba(0,0,0,.05),rgba(0,0,0,.75)),url('${coverURI(nx)}')">${icon(ic,20)}${l}<small>${nx}</small></div>`;
    const bg = S.skin === "lcars" ? `var(${c})` : `color-mix(in srgb,var(${c}) 80%,#000)`;
    return `<div class="k ${i===S.sel.key?"sel":""} ${live?"on":""}" data-act="key" data-k="${i}" style="background:${bg};${S.skin==="lcars"?"color:var(--on-acc)":""}">${icon(ic,22)}${l}${nx&&sid!=="int"&&sid!=="warm"?`<small>${nx}</small>`:""}</div>`;
  }).join("");
  const k = KEYS[S.sel.key];
  return frame(`<div class="deckwrap">
    <section><div class="ptitle u">Stream Deck MK.2 · 15 keys · page 1 of 2</div><div class="deck"><div class="keys">${keys}</div></div>
      <div class="hint">Click a key to press it, as on the real deck. Keys light up while their slot plays; K3 shows the cover of its next track.</div></section>
    <section class="panel"><div class="ptitle u">Key K${S.sel.key+1} · ${k[0].replace("<br>"," ").replace("-<br>","")}</div>
      <div class="fields" style="grid-template-columns:1fr 1fr;margin:0 0 12px">
        <div class="field"><div class="l u">Action</div><div class="v">${k[3].startsWith("slot:")?"Play slot":k[3]}</div></div>
        <div class="field"><div class="l u">Does</div><div class="v" style="font-size:14px">${k[4]}</div></div>
        <div class="field"><div class="l u">On press while playing</div><div class="v">Restart</div></div>
        <div class="field"><div class="l u">Long press</div><div class="v">Fade out</div></div>
      </div></section></div>`);
}

function phone(){
  const pads = S.slots.map(s => {
    const {played,total} = counts(s), playing = S.now && S.now.kind === "slot" && S.now.id === s.id ? s.tracks[S.now.i] : null;
    const nx = s.next != null ? s.tracks[s.next] : null, done = !playing && !nx, show = playing || nx;
    return `<div class="pp ${playing?"live":""} ${done?"done":""}" style="--c:var(${s.c})" data-act="slot" data-id="${s.id}"><div class="name u">${icon(s.ic,20)}${s.name}</div>
      <div class="nx2 cvrow">${done?"All played":`${cover(show.t,28)}<span class="ell">${playing?"▶ "+playing.t:nx.t}</span>`}</div><div class="cnt u num">${played}/${total}</div></div>`;
  }).join("");
  const n = S.now, t = n && trackOf(n), end = t ? endOf(t) : 1;
  return `<div class="ph-top"><div class="lc ph-elbow"></div><span class="brand u"><img src="${LOGO}" alt="">RinkDJ</span>
      <details class="ph-set"><summary aria-label="Settings">⚙</summary><div class="menu">
        <label class="u">Skin <select id="skin">${["lcars","solarized-dark","solarized-light"].map(k=>`<option ${k===S.skin?"selected":""}>${k}</option>`).join("")}</select></label>
        <span class="toggle u" data-act="covers"><span class="sw ${S.covers?"":"off"}"></span>Cover art</span>
        <span class="toggle u" data-act="speed"><span class="sw ${S.speed>1?"":"off"}"></span>Time ×10</span>
        ${innerWidth >= 1000 ? `<button class="btn u" data-act="nav" data-v="in-game">Desktop view</button>` : ""}
        <span class="u sim" style="font-size:11px">Prototype: no audio</span></div></details></div>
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
  if (ph && !narrow()){
    app.className = "phwrap";
    app.innerHTML = `<button class="btn u" data-act="nav" data-v="in-game">← Desktop view</button><div class="phoneframe"><div class="app">${phone()}</div></div>
      <div class="hint">The phone remote, as it looks on a phone. Open this page on a phone to get it full screen.</div>`;
  } else {
    app.className = "app";
    app.innerHTML = ph ? phone() : ({"in-game":game, planning:plan, tracks, deck}[S.view] || game)();
  }
  if (open && app.querySelector(".ph-set")) app.querySelector(".ph-set").open = true;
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
  const t = slot(S.sel.slot).tracks[S.sel.track]; if (!t) return;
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

// ---------- input ----------
function act(el, e){
  const a = el.dataset.act;
  if (a === "slot") playSlot(el.dataset.id);
  else if (a === "fade") fade();
  else if (a === "next") next();
  else if (a === "pause"){ if (S.now) S.now.paused = !S.now.paused; }
  else if (a === "panic") panic();
  else if (a === "nav"){ S.view = el.dataset.v; if (location.hash !== "#" + S.view) history.replaceState(null, "", "#" + S.view); }
  else if (a === "covers"){ S.covers = !S.covers; save(); }
  else if (a === "speed"){ S.speed = S.speed > 1 ? 1 : 10; toast(S.speed > 1 ? "Time runs ten times faster" : "Real time"); }
  else if (a === "auto"){ S.auto = !S.auto; }
  else if (a === "score"){ S.score[el.dataset.team] = Math.max(0, S.score[el.dataset.team] + (e.type === "contextmenu" ? -1 : 1)); }
  else if (a === "clock"){ S.clockRun = !S.clockRun; toast(S.clockRun ? "Clock running" : "Clock stopped"); }
  else if (a === "period"){ S.period = S.period > 3 ? 1 : S.period + 1; S.clock = S.period > 3 ? 300 : 1200; S.clockRun = false; }
  else if (a === "setnext"){
    const s = slot(el.dataset.id), i = +el.dataset.i, t = s.tracks[i];
    if (isNow("slot", s.id, i)) return toast("That one is playing");
    if (t.st === "x"){ t.st = "w"; if (s.next == null) s.next = i; toast(`${t.t}: not played`); }
    else { s.next = i; toast(`${t.t} is next in ${s.name}`); }
  }
  else if (a === "qrow"){
    const i = +el.dataset.i, q = S.queue[i];
    if (isNow("queue", null, i)) return;
    if (q.st === "x"){ q.st = "w"; toast(`${q.t}: not played`); } else playQueue(i);
  }
  else if (a === "reshuffle") reshuffle();
  else if (a === "newgame") newGame();
  else if (a === "tab"){ S.sel.slot = el.dataset.id; S.sel.track = 0; }
  else if (a === "seltrack"){ S.sel.track = +el.dataset.i; }
  else if (a === "nudge"){ const t = slot(S.sel.slot).tracks[S.sel.track]; t.start = Math.max(0, Math.min(t.dur - 1, t.start + +el.dataset.d)); }
  else if (a === "setstart"){
    const t = slot(S.sel.slot).tracks[S.sel.track];
    if (S.now && trackOf(S.now) === t){ t.start = Math.round(S.now.pos * 10) / 10; toast(`Start set to ${fmt1(t.start)}`); } else return toast("Preview the track first, then set the start while it plays");
  }
  else if (a === "preview"){ markPlayed(S.now); S.resume = null; start({kind:"slot", id:S.sel.slot, i:S.sel.track, preview:true}); }
  else if (a === "key"){
    S.sel.key = +el.dataset.k; const k = KEYS[S.sel.key][3];
    if (k.startsWith("slot:")) playSlot(k.slice(5)); else if (k === "next") next(); else if (k === "fade") fade(); else if (k === "panic") panic(); else toast("Not in the prototype");
  }
  else if (a === "todo") return toast("Not in the prototype");
  render();
}
document.addEventListener("click", e => { const el = e.target.closest("[data-act]"); if (el) act(el, e); });
document.addEventListener("contextmenu", e => { const el = e.target.closest('[data-act="score"]'); if (el){ e.preventDefault(); act(el, e); } });
document.addEventListener("change", e => { if (e.target.id === "skin"){ S.skin = e.target.value; save(); render(); } });
document.addEventListener("keydown", e => {
  if (e.target.closest("input,select,textarea")) return;
  const f = /^F([1-8])$/.exec(e.key);
  if (f){ e.preventDefault(); playSlot(S.slots[+f[1]-1].id); render(); }
  else if (e.key === "Escape"){ fade(); render(); }
  else if (e.key === " "){ e.preventDefault(); if (S.now){ S.now.paused = !S.now.paused; render(); } }
  else if (e.key === "Enter" && e.target.dataset?.act){ act(e.target, e); }
});
addEventListener("resize", () => render());
addEventListener("hashchange", () => { const v = location.hash.slice(1); if (NAV.some(n => n[2] === v)){ S.view = v; render(); } });

// ---------- time ----------
setInterval(() => {
  const dt = .2;
  if (S.clockRun){ S.clock = Math.max(0, S.clock - dt*S.speed); if (!S.clock) S.clockRun = false; }
  const n = S.now;
  if (n && n.fade){ n.fade -= dt; n.pos += dt*S.speed; if (n.fade <= 0){ markPlayed(n); S.now = null; S.resume = null; render(); return; } }
  else if (n && !n.paused){ n.pos += dt*S.speed; if (n.pos >= endOf(trackOf(n))){ finish(); render(); return; } }
  live();
}, 200);

// ---------- boot: skin and covers are remembered in this browser; the rest survives a republish through claude.hot ----------
function save(){ try { localStorage.setItem("rinkdj-proto", JSON.stringify({skin:S.skin, covers:S.covers})); } catch {} }
function boot(data){
  S = data && data.slots ? data : seed();
  try { const p = JSON.parse(localStorage.getItem("rinkdj-proto") || "{}"); if (p.skin) S.skin = p.skin; if (typeof p.covers === "boolean") S.covers = p.covers; } catch {}
  const v = location.hash.slice(1); if (NAV.some(n => n[2] === v)) S.view = v;
  window.claude?.hot?.snapshot?.(() => S);
  render();
}
window.claude?.hot?.ready ? window.claude.hot.ready(boot) : boot(window.claude?.hot?.data ?? {});
}
