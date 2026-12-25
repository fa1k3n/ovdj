// The splash's picture (#131, #348; the mockup is design/mockup-348): a puck, a skate and a bandy ball swing in from their sides and
// go round a record, sink into it as its grooves, and the stick swings in as its tonearm. All of it is our own drawing.
.pragma library

// how long it takes, in seconds, and the room round the drawing for what comes in: left and right, above, below
var LENGTH = 3.8, SIDE = 70, ABOVE = 70, BELOW = 30

const ease = x => { x = Math.max(0, Math.min(1, x)); return x * x * (3 - 2 * x) }
const out = x => { x = Math.max(0, Math.min(1, x)); return 1 - Math.pow(1 - x, 3) }
const lerp = (a, b, q) => a + (b - a) * q
const at = (t, a, b) => ease((t - a) / (b - a)) // 0 before a, 1 after b
const mix = (a, b, q) => "rgb(" + a.map((x, i) => Math.round(lerp(x, b[i], q))).join(",") + ")"
const rgba = (a, q) => "rgba(" + a.join(",") + "," + q + ")"
const INK = [238, 243, 244], REC = [10, 21, 25], PUCK = [22, 24, 26], TEAL = [94, 234, 212], BALL = [240, 106, 58]
const cx = 230, cy = 150, R = 92

const TAU = 2 * Math.PI, RAD = Math.PI / 180
// how far the ring has turned round the record's centre, which it does from the first moment: evenly to 1.3 s, faster to 2,
// even to 2.5, slower to 3.6
const SLOW = .72 * TAU, FAST = 1.15 * TAU
function turned(t) {
    const a = Math.max(0, Math.min(.7, t - 1.3)), b = Math.max(0, Math.min(.5, t - 2)), d = Math.max(0, Math.min(1.1, t - 2.5))
    return SLOW * Math.min(t, 1.3) + SLOW * a + (FAST - SLOW) * a * a / 1.4 + FAST * (b + d - d * d / 2.2)
}
// dir and far: where it comes from, seen from the record's centre; at: when; takes: how long until it is in the ring;
// lift: held up a little on its way, clear of the credits; slot: its place in the ring, which turns. groove: where in the record it ends; end: the angle its groove ends at.
// These three are played on one and the same ice (#348).
const ITEMS = [
    { name: "puck", dir: 180, far: 330, at: 0, takes: 1.05, slot: 105, groove: .74, end: 260, col: [126, 140, 147] },
    { name: "skate", dir: -34, far: 500, lift: 100, at: .3, takes: .85, slot: 225, groove: .58, end: 266, col: [190, 208, 213] },
    { name: "ball", dir: 270, far: 430, at: .6, takes: 1.05, slot: -15, groove: .42, end: 272, col: BALL }]
for (const it of ITEMS) {
    it.more = ((it.end - it.slot - turned(9) / RAD) % 360 + 360) % 360 // what it turns more than the others, to end where the logo has it
    const lag = it.slot + turned(it.at) / RAD - it.dir
    it.lag = lag - 360 * Math.round((lag + 80) / 360) // it comes from dir, slower than the ring, and has the ring's speed when it is in it
}

/// The picture at t seconds, in the 640 × 360 of the drawing; what comes in is outside of it at first. `name` and `under` are the words.
function draw(c, t, name, under) {
    const circle = (x, y, r, fill, stroke, w) => { c.beginPath(); c.arc(x, y, r, 0, TAU)
        if (fill) { c.fillStyle = fill; c.fill() } if (stroke) { c.strokeStyle = stroke; c.lineWidth = w; c.stroke() } }
    const line = (x1, y1, x2, y2, col, w, cap) => { c.beginPath(); c.moveTo(x1, y1); c.lineTo(x2, y2); c.strokeStyle = col; c.lineWidth = w; c.lineCap = cap || "round"; c.stroke() }
    const oval = (x, y, r, f, fill, stroke, w) => { c.save(); c.translate(x, y); c.scale(1, f); c.beginPath(); c.arc(0, 0, r, 0, TAU); c.restore()
        if (fill) { c.fillStyle = fill; c.fill() } if (stroke) { c.strokeStyle = stroke; c.lineWidth = w; c.stroke() } }
    c.lineJoin = "round"
    // the ice is seen from the side a little, and from above when the record is there
    const flat = u => lerp(.56, 1, at(u, 2.45, 3.05))
    const angle = (it, u) => { const w = 1 - Math.max(0, Math.min(1, (u - it.at) / it.takes)); return (it.slot - it.lag * w * w + it.more * at(u, 2.3, 3.6)) * RAD + turned(u) }
    const place = (it, u) => { // in an arc that becomes the ring, with no stop; then into its groove
        const w = 1 - Math.max(0, Math.min(1, (u - it.at) / it.takes)), n = angle(it, u), r = lerp(124, it.groove * R, at(u, 2.05, 2.7)) + (it.far - 124) * w * w
        return [cx + Math.cos(n) * r, cy + Math.sin(n) * r * flat(u) - (it.lift || 0) * w * (1 - w)]
    }

    // ---------- the record comes up under them
    const f = flat(t), my = cy, disc = at(t, .35, 1.1), rim = at(t, 2.3, 2.8)
    if (disc > 0) {
        c.globalAlpha = disc
        const r = R * lerp(.8, 1, disc), thick = 7 * Math.sqrt(1 - f * f)
        oval(cx, my + thick, r + 3, f, "rgb(4,9,11)")
        oval(cx, my, r + 5, f, null, rgba(REC, .8), 2)
        oval(cx, my, r, f, mix(REC, REC, 0), mix([44, 60, 67], INK, rim), lerp(2, 8, rim))
        c.globalAlpha = 1
    }
    // ---------- what each leaves behind: a tail on its way, and in the record its groove
    const groove = at(t, 1.95, 2.35), still = at(t, 2.6, 3.5)
    for (const it of ITEMS) {
        const u0 = Math.max(it.at, t - .32), tail = (1 - groove) * at(t, it.at + .05, it.at + .25)
        if (tail > 0) for (let i = 0; i < 14; ++i) {
            const p = place(it, lerp(u0, t, i / 14)), q = place(it, lerp(u0, t, (i + 1) / 14))
            line(p[0], p[1], q[0], q[1], rgba(it.name === "puck" ? TEAL : it.col, tail * .6 * (i + 1) / 14), 1 + 4 * (i + 1) / 14, "butt")
        }
        if (groove > 0 && it.groove < 1) {
            const n = angle(it, t), len = lerp(lerp(30, 210, at(t, 2, 2.6)), 70, still) * RAD, r = lerp(124, it.groove * R, at(t, 2.05, 2.7)), k = 24
            const col = it.col.map((x, i) => Math.round(lerp(x, INK[i], at(t, 2.7, 3.3))))
            for (let i = 0; i < k; ++i) {
                const a = n - len * (1 - i / k), b = n - len * (1 - (i + 1.15) / k), fade = lerp((i + 1) / k, .82, still)
                c.save(); c.translate(cx, my); c.scale(1, f); c.beginPath(); c.arc(0, 0, r, a, Math.min(b, n)); c.restore()
                c.strokeStyle = rgba(col, groove * fade); c.lineWidth = 4.5; c.lineCap = "butt"; c.stroke()
            }
        }
    }
    const lab = at(t, 2.55, 2.95); if (lab > 0) oval(cx, my, R * .25 * lab, f, `rgb(${INK})`)

    // ---------- the puck, the ball and the skate; the nearest last
    const size = lerp(1.22, .12, at(t, 2.1, 2.72)), gone = at(t, 2.6, 2.78)
    if (gone < 1) for (const it of ITEMS.filter(i => t > i.at).sort((a, b) => place(a, t)[1] - place(b, t)[1])) {
        const [x, y] = place(it, t), near = 1 + (y - my) / 66 * .1 * at(t, it.at, it.at + .8)
        c.save(); c.globalAlpha = at(t, it.at, it.at + .16) * (1 - gone); c.translate(x, y); c.scale(size * near, size * near)
        ;({ puck, ball, skate: skater })[it.name](c, t, angle(it, t))
        c.restore()
    }

    // ---------- the stick swings in as the tonearm, as today
    const sw = out((t - 2.95) / .55)
    if (sw > 0) {
        const ang = lerp(-75, 0, sw) * RAD, pv = [cx + 92, cy - 96], kk = R / 76, tc = `rgb(${TEAL})`
        const P = (x, y) => { const X = cx + (x - 116) * kk - pv[0], Y = cy + (y - 124) * kk - pv[1]; return [pv[0] + X * Math.cos(ang) - Y * Math.sin(ang), pv[1] + X * Math.sin(ang) + Y * Math.cos(ang)] }
        const a1 = P(206, 36), a2 = P(160, 168)
        c.globalAlpha = at(t, 2.95, 3.15)
        line(a1[0], a1[1], a2[0], a2[1], tc, 11 * kk, "butt"); circle(a1[0], a1[1], 9 * kk, tc); circle(a2[0], a2[1], 5.5 * kk, tc)
        c.beginPath(); [[154, 160], [176, 172], [174, 186], [166, 198], [148, 206], [96, 214], [88, 210], [94, 202], [140, 186]].map(p => P(p[0], p[1])).forEach((p, i) => i ? c.lineTo(p[0], p[1]) : c.moveTo(p[0], p[1]))
        c.closePath(); c.fillStyle = tc; c.fill(); c.globalAlpha = 1
    }

    // each is drawn round 0,0, its middle
    function puck(c, t) {
        const r = 34, f = .56, h = 15, n = t * 7
        for (let z = 0; z <= h; ++z) oval(0, h / 2 - z, r, f, z === 0 || z === h ? "rgb(22,24,26)" : "rgb(34,38,41)", z === 0 ? "rgb(8,9,10)" : null, 2)
        for (let i = 0; i < 26; ++i) { const a = n + i * TAU / 26, S = Math.sin(a); if (S > .05) line(Math.cos(a) * r, S * r * f - h / 2 + 3, Math.cos(a) * r, S * r * f + h / 2 - 3, "rgb(86,94,100)", 1.6) }
        oval(0, -h / 2, r, f, "rgb(26,29,31)", "rgb(96,106,112)", 1.8)
        c.save(); c.translate(0, -h / 2); c.scale(1, f); c.beginPath(); c.arc(0, 0, r * .62, n, n + 1.1); c.restore(); c.strokeStyle = "rgb(104,113,119)"; c.lineWidth = 2.5; c.lineCap = "round"; c.stroke()
    }
    function ball(c, t) {
        const r = 22; circle(0, 0, r, mix(BALL, BALL, 0), "rgb(150,54,24)", 2)
        const g = c.createRadialGradient(-r * .35, -r * .4, r * .1, 0, 0, r)
        g.addColorStop(0, "rgba(255,214,190,.75)"); g.addColorStop(.45, "rgba(255,190,160,.08)"); g.addColorStop(1, "rgba(110,30,8,.55)"); circle(0, 0, r - 1, g)
        for (let i = 0; i < 9; ++i) for (let j = -1; j <= 1; ++j) {
            const lon = t * 4 + i * TAU / 9 + j * .35, lat = j * .75, z = Math.cos(lat) * Math.cos(lon)
            if (z > .15) circle(Math.cos(lat) * Math.sin(lon) * r * .93, Math.sin(lat) * r * .93, r * .055 * z + .5, "rgba(130,42,14," + .6 * z + ")")
        }
    }
    function skater(c, t, n) { // its toe goes first, all the way
        const it = ITEMS.find(i => i.name === "skate"), a = place(it, t), b = place(it, t + .02), way = (b[0] - a[0]) / (Math.hypot(b[0] - a[0], (b[1] - a[1]) / .56) || 1)
        const face = (way >= 0 ? 1 : -1) * Math.max(.42, Math.sqrt(Math.abs(way))), q = 1
        c.rotate(-.12 * Math.cos(n) * q); c.scale(face, 1); c.translate(0, 24); skate(c)
    }

    // ---------- the name
    const nm = at(t, 3.25, 3.7)
    if (nm > 0) {
        const nx = cx + 130 + lerp(20, 0, nm)
        const word = (s, y, font, fill, edge) => { c.font = font; c.textBaseline = "top"; c.lineJoin = "round"
            c.strokeStyle = "rgba(10,21,25,.85)"; c.lineWidth = edge; c.strokeText(s, nx, y); c.fillStyle = fill; c.fillText(s, nx, y) }
        c.globalAlpha = nm
        word(name, cy - 40, "bold 46px Barlow", `rgb(${INK})`, 7)
        word(under, cy + 16, "500 17px Barlow", `rgb(${TEAL})`, 5)
        c.globalAlpha = 1
    }
}

/// A figure skate from the side, going right; it stands on 0,0.
function skate(c) {
    const edge = "rgb(10,21,25)", steel = "rgb(176,196,202)"
    const p = f => { c.beginPath(); f(); c.closePath() }
    // the blade with its toe pick, and what holds it
    p(() => { c.moveTo(-34, -5); c.lineTo(30, -5); c.lineTo(33, -10); c.lineTo(37, -8); c.lineTo(35, -5); c.lineTo(37, -3); c.lineTo(33, -1); c.quadraticCurveTo(0, 2.5, -32, -1) })
    c.lineWidth = 3; c.strokeStyle = edge; c.stroke(); c.fillStyle = steel; c.fill()
    for (const [x, w] of [[-21, 8], [14, 11]]) { p(() => { c.moveTo(x - w * .5, -5); c.lineTo(x + w * .5, -5); c.lineTo(x + w * .8, -15); c.lineTo(x - w * .8, -15) }); c.stroke(); c.fill() }
    // the boot
    p(() => { c.moveTo(-28, -23); c.bezierCurveTo(-31, -35, -23, -46, -24, -58); c.lineTo(-27, -78); c.quadraticCurveTo(-13, -84, 2, -79)
              c.lineTo(3, -54); c.bezierCurveTo(6, -43, 16, -39, 25, -35); c.bezierCurveTo(36, -31, 37, -22, 32, -17); c.lineTo(-10, -20) })
    c.lineWidth = 3.5; c.stroke(); c.fillStyle = "rgb(238,243,244)"; c.fill()
    // sole and heel
    p(() => { c.moveTo(-29, -24); c.lineTo(-10, -21); c.lineTo(33, -18); c.lineTo(32, -14); c.lineTo(-8, -15); c.lineTo(-12, -13); c.lineTo(-28, -13) })
    c.fillStyle = "rgb(120,82,58)"; c.fill()
    c.strokeStyle = "rgb(94,150,152)"; c.lineWidth = 2; c.lineCap = "round"
    for (const [x, y] of [[-4, -72], [-4, -64], [-3, -56], [2, -48], [10, -42]]) { c.beginPath(); c.moveTo(x - 4, y + 3); c.lineTo(x + 5, y - 1); c.stroke() }
}
