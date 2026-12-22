import QtQuick
import QtQuick.Controls.Basic
import Puckspin.Core

// Planning's timeline (#98): every lane shows its mixes by the second, with their sound, all at one scale and one height,
// as an editor's tracks. A mix is dragged by the bar above it, one song by its body, and a transition from the tools onto
// the place between two songs, which makes them one mix. Edges and the round handle of a fade-out are dragged. What is
// clicked is selected: Delete takes it away. The transport and Space play the chosen lane from the line (#120). A song is known by its place in the lane's plan, 1 the first. Times in seconds.
Item {
    id: t
    objectName: "timeline"
    readonly property var pads: RcpViews.lanes.filter(l => !l.pad)
    property string open: ""
    readonly property var lane: pads.find(l => l.addr === open) || pads[0] || null
    readonly property string opened: lane ? lane.addr : ""
    property real inset: 0 // the tools begin here
    property real under: 0 // the page goes on this far below
    property real drawer: 0 // and the lanes here
    // the lane being named, and what is written so far
    property string naming: ""
    property string written: ""
    function named(ok) { const a = naming; naming = ""; if (ok && a && written.trim()) GameTypes.rename(a, written.trim()) }
    property bool cutting: false // the scissors: a click in a song makes two of it
    property real scale: 14 // px a second
    readonly property real gap: 54 // between two mixes: the next press
    // every lane's height; low ones show the bars of their mixes alone
    readonly property int tall: AppSettings.laneHeight
    readonly property int inner: tall - 54 // a song's
    function size(px) {
        const was = tall + col.spacing
        AppSettings.laneHeight = Math.round(px)
        // the lane that is chosen stays where it is, when it is in sight; else the one in the middle
        const now = tall + col.spacing, i = pads.findIndex(l => l.addr === opened), y = i * was - rows.contentY
        const to = y > -was / 2 && y < rows.height - was / 2 ? i * now - Math.max(0, y) : (rows.contentY + rows.height / 2) * now / was - rows.height / 2
        rows.contentY = Math.max(0, Math.min(Math.max(0, rows.contentHeight - rows.height), to))
    }

    // ---- what is selected: {addr, place, kind}, kind "song", "mix" (by its first song), "join" (how the
    // song follows the one before) or "end"
    property var sel: null
    function find(addr, place) {
        const l = pads.find(x => x.addr === addr)
        for (let m = 0; l && m < l.mixes.length; ++m) {
            const i = l.mixes[m].songs.findIndex(s => s.place === place)
            if (i >= 0)
                return { lane: l, mix: m, st: l.mixes[m].st, i: i, song: l.mixes[m].songs[i], before: i ? l.mixes[m].songs[i - 1] : null, last: i === l.mixes[m].songs.length - 1 }
        }
        return null
    }
    readonly property var cur: {
        const f = sel && sel.addr === opened ? find(sel.addr, sel.place) : null
        return !f || (sel.kind === "join" && !f.before) || (sel.kind === "end" && !f.last) ? null : f
    }
    function pick(addr, place, kind) {
        open = addr; sel = { addr: addr, place: place, kind: kind }; forceActiveFocus()
        // a transition or a fade-out is heard from a little before it
        const f = find(addr, place), o = kind === "join" ? f && f.before : f && f.song
        if (o && (kind === "join" || kind === "end"))
            put(o.place, Math.max(o.start, o.end - 3 - (kind === "end" ? o.fade : f.song.join === "mix" ? f.song.joinSec : 0)))
    }
    // takes away how the song find() gave follows the one before: a clean cut is left (true), and of a cut nothing. Two
    // songs of Spotify have no cut between them
    function unjoin(f) {
        const clean = f.song.join !== "cut" && !(f.song.spotify && f.before.spotify)
        RcpViews.setJoin(f.lane.addr, f.song.place, clean ? "cut" : "end", 0)
        return clean
    }
    // Delete: a crossfade or a delay becomes a clean cut, and a cut is taken away, so that each song has its own press
    function remove() {
        if (!cur || cur.st === "p") return
        const s = sel, o = cur.song
        if (s.kind === "join") { if (!unjoin(cur)) sel = null; return }
        if (s.kind === "end") return RcpViews.setFade(s.addr, s.place, 0)
        sel = null
        if (s.kind === "mix") RcpViews.removeMix(s.addr, cur ? cur.mix : lane.mixes.findIndex(m => m.songs.some(x => x.place === s.place)))
        else RcpViews.removeAlone(s.addr, s.place)
    }

    // ---- the line that plays: {addr, place, sec}, in the chosen lane; without one, where its next press begins
    property var line: null
    property var from: null // where the listening began
    // it plays for the arena, not for us
    readonly property bool live: !!lane && !lane.preview && lane.mixes.some(m => m.st === "p")
    readonly property bool going: !!lane && !!lane.preview
    readonly property var at: (RcpGame.tick, now())
    function now() {
        if (!lane || !lane.mixes.length) return null
        if (going && from && from.addr === opened) {
            const f = find(opened, from.place), sec = RcpViews.playhead(opened, lane.preview)
            const s = f && lane.mixes[f.mix].songs.find((x, i) => i >= f.i && x.clip === lane.preview && sec > x.start - .1 && sec < x.end + .1)
            if (s) return { place: s.place, sec: Math.max(s.start, Math.min(s.end, sec)) }
        }
        const f = line && line.addr === opened ? find(opened, line.place) : null
        if (f) return { place: line.place, sec: Math.max(f.song.start, Math.min(f.song.end, line.sec)) }
        const s = (lane.mixes.find(m => m.st === "n") || lane.mixes[0]).songs[0]
        return { place: s.place, sec: s.start }
    }
    // in its mix, and how long that is
    readonly property var clock: {
        const f = at ? find(opened, at.place) : null
        if (!f) return { at: 0, of: 0 }
        const l = layout(opened, lane.mixes[f.mix].songs)
        return { at: Math.max(0, l.songs[f.i].x / scale + at.sec - f.song.start), of: l.sec }
    }
    function play(p) {
        let f = find(opened, p.place)
        if (!f) return
        // at the very end there is nothing more to hear: the next song of the mix, or from its start
        if (p.sec > f.song.end - .1) {
            const all = lane.mixes[f.mix].songs, s = all[f.last ? 0 : f.i + 1]
            p = { place: s.place, sec: s.start }
            f = find(opened, p.place)
        }
        from = { addr: opened, place: p.place }
        RcpViews.listen(opened, p.place, p.sec < f.song.start + .02 ? -1 : p.sec)
    }
    function playPause() {
        if (live) return RcpGame.pauseResume()
        const p = now()
        if (!p) return
        if (!going) return play(p)
        line = { addr: opened, place: p.place, sec: p.sec }
        RcpViews.stopPreview(opened)
    }
    function put(place, sec) {
        line = { addr: opened, place: place, sec: sec }
        if (going) play(line)
        show()
    }
    function toStart() { const f = at ? find(opened, at.place) : null; if (f) put(lane.mixes[f.mix].songs[0].place, lane.mixes[f.mix].songs[0].start) }
    function stop() { const g = going; if (g) RcpViews.stopPreview(opened); const f = at ? find(opened, at.place) : null
                      if (f) { const s = lane.mixes[f.mix].songs[0]; line = { addr: opened, place: s.place, sec: s.start }; show() } }
    function jump(by) {
        const f = at ? find(opened, at.place) : null
        if (!f) return
        const all = lane.mixes.reduce((a, m) => a.concat(m.songs), []), i = all.findIndex(s => s.place === at.place)
        const s = by < 0 && at.sec > f.song.start + (going ? 1 : .05) ? f.song : all[i + by]
        if (s) put(s.place, s.start)
    }
    function step(sec) {
        const f = at ? find(opened, at.place) : null
        if (f) put(at.place, Math.max(f.song.start, Math.min(f.song.end, at.sec + sec)))
    }
    // the line in sight
    function show() {
        const l = lanes.itemAt(pads.findIndex(x => x.addr === opened)), x = l ? l.lineX() : -1
        if (x >= 0 && (x < l.strip.contentX || x > l.strip.contentX + l.strip.width - 10))
            l.strip.contentX = Math.max(0, Math.min(Math.max(0, l.strip.contentWidth - l.strip.width), x - 60))
    }
    // while it plays, the lane turns its page, unless someone looks elsewhere
    onAtChanged: {
        const l = going ? lanes.itemAt(pads.findIndex(x => x.addr === opened)) : null, x = l ? l.lineX() : -1
        if (l && x > l.strip.contentX + l.strip.width - 10 && x < l.strip.contentX + l.strip.width + 2 * scale) show()
    }
    Component.onDestruction: if (going) RcpViews.stopPreview(opened)
    function sec(s) { return s < 0.05 ? "0 s" : (Math.round(s * 10) / 10) + " s" }
    // ---- snapping: a time in the song `place` of the lane `addr`, within 8 px of the line, is the line's
    readonly property real near: 8
    function onLine(addr, place, sec) { const a = at; return !live && addr === opened && !!a && a.place === place && Math.abs(sec - a.sec) * scale <= near }
    function snap(addr, place, sec) { return onLine(addr, place, sec) ? at.sec : sec }
    // something in the hand, or the scissors, is on the line: it is shown brighter
    property bool snapped: false

    // ---- where everything is
    // an edge, a fade or a transition in the hand: {addr, place, start, end, fade, left, join}
    property var edge: null
    // a new press begins with nothing left of the last one
    function fresh() { hold.stop(); edge = null; snapped = false }
    function part(addr, s) { return edge && edge.addr === addr && edge.place === s.place ? edge : s }
    // the songs of a mix: [{x, w}] in px, and how long it all is
    function layout(addr, songs) {
        let at = 0, off = 0
        const out = []
        for (let i = 0; i < songs.length; ++i) {
            const s = songs[i], p = part(addr, s), d = p.end - p.start, long = p.join > 0 ? p.join : s.joinSec
            if (i && s.join === "mix") at -= Math.min(long, d, out[i - 1].d)
            else if (i && s.join === "delay") at += long
            // the left edge follows the hand, and what is right of it stays
            if (p !== s && p.left) off = p.start - s.start
            out.push({ x: (at + off) * scale, w: d * scale, d: d })
            at += d
        }
        return { songs: out, sec: at, w: Math.max(40, (at + off) * scale) }
    }
    // at first the first lane's next mix fills the width; a song's length may come later: until the scale or a song was touched
    property bool touched: false
    readonly property var first: { const l = pads.find(x => x.mixes.length); return l ? l.mixes.find(x => x.st === "n" || x.st === "p") || l.mixes[0] : null }
    readonly property string lengths: first ? first.songs.map(s => s.length).join() : ""
    onLengthsChanged: Qt.callLater(fit)
    onHeldChanged: if (held) touched = true
    onEdgeChanged: if (edge) touched = true; else snapped = false
    function fit() { if (first && !touched) scale = Math.max(3, Math.min(40, (width - 220) / Math.max(5, layout("", first.songs).sec))) }
    // px a second, at least and at most
    readonly property real least: .4
    readonly property real most: 150
    // the whole of the chosen lane in sight; asked again, back to where it was
    property var before: null
    function whole() {
        const l = lanes.itemAt(pads.findIndex(x => x.addr === opened))
        if (!l || !l.geo.length) return
        if (before) {
            const b = before
            scale = b.scale; l.strip.contentX = b.x; before = null
            return
        }
        const b = { scale: scale, x: l.strip.contentX }, sec = l.geo.reduce((a, g) => a + g.sec, 0)
        touched = true
        scale = Math.max(least, Math.min(most, (l.strip.width - 20 - gap * (l.geo.length - 1)) / Math.max(1, sec)))
        for (let i = 0; i < lanes.count; ++i) lanes.itemAt(i).strip.contentX = 0
        before = b
    }
    // close to what is selected: a transition, an end or a song; else the next mix
    function detail() {
        const l = lanes.itemAt(pads.findIndex(x => x.addr === opened))
        if (!l || !l.geo.length) return
        const m = cur ? cur.mix : Math.max(0, lane.mixes.findIndex(x => x.st === "n" || x.st === "p")), i = cur ? cur.i : 0, kind = cur ? sel.kind : "mix"
        const o = lane.mixes[m].songs[i], w = l.strip.width
        const sec = kind === "join" ? Math.max(8, 2 * o.joinSec + 4) : kind === "end" ? Math.max(8, 2 * o.fade + 4) : kind === "song" ? o.end - o.start : l.geo[m].sec
        touched = true; before = null
        scale = Math.max(least, Math.min(most, (w - 40) / Math.max(1, sec)))
        const g = l.geo[m], p = g.songs[i]
        const mid = kind === "join" ? g.x + p.x + (o.join === "mix" ? o.joinSec * scale / 2 : 0) : kind === "end" ? g.x + p.x + p.w - o.fade * scale / 2 : kind === "song" ? g.x + p.x + p.w / 2 : g.x + g.w / 2
        l.strip.contentX = Math.max(0, Math.min(Math.max(0, l.strip.contentWidth - w), mid - w / 2))
    }
    // what is at `at` in the strip `on` stays there; in the others their middle, or their beginning
    function zoom(by, on, at) {
        touched = true
        const was = scale, all = []
        for (let i = 0; i < lanes.count; ++i) {
            const l = lanes.itemAt(i), f = l.strip, x = f === on ? at : f.contentX > 0 ? f.width / 2 : 0
            // the room before and between the mixes does not grow
            all.push({ f: f, x: x, c: f.contentX + x, still: 10 + gap * l.geo.filter((g, k) => k > 0 && g.x <= f.contentX + x).length })
        }
        scale = Math.max(least, Math.min(most, scale * by))
        before = null
        for (const a of all)
            a.f.contentX = a.x === 0 && a.f !== on ? 0 : Math.max(0, Math.min(Math.max(0, a.f.contentWidth - a.f.width), Math.max(0, a.c - a.still) * scale / was + a.still - a.x))
    }
    onOpenedChanged: { sel = null; line = null; if (from && from.addr !== opened) { RcpViews.stopPreview(from.addr); from = null } }
    Component.onCompleted: Qt.callLater(fit)

    // ---- the hand: {kind: "mix"|"song"|"join"|"new"|"tool", addr, mix, place, alone, clip, tool, sec, songs, name, long}
    property var held: null
    property point hand
    // where it lands: {addr, before, place, joined, x}: before mix `before`, or as the song `place`, into a mix
    property var target: null
    // it is over the bin: let go there, it is taken off its lane (#138)
    property bool binned: false
    property bool landing: false
    property var dropped: null
    Timer { id: landed; interval: 600; onTriggered: t.letGo() }
    // let go only when what the hand holds is not there now
    Connections {
        target: RcpViews
        function onLanesChanged() {
            const d = t.dropped, f = d ? t.find(d.addr, d.place) : null
            if (f && f.before) { t.dropped = null; Qt.callLater(t.pick, d.addr, d.place, "join") }
            const h = t.held
            if (!h || t.landing) return t.letGo()
            const l = h.addr ? t.pads.find(x => x.addr === h.addr) : null, m = l ? l.mixes[h.mix] : null
            if (h.addr && (!m || m.st === "p" || (h.kind === "song" || h.kind === "join" ? !m.songs.some(s => s.place === h.place && s.name === h.songs[0].name) : m.name !== h.name))) t.letGo()
        }
    }
    function letGo() { target = null; binned = false; held = null; landing = false; landed.stop() }
    function aim(p) {
        hand = p
        target = null
        binned = bin.holds(t, p)
        if (binned || !held || held.kind === "join") return // a transition goes nowhere but into the bin
        for (let i = 0; i < lanes.count; ++i) {
            const l = lanes.itemAt(i)
            if (l.contains(l.mapFromItem(t, p.x, p.y)) && rows.contains(rows.mapFromItem(t, p.x, p.y)))
                target = l.place(l.strip.contentItem.mapFromItem(t, p.x, p.y).x)
        }
    }
    function drop() {
        const h = held, g = target
        if (h && binned) {
            landing = true
            landed.restart()
            sel = null
            if (h.kind === "mix") RcpViews.removeMix(h.addr, h.mix)
            else if (h.kind === "song") RcpViews.removeAlone(h.addr, h.place)
            else { const f = find(h.addr, h.place); if (f && f.before) unjoin(f) }
            return
        }
        if (!h || !g)
            return letGo()
        if (h.addr === g.addr && !g.joined && (h.kind === "mix" || h.alone) && (g.before === h.mix || g.before === h.mix + 1))
            return letGo()
        landing = true
        landed.restart()
        if (h.kind === "tool") {
            RcpViews.setJoin(g.addr, g.place, h.tool, h.sec)
            pick(g.addr, g.place, "join")
            dropped = sel // chosen again, and in sight, when it is there
        } else if (h.kind === "new")
            RcpViews.insertSong(h.clip, g.addr, g.place, g.joined)
        else if (h.kind === "mix" || (h.alone && !g.joined))
            RcpViews.moveMix(h.addr, h.mix, g.addr, g.before)
        else
            RcpViews.moveAlone(h.addr, h.place, g.addr, g.place, g.joined)
    }
    function pull(at, size) { return at < 60 ? -Math.min(1, (60 - at) / 60) : at > size - 60 ? Math.min(1, (at - size + 60) / 60) : 0 }
    Timer {
        interval: 16; repeat: true
        running: !!t.held && !t.landing
        onTriggered: {
            if (t.binned) return
            const p = rows.mapFromItem(t, t.hand.x, t.hand.y)
            rows.contentY = Math.max(0, Math.min(Math.max(0, rows.contentHeight - rows.height), rows.contentY + 10 * t.pull(p.y, rows.height)))
            const l = t.target ? lanes.itemAt(t.pads.findIndex(x => x.addr === t.target.addr)) : null
            if (l) {
                const f = l.strip, x = f.mapFromItem(t, t.hand.x, t.hand.y).x
                f.contentX = Math.max(0, Math.min(Math.max(0, f.contentWidth - f.width), f.contentX + 16 * t.pull(x, f.width)))
            }
            t.aim(t.hand)
        }
    }
    focus: true
    Keys.onEscapePressed: e => { e.accepted = !!held || cutting || !!sel; if (held) letGo(); else if (cutting) cutting = false; else sel = null }
    Keys.onPressed: e => {
        if (e.key === Qt.Key_Z && e.modifiers === Qt.ShiftModifier) whole()
        else if (e.modifiers & Qt.ControlModifier && (e.key === Qt.Key_Plus || e.key === Qt.Key_Equal)) zoom(1.35)
        else if (e.modifiers & Qt.ControlModifier && e.key === Qt.Key_Minus) zoom(1 / 1.35)
        else if (e.key === Qt.Key_Delete || e.key === Qt.Key_Backspace) remove()
        else if (e.key === Qt.Key_Home) toStart()
        else if (e.key === Qt.Key_Left || e.key === Qt.Key_Right) step((e.key === Qt.Key_Left ? -1 : 1) * (e.modifiers & Qt.ShiftModifier ? 1 : .1))
        else if (e.key === Qt.Key_C && !e.modifiers) cutting = true
        else if (e.key === Qt.Key_V && !e.modifiers) cutting = false
        else return
        e.accepted = true
    }

    component Grab: MouseArea {
        property var what: null
        property bool movable: true
        property bool dragging: false
        property point from
        signal tapped()
        preventStealing: true
        hoverEnabled: true
        cursorShape: dragging ? Qt.ClosedHandCursor : movable ? Qt.OpenHandCursor : Qt.ArrowCursor
        onPressed: m => { from = Qt.point(m.x, m.y); dragging = false; if (t.landing) t.letGo() }
        onPositionChanged: m => {
            if (!pressed || !movable) return
            if (!dragging && Math.hypot(m.x - from.x, m.y - from.y) > 8) { dragging = true; t.held = what; if (what.addr || what.kind === "tool") t.forceActiveFocus() } // Esc is for what is in the hand, not for the music
            if (dragging && t.held) t.aim(mapToItem(t, m.x, m.y))
        }
        // where it is let go counts, also without a move to there first (touch)
        onReleased: m => { if (dragging) { if (t.held) t.aim(mapToItem(t, m.x, m.y)); t.drop() } else if (containsMouse) tapped(); dragging = false }
        onCanceled: { dragging = false; t.letGo() }
    }

    // A part of a song's sound; a flat line for Spotify, which gives none ahead of time.
    component Wave: Canvas {
        property string song
        property real from: 0
        property real to: 0
        property color tint
        property var key: [song, from, to, tint, width, height]
        onKeyChanged: requestPaint()
        Connections { target: RcpViews; function onWaveformsChanged() { requestPaint() } }
        onPaint: {
            const c = getContext("2d"), mid = height / 2, n = Math.floor(width / 3)
            c.clearRect(0, 0, width, height)
            c.fillStyle = tint
            const p = n > 0 ? RcpViews.wavePart(song, from, to, n) : []
            if (!p.length)
                return c.fillRect(0, mid - 1, width, 2)
            for (let i = 0; i < n; ++i) {
                const h = Math.max(1, p[i] / 100 * (height - 4))
                c.fillRect(i * 3, mid - h / 2, 2, h)
            }
        }
    }

    component Curve: Canvas {
        property color ink: Rink.strong
        property bool cross: false // both songs, else one that goes down
        property var key: [ink, cross, width, height]
        onKeyChanged: requestPaint()
        onPaint: {
            const c = getContext("2d")
            c.clearRect(0, 0, width, height)
            c.strokeStyle = ink; c.lineWidth = 2
            for (const up of cross ? [false, true] : [false]) {
                c.beginPath()
                for (let i = 0; i <= 24; ++i) {
                    const x = i / 24, y = Math.cos((up ? 1 - x : x) * Math.PI / 2)
                    if (i) c.lineTo(x * width, 2 + (1 - y) * (height - 4)); else c.moveTo(0, 2 + (1 - y) * (height - 4))
                }
                c.stroke()
            }
        }
    }

    component Pill: Rectangle {
        id: pill
        property string text
        property bool on: false
        property bool sized: false // chosen, it is made longer and shorter by its ends
        property var what: null // dragged, this is in the hand
        signal clicked()
        signal by(real sec)
        readonly property real side: on && sized ? 26 : 0
        width: words.implicitWidth + 20 + 2 * side; height: 24; radius: 12
        color: on ? Rink.acc : RcpLook.bg
        border.width: 1; border.color: on ? Rink.acc : Rink.mix(Rink.strong, Rink.panel, .5)
        Txt { id: words; anchors.centerIn: parent; text: pill.text; px: 12; font.weight: Font.Bold; color: pill.on ? Rink.accInk : Rink.strong }
        Grab { anchors.fill: parent; anchors.margins: -3; what: pill.what; movable: !!what; cursorShape: dragging ? Qt.ClosedHandCursor : Qt.PointingHandCursor; onTapped: pill.clicked() }
        Repeater {
            model: pill.side ? [-.1, .1] : []
            Rectangle {
                required property real modelData
                objectName: pill.objectName + (modelData < 0 ? "-less" : "-more")
                x: modelData < 0 ? 3 : pill.width - width - 3; y: 3; width: 24; height: 18; radius: 9; color: Qt.alpha(Rink.accInk, less.containsMouse ? .35 : .15)
                Txt { anchors.centerIn: parent; text: parent.modelData < 0 ? "−" : "+"; px: 14; font.weight: Font.Bold; color: Rink.accInk }
                MouseArea { id: less; anchors.fill: parent; anchors.margins: -3; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: pill.by(parent.modelData) }
            }
        }
    }

    component Dots: Grid {
        property color ink
        columns: 2; spacing: 3
        Repeater { model: 6; Rectangle { width: 3; height: 3; radius: 2; color: ink } }
    }

    // what something is, while the mouse is on it
    component Tip: Rectangle {
        id: tipped
        property bool on: false
        property alias text: says.text
        visible: on
        y: parent.height + 6; width: says.implicitWidth + 20; height: 30; radius: 7
        color: RcpLook.bg; border.width: 1; border.color: RcpLook.line
        Txt { id: says; x: 10; height: parent.height; px: 13; color: Rink.strong }
    }

    // ---- the tools: the arrow or the scissors, then the transitions to drag in
    Row {
        id: tools
        x: t.inset; z: 50; height: 40; spacing: 6
        component Chip: Rectangle {
            id: chip
            property string icon
            property string tip
            property bool on: false
            property bool dragged: false
            property alias what: over.what
            signal clicked()
            width: 42; height: 38; radius: Rink.radius
            color: on ? Rink.mix(Rink.acc, Rink.panel, .3) : over.containsMouse ? Rink.line : "transparent"
            border.width: 1; border.color: on ? Rink.acc : Rink.mix(Rink.acc, Rink.panel, .5)
            RcpIcon { anchors.centerIn: parent; name: chip.icon; size: 20; stroke: 2; color: Rink.strong }
            Tip { objectName: chip.objectName + "-tip"; on: over.containsMouse && !t.held; text: chip.tip }
            Grab { id: over; anchors.fill: parent; movable: chip.dragged; cursorShape: dragging ? Qt.ClosedHandCursor : chip.dragged ? Qt.OpenHandCursor : Qt.PointingHandCursor; onTapped: chip.clicked() }
        }
        Chip { objectName: "tl-arrow"; icon: "M8 13V5.5a1.5 1.5 0 0 1 3 0V12M11 11.5v-8a1.5 1.5 0 0 1 3 0V12M14 6.5a1.5 1.5 0 0 1 3 0V12M17 8.5a1.5 1.5 0 0 1 3 0V15a6 6 0 0 1-6 6h-1.5a6 6 0 0 1-4.6-2.2L4.2 14.6a1.6 1.6 0 0 1 2.4-2.1L8 14"; tip: qsTr("Select and drag (V)"); on: !t.cutting; onClicked: t.cutting = false }
        Chip { objectName: "tl-scissors"; icon: "M6 4a3 3 0 1 0 .01 0M6 14a3 3 0 1 0 .01 0M8.5 8.8L20 18M8.5 15.2L20 6"; tip: qsTr("Cut: click in a song (C)"); on: t.cutting; onClicked: t.cutting = !t.cutting }
        Item { width: 6; height: 1 }
        Chip { objectName: "tl-tool-mix"; dragged: true; icon: "M4 6c8 0 8 12 16 12M4 18c8 0 8-12 16-12"; tip: qsTr("Crossfade: drag it between two songs")
               what: ({ kind: "tool", addr: "", tool: "mix", sec: 2, songs: [], name: qsTr("Crossfade"), long: 0 }) }
        Chip { objectName: "tl-tool-delay"; dragged: true; icon: "M3 6h5v12H3zM16 6h5v12h-5zM12 6v2M12 11v2M12 16v2"; tip: qsTr("Delay: drag it between two songs")
               what: ({ kind: "tool", addr: "", tool: "delay", sec: 1, songs: [], name: qsTr("Delay"), long: 0 }) }
    }
    // ---- the transport, for the lane that is chosen
    Row {
        id: transport
        z: 49; height: 40; spacing: 2
        x: Math.max(tools.x + tools.width + 10, Math.min((parent.width - width) / 2, looks.x - width - 10))
        component Go: Item {
            id: go
            property alias icon: sign.name
            property string tip
            signal clicked()
            width: 36; height: 40; opacity: enabled ? 1 : .4
            enabled: !!t.at && !t.live
            Rectangle { anchors.centerIn: parent; width: 34; height: 34; radius: 8; color: on.containsMouse ? Rink.line : "transparent" }
            RcpIcon { id: sign; anchors.centerIn: parent; size: 18; stroke: 2; color: on.containsMouse ? Rink.strong : Rink.ink }
            MouseArea { id: on; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: go.clicked() }
            Tip { on: on.containsMouse; text: go.tip }
        }
        Go { objectName: "tl-first"; icon: "M6 5v14M19 5l-9 7 9 7z"; tip: qsTr("To the start (Home)"); onClicked: t.toStart() }
        Go { objectName: "tl-prev"; icon: "M20 12H9M13 7l-5 5 5 5M4 5v14"; tip: qsTr("To the song before"); onClicked: t.jump(-1) }
        Rectangle {
            id: main
            objectName: "tl-play"
            readonly property bool sounds: t.live ? !t.lane.paused : t.going
            property string text: sounds ? "Pause" : "Play"
            width: 52; height: 40; radius: 20
            enabled: t.live || !!t.at; opacity: enabled ? 1 : .4
            color: go1.containsMouse ? Rink.mix(Rink.acc, Rink.strong, .85) : Rink.acc
            RcpIcon { anchors.centerIn: parent; size: 20; stroke: 2.4; name: main.sounds ? "M8 5v14M16 5v14" : "M8 5l11 7-11 7z"; color: Rink.accInk }
            MouseArea { id: go1; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: t.playPause() }
            Tip { on: go1.containsMouse; text: main.sounds ? qsTr("Pause (Space)") : qsTr("Play from the line (Space)") }
        }
        Go { objectName: "tl-stop"; icon: "M7 7h10v10H7z"; tip: qsTr("Stop, and back to the start"); onClicked: t.stop() }
        Go { objectName: "tl-next"; icon: "M4 12h11M11 7l5 5-5 5M20 5v14"; tip: qsTr("To the next song"); onClicked: t.jump(1) }
        Txt { objectName: "tl-time"; leftPadding: 10; height: 40; px: 18; num: true; font.weight: Font.Bold; color: Rink.strong; visible: !!t.at && !t.live; text: Util.fmt1(t.clock.at) }
        Txt { height: 40; px: 13; num: true; color: Rink.mute; visible: !!t.at && !t.live && t.width > 1180; text: " / " + Util.fmt(t.clock.of) }
    }
    Row {
        id: looks
        anchors.right: parent.right; z: 50; height: 40; spacing: 8
        component Tool: Item {
            id: tool
            property alias icon: pic.name
            property string tip
            property bool on: false
            signal clicked()
            width: 32; height: 38
            Rectangle { anchors.centerIn: parent; width: 30; height: 30; radius: 7; color: tool.on ? Rink.mix(Rink.acc, Rink.panel, .3) : over.containsMouse ? Rink.line : "transparent" }
            RcpIcon { id: pic; anchors.centerIn: parent; size: 18; stroke: 2; color: tool.on || over.containsMouse ? Rink.strong : Rink.mute }
            MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: tool.clicked() }
            Tip { on: over.containsMouse && !tool.on; text: tool.tip }
        }
        component SlideEnd: Txt {
            id: end
            signal clicked()
            width: 24; height: 38; horizontalAlignment: Text.AlignHCenter; px: 18; color: press.containsMouse ? Rink.strong : Rink.mute
            MouseArea { id: press; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: end.clicked() }
        }
        // a thin line with a round handle, − and + at its ends; `at` from 0 to 1
        component Slide: Row {
            id: slide
            property string name
            property real at
            property real step: .06
            signal to(real at)
            SlideEnd { objectName: slide.name + "-less"; text: "−"; onClicked: slide.to(Math.max(0, slide.at - slide.step)) }
            Item {
                objectName: slide.name
                width: t.width > 1300 ? 130 : 90; height: 38
                Rectangle { y: 18; width: parent.width; height: 2; radius: 1; color: Rink.mix(Rink.mute, Rink.panel, .5) }
                Rectangle { x: slide.at * (parent.width - width); y: 13; width: 12; height: 12; radius: 6; color: pull.containsMouse || pull.pressed ? Rink.strong : Rink.mute }
                MouseArea {
                    id: pull
                    anchors.fill: parent; hoverEnabled: true; preventStealing: true; cursorShape: Qt.PointingHandCursor
                    function go(x) { slide.to(Math.max(0, Math.min(1, (x - 6) / (width - 12)))) }
                    onPressed: m => go(m.x)
                    onPositionChanged: m => { if (pressed) go(m.x) }
                }
            }
            SlideEnd { objectName: slide.name + "-more"; text: "+"; onClicked: slide.to(Math.min(1, slide.at + slide.step)) }
        }
        Tool {
            objectName: "tl-view"
            icon: "M12 3v18M8 7l4-4 4 4M8 17l4 4 4-4"; tip: qsTr("Lane height: or Shift and the wheel, or drag a lane's lower edge")
            on: heights.visible
            onClicked: heights.visible ? heights.close() : heights.open()
            Popup {
                id: heights
                y: 42; x: (parent.width - width) / 2; padding: 10
                closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
                background: Rectangle { radius: 10; color: RcpLook.bg; border.width: 1; border.color: RcpLook.line }
                contentItem: Column {
                    Txt { text: qsTr("Lane height"); px: 13; color: Rink.mute; leftPadding: 6 }
                    Slide { name: "tl-height"; at: (t.tall - 44) / 216; step: .12; onTo: x => t.size(44 + 216 * x) }
                }
            }
        }
        Rectangle { width: 1; height: 22; y: 8; color: RcpLook.line }
        Tool { objectName: "tl-whole"; icon: "M3 5v14M21 5v14M7 12h10M10 9l-3 3 3 3M14 9l3 3-3 3"; tip: qsTr("The whole lane (Shift+Z); again: back"); on: !!t.before; onClicked: t.whole() }
        Tool { objectName: "tl-detail"; icon: "M10 4a6 6 0 1 0 .01 0M14.5 14.5L20 20M10 7.5v5M7.5 10h5"; tip: qsTr("Close to what is selected"); onClicked: t.detail() }
        Slide { name: "tl-zoom"; at: Math.log(t.scale / t.least) / Math.log(t.most / t.least); onTo: x => t.zoom(t.least * Math.pow(t.most / t.least, x) / t.scale) }
    }

    // ---- the lanes
    Flickable {
        id: rows
        anchors.top: tools.bottom; anchors.topMargin: 10; anchors.bottom: parent.bottom
        x: t.drawer; width: parent.width - x
        clip: true
        contentHeight: col.height
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: rows.contentHeight > rows.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
        Column {
            id: col
            width: rows.width - (rows.contentHeight > rows.height + 1 ? 14 : 0)
            spacing: 5
            Repeater {
                id: lanes
                model: t.pads.length
                Rectangle {
                    id: row
                    required property int index
                    readonly property var s: t.pads[index] || ({ addr: "", name: "", color: "", mixes: [] })
                    readonly property bool chosen: s.addr === t.opened
                    readonly property color tint: Rink.lane(s.color)
                    readonly property bool aimed: !!t.target && t.target.addr === s.addr
                    readonly property alias strip: strip
                    objectName: "tl-" + s.addr
                    width: col.width; height: t.tall; radius: 12
                    color: aimed ? Rink.mix(tint, Rink.panel, .16) : RcpLook.panel
                    border.width: chosen || aimed ? 2 : 1; border.color: chosen || aimed ? tint : RcpLook.line
                    // each mix: its songs' places, and its own
                    readonly property var geo: {
                        let x = 10
                        return s.mixes.map(m => {
                            const l = t.layout(s.addr, m.songs)
                            const g = { x: x, w: l.w, sec: l.sec, songs: l.songs }
                            x += l.w + t.gap
                            return g
                        })
                    }
                    readonly property real full: geo.length ? geo[geo.length - 1].x + geo[geo.length - 1].w : 0
                    readonly property real room: aimed && !!t.held && t.held.kind !== "tool" && !t.target.joined ? ghost.width + t.gap : 0
                    // where what is held lands, let go at `x`
                    function place(x) {
                        const h = t.held, ms = s.mixes, n = ms.reduce((a, m) => a + m.songs.length, 0)
                        if (!h) return null
                        if (h.kind === "tool") {
                            let best = null
                            for (let m = 0; m < ms.length; ++m)
                                for (let i = 0; i < ms[m].songs.length; ++i) {
                                    if (ms[m].st === "p" || (!m && !i)) continue
                                    // Spotify plays one song at a time: two of its songs only follow each other after a pause
                                    const was = i ? ms[m].songs[i - 1] : ms[m - 1].songs[ms[m - 1].songs.length - 1]
                                    if (h.tool !== "delay" && was.spotify && ms[m].songs[i].spotify) continue
                                    const at = i ? geo[m].x + geo[m].songs[i].x : (geo[m].x + geo[m - 1].x + geo[m - 1].w) / 2
                                    if (!best || Math.abs(at - x) < Math.abs(best.x - x))
                                        best = { addr: s.addr, before: m, place: ms[m].songs[i].place, joined: true, x: at }
                                }
                            return best
                        }
                        let before = ms.length
                        for (let m = 0; m < ms.length; ++m) {
                            const g = geo[m]
                            // among the songs of a mix: into it
                            if (h.kind !== "mix" && ms[m].st !== "p" && ms[m].songs.length > 1 && x > g.x && x < g.x + g.w) {
                                let k = 0, near = Math.abs(x - g.x)
                                for (let i = 1; i <= ms[m].songs.length; ++i) {
                                    const d = Math.abs(x - g.x - (i < ms[m].songs.length ? g.songs[i].x : g.w))
                                    if (d < near) { near = d; k = i }
                                }
                                if (k && k < ms[m].songs.length)
                                    return { addr: s.addr, before: m, place: ms[m].songs[k].place, joined: true, x: g.x + g.songs[k].x }
                                before = k ? m + 1 : m
                                break
                            }
                            if (x <= g.x + g.w / 2) { before = m; break }
                        }
                        return { addr: s.addr, before: before, place: before < ms.length ? ms[before].songs[0].place : n + 1, joined: false,
                                 x: before < geo.length ? geo[before].x : full + (geo.length ? t.gap : 10) }
                    }
                    MouseArea { id: over; width: 134; height: parent.height; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { t.open = row.s.addr; t.forceActiveFocus() }
                                onDoubleClicked: { t.written = row.s.name; t.naming = row.s.addr } }
                    // where the line is in the strip
                    function lineX() {
                        const f = chosen && t.at ? t.find(s.addr, t.at.place) : null, g = f ? geo[f.mix] : null
                        return g ? g.x + g.songs[f.i].x + (t.at.sec - f.song.start) * t.scale : -1
                    }
                    LaneBar { x: 1; y: 10; height: parent.height - 2 * y; tint: row.tint; lit: !!row.s.sounds }
                    // a double click on the name writes another: the pad's, everywhere
                    Field {
                        objectName: row.objectName + "-name"
                        visible: t.naming === row.s.addr && row.s.addr !== ""
                        x: 8; width: 122; height: 36; z: 21; anchors.verticalCenter: parent.verticalCenter
                        placeholderText: qsTr("Name")
                        onVisibleChanged: if (visible) { text = t.written; forceActiveFocus(); selectAll() }
                        onTextChanged: if (visible) t.written = text
                        onAccepted: { t.named(true); t.forceActiveFocus() }
                        // a click elsewhere keeps what is written
                        onActiveFocusChanged: if (!activeFocus && t.naming === row.s.addr) Qt.callLater(t.named, true)
                        Keys.onEscapePressed: { t.named(false); t.forceActiveFocus() }
                    }
                    Column {
                        visible: t.naming !== row.s.addr
                        x: 16; width: 112; anchors.verticalCenter: parent.verticalCenter; spacing: 1
                        Txt { width: parent.width; text: row.s.name; px: t.tall >= 78 ? 17 : 14; font.weight: Font.Bold; color: Rink.strong }
                        PlayingMark { objectName: row.objectName + "-playing"; visible: !!row.s.sounds; tint: row.tint; moving: !row.s.paused; most: 117
                                      readonly property string rest: (RcpGame.tick, row.s, RcpViews.laneLeft(row.s.addr))
                                      text: (row.s.paused ? qsTr("PAUSED") : qsTr("PLAYING")) + (rest ? " · " + rest : "") }
                        // what the switch under the mouse does, else what is on the lane
                        Txt { objectName: row.objectName + "-note"; visible: t.tall >= 78; width: parent.width; px: 12; color: Rink.mute; wrapMode: Text.Wrap; maximumLineCount: 2
                              text: mixed.over ? (row.s.shuffle ? qsTr("Shuffle is on") : qsTr("Shuffle"))
                                  : kept.over ? (row.s.hold ? qsTr("Carries on where it stopped") : qsTr("Stop goes to the next song"))
                                  : again.over ? (row.s.loop ? qsTr("Repeat is on") : qsTr("Repeat"))
                                  : row.s.auto && (!long || over.containsMouse) ? qsTr("Runs by itself") : long || qsTr("Empty")
                              readonly property string long: (RcpGame.tick, row.s, RcpViews.laneNote(row.s.addr, t.tall < (row.s.sounds ? 106 : 91))) }
                        Item { visible: modes.visible; width: 1; height: 2 }
                        // the lane's switches, as in the covers (#151)
                        Row {
                            id: modes
                            // their icons are not clipped by the list (Qt's Shape): shown while the lane's middle is in sight
                            visible: row.s.addr !== "" && t.tall >= 56 && row.y + row.height / 2 + 12 > rows.contentY
                                     && row.y + row.height / 2 + 12 < rows.contentY + rows.height
                            spacing: 5
                            LaneMode { id: mixed; addr: row.s.addr; objectName: row.objectName + "-shuffle"; flag: "SHUFFLE"; on: !!row.s.shuffle; icon: "shuffle" }
                            LaneMode { id: again; addr: row.s.addr; objectName: row.objectName + "-loop"; flag: "LOOP"; on: !!row.s.loop; icon: "loop" }
                            LaneMode { id: kept; addr: row.s.addr; objectName: row.objectName + "-hold"; flag: "HOLD"; on: !!row.s.hold; icon: "carry" }
                        }
                    }
                    // the lower edge: every lane's height
                    MouseArea {
                        objectName: row.objectName + "-edge"
                        z: 20; width: 134; height: 10; anchors.bottom: parent.bottom; anchors.bottomMargin: -4
                        preventStealing: true; cursorShape: Qt.SizeVerCursor
                        property real y0
                        property int was
                        onPressed: m => { t.open = row.s.addr; y0 = mapToItem(t, 0, m.y).y; was = t.tall }
                        onPositionChanged: m => { if (pressed) t.size(was + mapToItem(t, 0, m.y).y - y0) }
                    }
                    Rectangle { x: 134; y: 1; width: 1; height: parent.height - 2; color: RcpLook.line }
                    PinchHandler { target: null; onScaleChanged: times => t.zoom(times, strip, centroid.position.x - strip.x) }
                    Flickable {
                        id: strip
                        objectName: "tl-" + row.s.addr + "-strip"
                        x: 135; width: parent.width - x - 6; height: parent.height
                        clip: true
                        contentWidth: row.full + 60 + row.room
                        flickableDirection: Flickable.HorizontalFlick
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.horizontal: ScrollBar { height: 6; policy: strip.contentWidth > strip.width ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
                        WheelHandler { acceptedModifiers: Qt.ControlModifier; onWheel: e => t.zoom(Math.pow(1.25, e.angleDelta.y / 120), strip, point.position.x) }
                        WheelHandler { acceptedModifiers: Qt.ShiftModifier; onWheel: e => t.size(t.tall + e.angleDelta.y / 120 * 14) }
                        MouseArea { width: strip.contentWidth; height: strip.height; onClicked: { t.open = row.s.addr; t.sel = null; t.forceActiveFocus() } }
                        Txt { visible: !row.s.mixes.length && !row.aimed; x: 14; height: strip.height; px: 14; color: Rink.mute; text: qsTr("Drag a song here") }
                        Repeater {
                            model: row.s.mixes.length
                            Item {
                                id: mix
                                required property int index
                                readonly property var m: row.s.mixes[index] || ({ st: "w", name: "", songs: [] })
                                readonly property var g: row.geo[index] || ({ x: 0, w: 40, sec: 0, songs: [] })
                                readonly property bool playing: m.st === "p"
                                readonly property bool lit: playing || m.st === "n"
                                readonly property bool inHand: !!t.held && t.held.kind === "mix" && t.held.addr === row.s.addr && t.held.mix === index
                                readonly property var self: ({ kind: "mix", addr: row.s.addr, mix: index, alone: m.songs.length === 1, songs: m.songs, name: m.name, long: g.sec })
                                objectName: "tl-" + row.s.addr + "-" + index
                                property string text: m.name
                                x: g.x; width: g.w
                                y: 8; height: row.height - 18
                                opacity: inHand ? .35 : 1
                                property real slide: row.room && index >= t.target.before ? row.room : 0
                                Behavior on slide { enabled: !!t.held; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                                transform: Translate { x: mix.slide }

                                // the bar, which is the mix
                                Rectangle {
                                    id: bar
                                    width: parent.width; height: t.inner >= 20 ? 28 : parent.height; radius: 8
                                    color: mix.lit ? row.tint : Rink.mix(row.tint, RcpLook.bg, .3)
                                    readonly property color ink: mix.lit ? Rink.accInk : Rink.strong
                                    Dots { id: dots; x: 10; anchors.verticalCenter: parent.verticalCenter; ink: bar.ink }
                                    // the name stays in sight while a long mix is scrolled past
                                    Txt { x: Math.max(26, Math.min(bar.width - 200, strip.contentX - mix.x + 10)); width: Math.max(0, (apart.visible ? apart.x : lasts.x) - x - 8); height: parent.height; px: 13; font.weight: Font.Bold; color: bar.ink
                                          text: (mix.playing ? (row.s.paused ? qsTr("PAUSED") : qsTr("PLAYING")) + "  " : "") + mix.m.name }
                                    Grab { objectName: mix.objectName + "-bar"; anchors.fill: parent; movable: !mix.playing; what: mix.self
                                           onTapped: { t.pick(row.s.addr, mix.m.songs[0].place, "mix"); if (!mix.playing) { t.put(mix.m.songs[0].place, mix.m.songs[0].start); RcpViews.makeMixNext(row.s.addr, mix.index) } } }
                                    Rectangle { visible: row.chosen && !!t.cur && t.sel.kind === "mix" && t.cur.mix === mix.index; anchors.fill: parent; radius: 8; color: "transparent"; border.width: 2; border.color: Rink.strong }
                                    Txt { id: apart; objectName: mix.objectName + "-unmix"; visible: !mix.playing && mix.m.songs.length > 1 && bar.width > 260
                                          anchors.right: lasts.left; anchors.rightMargin: 12; height: parent.height; text: qsTr("Unmix"); px: 12; font.weight: Font.DemiBold; color: bar.ink; opacity: ap.containsMouse ? 1 : .7
                                          font.underline: ap.containsMouse
                                          MouseArea { id: ap; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: RcpViews.unmix(row.s.addr, mix.index) } }
                                    Txt { id: lasts; anchors.right: parent.right; anchors.rightMargin: 10; height: parent.height; visible: bar.width > 100; text: Util.fmt(mix.g.sec); num: true; px: 12; color: bar.ink }
                                }
                                Repeater {
                                    model: t.inner >= 20 ? mix.m.songs.length : 0
                                    Item {
                                        id: piece
                                        required property int index
                                        readonly property var o: mix.m.songs[index] || ({ clip: "", name: "", place: 0, start: 0, end: 0, length: 0, join: "", joinSec: 0, fade: 0, st: "w" })
                                        readonly property var p: t.part(row.s.addr, o)
                                        readonly property var g: mix.g.songs[index] || ({ x: 0, w: 0 })
                                        readonly property bool last: index === mix.m.songs.length - 1
                                        readonly property bool picked: !!t.cur && row.chosen && t.sel.kind === "song" && t.sel.place === o.place
                                        readonly property real joinSec: p !== o && p.join > 0 ? p.join : o.joinSec
                                        readonly property bool joinPicked: !!t.cur && row.chosen && t.sel.kind === "join" && t.sel.place === o.place
                                        readonly property var joinHeld: mix.playing || !index ? null
                                            : ({ kind: "join", addr: row.s.addr, mix: mix.index, place: o.place, songs: [o], ends: o.join === "cut" || (o.spotify && mix.m.songs[index - 1].spotify), name: o.join === "mix" ? qsTr("Crossfade") : o.join === "delay" ? qsTr("Delay") : qsTr("Cut"), long: 0 })
                                        readonly property real fade: p !== o && p.fade !== undefined ? p.fade : o.fade
                                        objectName: "tl-" + row.s.addr + "-song-" + o.place
                                        property string text: o.name + " " + Util.fmt1(p.start) + "–" + Util.fmt1(p.end)
                                        x: g.x; width: g.w; y: 30; height: mix.height - 30
                                        opacity: t.held && t.held.kind === "song" && t.held.addr === row.s.addr && t.held.place === o.place ? .35 : 1
                                        Rectangle { anchors.fill: parent; radius: 6; color: row.tint; opacity: mix.playing ? .28 : .14 }
                                        Rectangle { anchors.fill: parent; radius: 6; color: "transparent"; border.width: piece.picked ? 2 : 1; border.color: piece.picked ? Rink.strong : Rink.mix(row.tint, RcpLook.bg, .45) }
                                        // only what is in sight is drawn
                                        Wave {
                                            readonly property real x0: Math.max(0, Math.floor((strip.contentX - mix.x - piece.x) / 300) * 300)
                                            // under the names where there is no room below them
                                            readonly property bool low: parent.height < 96
                                            x: x0; y: low ? 3 : 40; height: parent.height - y - 4; opacity: low ? .55 : 1
                                            width: mix.x + piece.x > strip.contentX + strip.width + 300 ? 0 : Math.max(0, Math.min(piece.width - x0, strip.width + 600))
                                            tint: Rink.mix(row.tint, RcpLook.bg, .8)
                                            from: piece.p.start + x0 / t.scale; to: from + width / t.scale
                                            song: piece.o.clip
                                        }
                                        Grab { id: body; anchors.fill: parent; movable: !mix.playing && !t.cutting
                                               cursorShape: t.cutting && !mix.playing ? Qt.CrossCursor : dragging ? Qt.ClosedHandCursor : movable ? Qt.OpenHandCursor : Qt.ArrowCursor
                                               // under the mouse, or the line when it is near
                                               readonly property real raw: piece.o.start + mouseX / t.scale
                                               readonly property bool onLine: t.cutting && !mix.playing && containsMouse && t.onLine(row.s.addr, piece.o.place, raw)
                                               readonly property real sec: onLine ? t.at.sec : raw
                                               onOnLineChanged: t.snapped = onLine
                                               onTapped: {
                                                   const s = t.cutting ? t.snap(row.s.addr, piece.o.place, piece.o.start + from.x / t.scale) : piece.o.start + from.x / t.scale
                                                   if (t.cutting && !mix.playing) { t.open = row.s.addr; t.sel = null; t.forceActiveFocus(); RcpViews.cutSong(row.s.addr, piece.o.place, piece.o.start, s, piece.o.end); t.line = { addr: row.s.addr, place: piece.o.place + 1, sec: s }; return }
                                                   t.pick(row.s.addr, piece.o.place, "song")
                                                   if (!mix.playing) t.put(piece.o.place, s)
                                               }
                                               // where the scissors would cut
                                               Rectangle { visible: t.cutting && !mix.playing && body.containsMouse; x: (body.sec - piece.o.start) * t.scale; width: body.onLine ? 2 : 1; height: parent.height; color: body.onLine ? Rink.acc : Rink.strong
                                                           Txt { x: 5; y: parent.height - 20; text: Util.fmt1(body.sec); px: 11; num: true; font.weight: Font.Bold; color: Rink.strong; style: Text.Outline; styleColor: RcpLook.bg } }
                                               what: ({ kind: "song", addr: row.s.addr, mix: mix.index, alone: mix.m.songs.length === 1, place: piece.o.place, songs: [piece.o], name: piece.o.name, long: piece.o.end - piece.o.start }) }
                                        // the names stay in sight while a long song is scrolled past
                                        Item {
                                            readonly property real from: 12 + (piece.o.join === "mix" ? Math.min(piece.o.joinSec * t.scale, piece.width / 2) : 0)
                                            x: Math.max(from, Math.min(piece.width - width - 10, strip.contentX - mix.x - piece.x + 8))
                                            y: 5; height: 32; width: Math.min(piece.width - from - 10, 220)
                                            visible: width > 36 && t.inner >= 36
                                            Rectangle { visible: t.inner < 96; anchors.fill: parent; anchors.margins: -2; radius: 6; color: Qt.alpha(RcpLook.bg, .6) }
                                            RcpCover { id: face; visible: AppSettings.covers; song: piece.o.clip; side: 32; radius: 5 }
                                            Txt { anchors.left: face.visible ? face.right : parent.left; anchors.leftMargin: 8; anchors.right: parent.right; text: piece.o.name; px: 13; font.weight: Font.DemiBold; color: piece.o.missing ? Rink.warn : Rink.strong }
                                            Txt { anchors.left: face.visible ? face.right : parent.left; anchors.leftMargin: 8; anchors.right: parent.right; y: 17; px: 11; num: true; color: Rink.mute
                                                  text: piece.o.missing ? qsTr("missing") : Util.fmt(piece.p.start) + " – " + Util.fmt(piece.p.end) }
                                        }
                                        // where it plays now
                                        Rectangle {
                                            readonly property real at: (RcpGame.tick, piece.o.st === "p" && !row.s.preview ? RcpViews.playhead(row.s.addr, piece.o.clip) : -1)
                                            visible: at >= piece.o.start && at <= piece.o.end
                                            x: (at - piece.o.start) * t.scale; width: 2; height: parent.height; color: Rink.strong; z: 6
                                        }
                                        Curve { visible: piece.o.join === "mix" && width > 4; cross: true; width: Math.min(piece.width, piece.joinSec * t.scale); height: parent.height; opacity: .8
                                                Rectangle { anchors.fill: parent; z: -1; color: Rink.strong; opacity: .14 } }
                                        Curve { visible: piece.last && piece.fade > 0; anchors.right: parent.right; width: Math.min(piece.width, piece.fade * t.scale); height: parent.height; ink: Rink.acc }

                                        component Side: Rectangle {
                                            id: side
                                            property bool atStart: true
                                            width: 8; height: parent.height; radius: 4; z: 4
                                            x: atStart ? 0 : parent.width - width
                                            color: grip.containsMouse || grip.pressed ? Rink.strong : row.tint
                                            visible: !mix.playing
                                            MouseArea {
                                                id: grip
                                                objectName: piece.objectName + (side.atStart ? "-start" : "-end")
                                                anchors.fill: parent; anchors.margins: -3
                                                hoverEnabled: true; preventStealing: true; cursorShape: Qt.SizeHorCursor
                                                property real x0
                                                onPressed: m => { t.fresh(); x0 = mapToItem(t, m.x, 0).x }
                                                onPositionChanged: m => {
                                                    if (!pressed || !t.edge && Math.abs(mapToItem(t, m.x, 0).x - x0) < 3) return // a click is no drag
                                                    const by = (mapToItem(t, m.x, 0).x - x0) / t.scale, o = piece.o, long = o.length > 0 ? o.length : o.end + 600
                                                    const raw = side.atStart ? Math.max(0, Math.min(o.end - .5, o.start + by)) : Math.max(o.start + .5, Math.min(long, o.end + by))
                                                    const sec = t.snap(row.s.addr, o.place, raw)
                                                    t.edge = { addr: row.s.addr, place: o.place, left: side.atStart, start: side.atStart ? sec : o.start, end: side.atStart ? o.end : sec }
                                                    t.snapped = sec !== raw
                                                }
                                                onReleased: { const e = t.edge; if (e) { RcpViews.setPart(e.addr, e.place, e.start, e.end); hold.restart() } }
                                                onCanceled: t.edge = null
                                            }
                                        }
                                        Side { atStart: true }
                                        Side { atStart: false }
                                        // how it follows the one before, a thing of its own: clicked, made longer by its edge, deleted
                                        Item {
                                            id: way
                                            objectName: piece.objectName + "-way"
                                            readonly property real w: Math.min(piece.o.join === "mix" ? piece.width : 1e6, piece.o.join === "cut" ? 0 : piece.joinSec * t.scale)
                                            visible: piece.index > 0
                                            x: piece.o.join === "delay" ? -w : piece.o.join === "mix" ? 0 : -3
                                            width: piece.o.join === "cut" ? 6 : w; height: parent.height; z: 5
                                            Grab { visible: !t.cutting && !mix.playing; anchors.fill: parent; anchors.leftMargin: piece.o.join === "mix" ? 11 : -3; anchors.rightMargin: piece.o.join === "mix" ? 11 : -3
                                                   what: piece.joinHeld; movable: !!what; cursorShape: dragging ? Qt.ClosedHandCursor : Qt.PointingHandCursor; onTapped: t.pick(row.s.addr, piece.o.place, "join") }
                                            Rectangle { visible: piece.joinPicked; anchors.fill: parent; radius: 6; color: Qt.alpha(Rink.strong, piece.o.join === "cut" ? 1 : .12); border.width: 3; border.color: Rink.strong }
                                            MouseArea {
                                                objectName: way.objectName + "-edge"
                                                visible: piece.joinPicked && piece.o.join !== "cut" && !mix.playing
                                                x: piece.o.join === "mix" ? -4 : parent.width - 8; width: 12; height: parent.height
                                                preventStealing: true; cursorShape: Qt.SizeHorCursor
                                                property real x0
                                                onPressed: m => { t.fresh(); x0 = mapToItem(t, m.x, 0).x }
                                                onPositionChanged: m => {
                                                    const dx = mapToItem(t, m.x, 0).x - x0, o = piece.o
                                                    if (!pressed || !t.edge && Math.abs(dx) < 3) return
                                                    const most = o.join === "delay" ? 30 : Math.min(o.end - o.start, mix.g.songs[piece.index - 1].d)
                                                    let join = Math.max(.1, Math.min(most, o.joinSec + (o.join === "delay" ? dx : -dx) / t.scale))
                                                    // a crossfade begins on the line, in the song before
                                                    const was = mix.m.songs[piece.index - 1]
                                                    if (o.join === "mix" && t.onLine(row.s.addr, was.place, was.end - join) && was.end - t.at.sec >= .1 && was.end - t.at.sec <= most) { join = was.end - t.at.sec; t.snapped = true }
                                                    else t.snapped = false
                                                    t.edge = { addr: row.s.addr, place: o.place, start: o.start, end: o.end, left: false, join: join }
                                                }
                                                onReleased: { const e = t.edge; if (e) { RcpViews.setJoin(e.addr, e.place, piece.o.join, e.join); hold.restart() } }
                                                onCanceled: t.edge = null
                                            }
                                        }
                                        // the fade-out's handle
                                        Rectangle {
                                            visible: piece.last && !mix.playing
                                            x: parent.width - piece.fade * t.scale - 7; y: -5; z: 5; width: 14; height: 14; radius: 7
                                            color: Rink.acc; border.width: 2; border.color: RcpLook.bg
                                            MouseArea {
                                                objectName: piece.objectName + "-fade"
                                                anchors.fill: parent; anchors.margins: -5; preventStealing: true; cursorShape: Qt.SizeHorCursor
                                                property real x0
                                                property real was
                                                onPressed: m => { t.fresh(); x0 = mapToItem(t, m.x, 0).x; was = piece.o.fade }
                                                onPositionChanged: m => {
                                                    if (!pressed || !t.edge && Math.abs(mapToItem(t, m.x, 0).x - x0) < 3) return
                                                    const o = piece.o, raw = Math.max(.2, Math.min(o.end - o.start, was - (mapToItem(t, m.x, 0).x - x0) / t.scale))
                                                    // the fade-out begins on the line
                                                    const fade = t.onLine(row.s.addr, o.place, o.end - raw) && o.end - t.at.sec >= .2 ? o.end - t.at.sec : raw
                                                    t.snapped = fade !== raw
                                                    t.edge = { addr: row.s.addr, place: o.place, start: o.start, end: o.end, left: false, fade: fade }
                                                }
                                                onReleased: { const e = t.edge; if (e) { RcpViews.setFade(e.addr, e.place, e.fade); hold.restart() } t.pick(row.s.addr, piece.o.place, "end") }
                                                onCanceled: t.edge = null
                                            }
                                        }
                                        Pill {
                                            objectName: piece.objectName + "-join"
                                            visible: piece.index > 0 && t.inner >= 60 && piece.width > 90 && mix.g.songs[piece.index - 1].w > 60 // else they lie on each other
                                            x: (piece.o.join === "mix" ? Math.min(piece.width, piece.joinSec * t.scale) / 2 : piece.o.join === "delay" ? -piece.joinSec * t.scale / 2 : 0) - width / 2
                                            anchors.bottom: parent.bottom; anchors.bottomMargin: 6; z: 7
                                            text: piece.o.join === "mix" ? qsTr("Crossfade %1").arg(t.sec(piece.joinSec)) : piece.o.join === "delay" ? qsTr("Delay %1").arg(t.sec(piece.joinSec)) : qsTr("Cut")
                                            on: piece.joinPicked
                                            what: piece.joinHeld
                                            sized: piece.o.join !== "cut" && !mix.playing
                                            onBy: d => RcpViews.setJoin(row.s.addr, piece.o.place, piece.o.join, Math.max(.1, piece.o.joinSec + d))
                                            onClicked: t.pick(row.s.addr, piece.o.place, "join")
                                        }
                                        Pill {
                                            objectName: piece.objectName + "-fadeout"
                                            visible: piece.last && piece.width > 110 && t.inner >= 60
                                            anchors.right: parent.right; anchors.rightMargin: 12; anchors.bottom: parent.bottom; anchors.bottomMargin: 6; z: 7
                                            text: piece.fade > 0 ? qsTr("Fade-out %1").arg(t.sec(piece.fade)) : qsTr("Plays out")
                                            on: !!t.cur && row.chosen && t.sel.kind === "end" && t.sel.place === piece.o.place
                                            sized: piece.fade > 0 && !mix.playing
                                            onBy: d => RcpViews.setFade(row.s.addr, piece.o.place, piece.fade + d)
                                            onClicked: t.pick(row.s.addr, piece.o.place, "end")
                                        }
                                    }
                                }
                                // the line: what Space plays, dragged by its head
                                Rectangle {
                                    objectName: "tl-" + row.s.addr + "-head"
                                    readonly property var f: row.chosen && !t.live && t.at ? t.find(row.s.addr, t.at.place) : null
                                    readonly property real sec: f ? t.at.sec : 0
                                    readonly property bool snapped: visible && t.snapped
                                    visible: !!f && f.mix === mix.index
                                    x: visible ? mix.g.songs[f.i].x + (t.at.sec - f.song.start) * t.scale - (snapped ? 1.5 : 1) : 0
                                    y: -4; z: 30; width: snapped ? 3 : 2; height: parent.height + 6; color: snapped ? Rink.acc : Rink.strong
                                    Rectangle { x: -5; y: -2; width: 12; height: 12; radius: 3; color: parent.color; border.width: 1; border.color: RcpLook.bg }
                                    MouseArea {
                                        x: -10; y: -6; width: 22; height: 22; preventStealing: true; cursorShape: Qt.SizeHorCursor
                                        onPositionChanged: m => {
                                            if (!pressed) return
                                            const x = mapToItem(mix, m.x, 0).x, gs = mix.g.songs
                                            let i = gs.length - 1
                                            while (i > 0 && gs[i].x > x) --i
                                            const o = mix.m.songs[i]
                                            t.line = { addr: row.s.addr, place: o.place, sec: Math.max(o.start, Math.min(o.end, o.start + (x - gs[i].x) / t.scale)) }
                                            if (t.going) RcpViews.stopPreview(row.s.addr)
                                        }
                                    }
                                }
                                Txt { visible: mix.index < row.s.mixes.length - 1; x: parent.width; width: t.gap; height: parent.height; horizontalAlignment: Text.AlignHCenter
                                      text: qsTr("next\npress"); px: 11; color: Rink.mute; opacity: row.room ? 0 : 1; maximumLineCount: 2; elide: Text.ElideNone }
                            }
                        }
                        // where it lands: itself, faint, or a line inside a mix
                        Rectangle {
                            id: ghost
                            objectName: "tl-" + row.s.addr + "-ghost"
                            visible: row.aimed && !!t.held && t.held.kind !== "tool" && !t.target.joined
                            readonly property real long: t.held ? t.held.long : 0
                            x: row.aimed ? t.target.x : 0; y: 8; height: row.height - 18
                            width: Math.max(60, Math.min(420, long * t.scale))
                            radius: 8; color: Rink.mix(row.tint, RcpLook.bg, .3); opacity: .7
                            border.width: 2; border.color: row.tint
                            Txt { x: 10; width: parent.width - 16; height: Math.min(28, parent.height); text: t.held ? t.held.name : ""; px: 13; font.weight: Font.DemiBold; color: Rink.strong }
                        }
                        Rectangle { objectName: "tl-" + row.s.addr + "-line"; visible: row.aimed && !ghost.visible; x: row.aimed ? t.target.x - 2 : 0; y: 6; width: 4; height: parent.height - 12; radius: 2; color: Rink.strong; z: 9 }
                    }
                }
            }
        }
    }
    // an edge stays where it was let go until the server has answered
    Timer { id: hold; interval: 500; onTriggered: t.edge = null }
    Connections { target: RcpViews; function onLanesChanged() { if (hold.running) { hold.stop(); t.edge = null } } }

    RcpBin {
        id: bin
        objectName: "tl-bin"
        anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; anchors.bottomMargin: -t.under
        up: !!t.held && !!t.held.addr && !t.landing
        over: t.binned
        readonly property var h: t.held || ({ kind: "", songs: [], ends: false })
        text: h.kind !== "join" ? qsTr("Take it off the lane") : qsTr("Take the transition away")
        note: h.kind !== "join" ? (h.songs.length > 1 ? qsTr("The songs stay in Media") : qsTr("The song stays in Media")) : h.ends ? qsTr("Each song gets a press of its own") : qsTr("The songs meet with a clean cut")
    }

    // what the hand holds
    Rectangle {
        objectName: "tl-held"
        rotation: t.binned ? -6 : 0
        visible: !!t.held && t.held.kind !== "new" && !t.landing
        x: t.hand.x + 8; y: t.hand.y + 12; z: 100; width: what.implicitWidth + 28; height: 34; radius: 9
        color: RcpLook.bg; opacity: .94; border.width: 2; border.color: Rink.acc
        Txt { id: what; x: 14; height: parent.height; text: t.held ? t.held.name : ""; px: 14; font.weight: Font.DemiBold; color: Rink.strong }
    }
}
