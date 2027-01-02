import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// Planning's timeline (#98): every lane shows its mixes by the second, with their sound, all at one scale and one height,
// as an editor's tracks. A mix is dragged by the bar above it, one song by its body, and a transition from the tools onto
// the place between two songs, which makes them one mix. Edges and the round handle of a fade-out are dragged. What is
// clicked is selected: Delete takes it away. The transport and Space play the chosen lane from the line (#120). A song is known by its place in the lane's plan, 1 the first. Times in seconds.
Item {
    id: t
    objectName: "timeline"
    readonly property var pads: player.pads
    readonly property var lane: player.lane
    readonly property string opened: player.opened
    property real inset: 0 // the tools begin here
    property real under: 0 // the page goes on this far below
    property real drawer: 0 // and the lanes here
    // the lane being named, and what is written so far
    property string naming: ""
    property string written: ""
    function named(ok) { const a = naming; naming = ""; if (ok && a && written.trim()) GameTypes.rename(a, written.trim()) }
    property bool cutting: false // the scissors: a click in a song makes two of it
    property real scale: 14 // px a second
    onScaleChanged: { for (let i = 0; i < lanes.count; ++i) { const l = lanes.itemAt(i); if (l) l.strip.kept = 0 } }
    readonly property real gap: 54 // between two mixes: the next press
    // every lane's height; low ones show the bars of their mixes alone
    readonly property int tall: AppSettings.laneHeight
    readonly property int inner: tall - 54 // a song's
    function size(px) {
        const i = opened, was = groups.base.tops[i] || 0, all = Math.max(1, groups.base.height), y = was - rows.contentY, high = tall
        AppSettings.laneHeight = Math.round(px)
        // the lane that is chosen stays where it is, when it is in sight; else the one in the middle
        const to = y > -high / 2 && y < rows.height - high / 2 ? (groups.base.tops[i] || 0) - Math.max(0, y) : (rows.contentY + rows.height / 2) * groups.base.height / all - rows.height / 2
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
    // `join`: how it follows the one before from now on, when that was just changed
    function pick(addr, place, kind, join) {
        player.open = addr; sel = { addr: addr, place: place, kind: kind }; forceActiveFocus()
        // a transition or a fade-out is heard from a little before it; a cut is only chosen, and the line stays (#355)
        const f = find(addr, place)
        if (kind === "join" && f && (join || f.song.join) === "cut") return
        const o = kind === "join" ? f && f.before : f && f.song
        still = !!o && (kind === "join" || kind === "end") && inSight(addr, o.place)
        if (still) { const f = lanes.itemAt(pads.findIndex(x => x.addr === addr)).strip; f.kept = f.contentX + f.width }
        if (o && (kind === "join" || kind === "end"))
            put(o.place, Math.max(o.start, o.end - 3 - (kind === "end" ? o.fade : f.song.join === "mix" ? f.song.joinSec : 0)))
        still = false
    }
    property bool still: false // what was picked stays under the hand, wherever the line goes (#311)
    // the end of a song is in sight
    function inSight(addr, place) {
        const f = find(addr, place), l = f ? lanes.itemAt(pads.findIndex(x => x.addr === addr)) : null
        const x = l ? l.geo[f.mix].x + l.geo[f.mix].songs[f.i].x + l.geo[f.mix].songs[f.i].w : -1
        return !!l && x >= l.strip.contentX && x <= l.strip.contentX + l.strip.width
    }
    // two parts of one song, cut and not changed since: Delete heals the cut (#315)
    function heals(song, before) { return song.join === "cut" && !song.spotify && song.clip === before.clip && Math.abs(before.end - song.start) < .0005 }
    // what Delete does next with how a song follows the one before
    function deletes(song, before) {
        return heals(song, before) ? qsTr("Delete: one song again") : song.join !== "cut" && !(song.spotify && before.spotify) ? qsTr("Delete: a clean cut, with no gap")
             : qsTr("Delete: two songs, each with a press of its own")
    }
    // takes away how the song find() gave follows the one before: a clean cut is left (true), and of a cut nothing. Two
    // songs of Spotify have no cut between them
    function unjoin(f) {
        if (heals(f.song, f.before)) { OvcpViews.healCut(f.lane.addr, f.song.place); return false }
        const clean = f.song.join !== "cut" && !(f.song.spotify && f.before.spotify)
        OvcpViews.setJoin(f.lane.addr, f.song.place, clean ? "cut" : "end", 0)
        return clean
    }
    // Delete: a crossfade or a delay becomes a clean cut, and a cut is taken away, so that each song has its own press
    function remove() {
        if (!cur || cur.st === "p") return
        const s = sel, o = cur.song
        if (s.kind === "join") { if (!unjoin(cur)) sel = null; return }
        if (s.kind === "end") return OvcpViews.setFade(s.addr, s.place, 0)
        sel = null
        if (s.kind === "mix") OvcpViews.removeMix(s.addr, cur ? cur.mix : lane.mixes.findIndex(m => m.songs.some(x => x.place === s.place)))
        else OvcpViews.removeAlone(s.addr, s.place)
    }

    // ---- what plays the chosen lane, from the line: the page's, one for both its views (#164)
    required property var player
    readonly property bool live: player.live
    readonly property bool going: player.going
    readonly property var at: player.at
    function put(place, sec) { opening.stop(); player.put(place, sec) }
    Connections { target: t.player; function onMoved() { t.show() } function onOpenedChanged() { t.sel = null } }
    // the line in sight
    function show() {
        if (still) return
        const l = lanes.itemAt(pads.findIndex(x => x.addr === opened)), x = l ? l.lineX() : -1
        if (x >= 0 && (x < l.strip.contentX || x > l.strip.contentX + l.strip.width - 10))
            l.strip.contentX = Math.max(0, Math.min(Math.max(0, l.strip.contentWidth - l.strip.width), x - 60))
    }
    // while it plays, the lane turns its page, unless someone looks elsewhere
    onAtChanged: {
        const l = going ? lanes.itemAt(pads.findIndex(x => x.addr === opened)) : null, x = l ? l.lineX() : -1
        if (l && x > l.strip.contentX + l.strip.width - 10 && x < l.strip.contentX + l.strip.width + 2 * scale) show()
    }
    function sec(s) { return s < 0.05 ? "0 s" : (Math.round(s * 10) / 10) + " s" }
    // ---- snapping: a time in the song `place` of the lane `addr`, within 8 px of the line, is the line's
    readonly property real near: 8
    function onLine(addr, place, sec) { const a = at; return !live && addr === opened && !!a && a.place === place && Math.abs(sec - a.sec) * scale <= near }
    function snap(addr, place, sec) { return onLine(addr, place, sec) ? at.sec : sec }
    // something in the hand, or the scissors, is on the line: it is shown brighter
    property bool snapped: false

    // ---- where everything is
    // an edge, a fade or a transition in the hand: {addr, place, start, end, fade, left, join, prev}; `prev`: the song before, whose
    // end goes with a crossfade (#341)
    property var edge: null
    // in the hand still: one that was let go only waits for the server, and may be undone at once
    readonly property bool edging: !!edge && !hold.running
    // a new press begins with nothing left of the last one
    function fresh() { hold.stop(); edge = null; snapped = false }
    function part(addr, s) { return !edge || edge.addr !== addr ? s : edge.place === s.place ? edge : edge.prev && edge.prev.place === s.place ? edge.prev : s }
    // the songs of a mix: [{x, w}] in px, and how long it all is
    function layout(addr, songs) {
        let at = 0, off = 0
        const out = []
        for (let i = 0; i < songs.length; ++i) {
            const s = songs[i], p = part(addr, s), d = p.end - p.start, span = p.join > 0 ? p.join : s.joinSec
            if (i && s.join === "mix") at -= Math.min(span, d, out[i - 1].d)
            else if (i && s.join === "delay") at += span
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
    onLiftedChanged: if (lifted) touched = true // another lane first is no reason to change the scale
    onEdgeChanged: if (edge) touched = true; else snapped = false
    function fit() {
        if (first && !touched) scale = Math.max(3, Math.min(40, (width - 220) / Math.max(5, layout("", first.songs).sec)))
        if (opening.running) Qt.callLater(centre)
    }
    // opened while a lane plays: where it plays is in the middle (#239), also when the songs' lengths come a little later
    Timer { id: opening; interval: 1500; running: true }
    function enter() { touched = false; before = null; opening.restart(); Qt.callLater(fit) }
    // that it plays, and where, may be heard of only after the page is there (#436); not once the user has taken hold of it
    Connections { target: OvcpViews; enabled: opening.running && !t.touched; function onChanged() { Qt.callLater(t.centre) } }
    function centre() {
        for (let i = 0; i < lanes.count; ++i) {
            // asked a moment late: a lane that is being taken away with its page has no functions any more
            const l = lanes.itemAt(i), x = l && l.playX ? l.playX() : -1
            if (x < 0) continue
            l.strip.contentX = Math.max(0, Math.min(Math.max(0, l.strip.contentWidth - l.strip.width), x - l.strip.width / 2))
            if (l.y < rows.contentY || l.y + l.height > rows.contentY + rows.height)
                rows.contentY = Math.max(0, Math.min(Math.max(0, rows.contentHeight - rows.height), l.y + l.height / 2 - rows.height / 2))
        }
    }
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
        scale = Math.max(least, Math.min(most, (l.strip.width - Math.max(20, l.after) - gap * (l.geo.length - 1)) / Math.max(1, sec)))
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
    Component.onCompleted: Qt.callLater(fit)

    // ---- the hand: {kind: "mix"|"song"|"join"|"new"|"tool", addr, mix, place, alone, clip, tool, sec, songs, name, span}
    property var held: null
    property point hand
    property var lifted: null // the lane dragged by its name
    signal thrown(string addr) // and let go of over the bin (#170)
    signal adds(int ch, string name) // a new lane, asked for by the page (#313)
    signal asked(string addr, point at) // and its menu
    signal handed(string addr, Item chip) // and the settings of its hand-over (#330)
    function overBin(p) { return bin.holds(t, p) }
    // where it lands: {addr, before, place, joined, x}: before mix `before`, or as the song `place`, into a mix
    property var target: null
    // it is over the bin: let go there, it is taken off its lane (#138)
    property bool binned: false
    property bool landing: false
    property var dropped: null
    Timer { id: landed; interval: 600; onTriggered: t.letGo() }
    // let go only when what the hand holds is not there now
    Connections {
        target: OvcpViews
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
            if (h.kind === "mix") OvcpViews.removeMix(h.addr, h.mix)
            else if (h.kind === "song") OvcpViews.removeAlone(h.addr, h.place)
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
            OvcpViews.setJoin(g.addr, g.place, h.tool, h.sec)
            pick(g.addr, g.place, "join", h.tool)
            dropped = sel // chosen again, and in sight, when it is there
        } else if (h.all)
            OvcpViews.dropLinked(g.addr, g.before)
        else if (h.kind === "new")
            OvcpViews.insertSong(h.clip, g.addr, g.place, g.joined)
        else if (h.kind === "mix" || (h.alone && !g.joined))
            OvcpViews.moveMix(h.addr, h.mix, g.addr, g.before)
        else
            OvcpViews.moveAlone(h.addr, h.place, g.addr, g.place, g.joined)
    }
    function pull(at, size) { return at < 60 ? -Math.min(1, (60 - at) / 60) : at > size - 60 ? Math.min(1, (at - size + 60) / 60) : 0 }
    Timer {
        interval: 16; repeat: true
        running: (!!t.held && !t.landing) || !!t.lifted
        onTriggered: {
            if (t.binned) return
            const p = rows.mapFromItem(t, t.hand.x, t.hand.y)
            rows.contentY = Math.max(0, Math.min(Math.max(0, rows.contentHeight - rows.height), rows.contentY + 10 * t.pull(p.y, rows.height)))
            if (t.lifted) return t.lifted.grip.follow()
            const l = t.target ? lanes.itemAt(t.pads.findIndex(x => x.addr === t.target.addr)) : null
            if (l) {
                const f = l.strip, x = f.mapFromItem(t, t.hand.x, t.hand.y).x
                f.contentX = Math.max(0, Math.min(Math.max(0, f.contentWidth - f.width), f.contentX + 16 * t.pull(x, f.width)))
            }
            t.aim(t.hand)
        }
    }
    focus: true
    Keys.onEscapePressed: e => { e.accepted = !!held || !!lifted || cutting || !!sel; if (lifted) lifted.grip.letGo(); else if (held) letGo(); else if (cutting) cutting = false; else sel = null }
    Keys.onPressed: e => {
        if (e.key === Qt.Key_Z && e.modifiers === Qt.ShiftModifier) whole()
        else if (e.modifiers & Qt.ControlModifier && (e.key === Qt.Key_Plus || e.key === Qt.Key_Equal)) zoom(1.35)
        else if (e.modifiers & Qt.ControlModifier && e.key === Qt.Key_Minus) zoom(1 / 1.35)
        else if (e.key === Qt.Key_Delete || e.key === Qt.Key_Backspace) remove()
        else if (e.key === Qt.Key_Home) player.toStart()
        else if (e.key === Qt.Key_Left || e.key === Qt.Key_Right) player.step((e.key === Qt.Key_Left ? -1 : 1) * (e.modifiers & Qt.ShiftModifier ? 1 : .1))
        else if (e.key === Qt.Key_C && !e.modifiers) cutting = true
        else if (e.key === Qt.Key_V && !e.modifiers) cutting = false
        else return
        e.accepted = true
    }

    component Grab: Grip {
        property var what: null
        onBegan: if (t.landing) t.letGo()
        onLifted: {
            t.held = what
            if (what.addr || what.kind === "tool") t.forceActiveFocus() // Esc is for what is in the hand, not for the music
        }
        onCarried: (x, y) => { if (t.held) t.aim(mapToItem(t, x, y)) }
        onDropped: (x, y) => { if (t.held) t.aim(mapToItem(t, x, y)); t.drop() }
        onLost: t.letGo()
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
        property string tip // what Delete does with it, under the mouse
        property string note // and what there is to know of it
        property string icon // where there is no room for the words, `room` px wide (#316)
        property real room: 0
        readonly property bool small: room > 0 && !on
        signal clicked()
        signal by(real sec)
        readonly property real side: on && sized ? 26 : 0
        width: small ? room : words.implicitWidth + 20 + 2 * side; height: 24; radius: Math.min(12, width / 2)
        color: on ? Rink.acc : OvcpLook.bg
        border.width: 1; border.color: on ? Rink.acc : Rink.mix(Rink.strong, Rink.panel, .5)
        OvcpIcon { visible: pill.small; anchors.centerIn: parent; size: Math.min(15, pill.width - 2); stroke: 2; name: pill.icon; color: Rink.strong }
        Txt { id: words; visible: !pill.small; anchors.centerIn: parent; text: pill.text; px: 12; font.weight: Font.Bold; color: pill.on ? Rink.accInk : Rink.strong }
        HoverTip { text: (pill.note ? pill.note + "\n" : "") + pill.tip; shown: !!pill.tip && over.containsMouse && !t.held; y: -height - 6 }
        Grab { id: over; anchors.fill: parent; anchors.margins: -3; what: pill.what; movable: !!what; cursorShape: dragging ? Qt.ClosedHandCursor : Qt.PointingHandCursor; onTapped: pill.clicked() }
        Repeater {
            model: pill.side ? [-.1, .1] : []
            Rectangle {
                required property real modelData
                objectName: pill.objectName + (modelData < 0 ? "-less" : "-more")
                x: modelData < 0 ? 3 : pill.width - width - 3; y: 3; width: 24; height: 18; radius: 9; color: Qt.alpha(Rink.accInk, less.containsMouse ? .35 : .15)
                Txt { anchors.centerIn: parent; text: parent.modelData < 0 ? "−" : "+"; px: 14; font.weight: Font.Bold; color: Rink.accInk }
                Hit { id: less; anchors.margins: -3; onClicked: pill.by(parent.modelData) }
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
        color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line
        Txt { id: says; x: 10; height: parent.height; px: 13; color: Rink.strong }
    }

    readonly property string cutIcon: "M6 4a3 3 0 1 0 .01 0M6 14a3 3 0 1 0 .01 0M8.5 8.8L20 18M8.5 15.2L20 6"
    readonly property string mixIcon: "M4 6c8 0 8 12 16 12M4 18c8 0 8-12 16-12"
    readonly property string delayIcon: "M3 6h5v12H3zM16 6h5v12h-5zM12 6v2M12 11v2M12 16v2"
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
            OvcpIcon { anchors.centerIn: parent; name: chip.icon; size: 20; stroke: 2; color: Rink.strong }
            Tip { objectName: chip.objectName + "-tip"; on: over.containsMouse && !t.held; text: chip.tip }
            Grab { id: over; anchors.fill: parent; movable: chip.dragged; cursorShape: dragging ? Qt.ClosedHandCursor : chip.dragged ? Qt.OpenHandCursor : Qt.PointingHandCursor; onTapped: chip.clicked() }
        }
        Chip { objectName: "tl-arrow"; icon: "M8 13V5.5a1.5 1.5 0 0 1 3 0V12M11 11.5v-8a1.5 1.5 0 0 1 3 0V12M14 6.5a1.5 1.5 0 0 1 3 0V12M17 8.5a1.5 1.5 0 0 1 3 0V15a6 6 0 0 1-6 6h-1.5a6 6 0 0 1-4.6-2.2L4.2 14.6a1.6 1.6 0 0 1 2.4-2.1L8 14"; tip: qsTr("Select and drag (V)"); on: !t.cutting; onClicked: t.cutting = false }
        Chip { objectName: "tl-scissors"; icon: t.cutIcon; tip: qsTr("Cut: click in a song (C)"); on: t.cutting; onClicked: t.cutting = !t.cutting }
        Item { width: 6; height: 1 }
        Chip { objectName: "tl-tool-mix"; dragged: true; icon: t.mixIcon; tip: qsTr("Crossfade: drag it between two songs")
               what: ({ kind: "tool", addr: "", tool: "mix", sec: 2, songs: [], name: qsTr("Crossfade"), span: 0 }) }
        Chip { objectName: "tl-tool-delay"; dragged: true; icon: t.delayIcon; tip: qsTr("Delay: drag it between two songs")
               what: ({ kind: "tool", addr: "", tool: "delay", sec: 1, songs: [], name: qsTr("Delay"), span: 0 }) }
    }
    // ---- the transport, for the lane that is chosen
    Transport {
        name: "tl"; player: t.player
        z: 49; room: t.width > 1180
        x: Math.max(tools.x + tools.width + 10, Math.min((parent.width - width) / 2, looks.x - width - 10))
    }
    Row {
        id: looks
        anchors.right: parent.right; z: 50; height: 40; spacing: 8
        LookTool {
            objectName: "tl-view"
            icon: "M12 3v18M8 7l4-4 4 4M8 17l4 4 4-4"; tip: qsTr("Lane height: or Shift and the wheel, or drag a lane's lower edge")
            on: heights.visible
            onClicked: heights.visible ? heights.close() : heights.open()
            Popup {
                id: heights
                y: 42; x: parent ? (parent.width - width) / 2 : 0; padding: 10
                closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
                background: Rectangle { radius: 10; color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line }
                contentItem: Column {
                    Txt { text: qsTr("Lane height"); px: 13; color: Rink.mute; leftPadding: 6 }
                    Slide { name: "tl-height"; span: t.width > 1300 ? 130 : 90; at: (t.tall - 44) / 216; step: .12; onTo: x => t.size(44 + 216 * x) }
                }
            }
        }
        Rectangle { width: 1; height: 22; y: 8; color: OvcpLook.line }
        LookTool { objectName: "tl-whole"; icon: "M3 5v14M21 5v14M7 12h10M10 9l-3 3 3 3M14 9l3 3-3 3"; tip: qsTr("The whole lane (Shift+Z); again: back"); on: !!t.before; onClicked: t.whole() }
        LookTool { objectName: "tl-detail"; icon: "M10 4a6 6 0 1 0 .01 0M14.5 14.5L20 20M10 7.5v5M7.5 10h5"; tip: qsTr("Close to what is selected"); onClicked: t.detail() }
        Slide { name: "tl-zoom"; span: t.width > 1300 ? 130 : 90; at: Math.log(t.scale / t.least) / Math.log(t.most / t.least); onTo: x => t.zoom(t.least * Math.pow(t.most / t.least, x) / t.scale) }
    }

    // ---- the lanes
    Flickable {
        id: rows
        anchors.top: tools.bottom; anchors.topMargin: 10; anchors.bottom: parent.bottom
        x: t.drawer; width: parent.width - x
        clip: true
        contentHeight: col.height
        LaneGroups { id: groups; groups: OvcpViews.groups; rowH: t.tall; space: 5; top: 32
                     lifted: t.lifted && !t.binned ? { addr: t.lifted.s.addr, dy: t.lifted.dy } : null }
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: rows.contentHeight > rows.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
        // where the lane in the hand lands
        Rectangle {
            objectName: "tl-lane-ghost"
            visible: !!t.lifted
            width: col.width; height: t.tall; radius: 12
            y: t.lifted ? groups.y(t.lifted.s.addr) : 0
            color: t.lifted ? Rink.mix(t.lifted.tint, OvcpLook.bg, .18) : "transparent"
            border.width: 2; border.color: t.lifted ? Rink.mix(t.lifted.tint, OvcpLook.bg, .6) : "transparent"
        }
        Item {
            id: col
            width: rows.width - (rows.contentHeight > rows.height + 1 ? 14 : 0)
            height: groups.now.height
            Txt { objectName: "tl-rule"; visible: Ovcp.connected; height: 26; px: 13; color: Rink.mute; text: qsTr("Lanes in the same bus take turns. Buses play together.") }
            BusAdd { named: "tl"; anchors.right: parent.right; height: 26; visible: Ovcp.connected }
            Repeater {
                model: Rows { of: OvcpViews.groups.length }
                GroupHead { required property int index
                    named: "tl"; group: OvcpViews.groups[index] || ({ ch: 0, name: "", music: true, lanes: [] })
                    y: groups.now.heads[index] || 0; width: col.width; lit: !!groups.landing && groups.landing.ch === group.ch
                    adds: !group.music ? qsTr("+ Add a sound effect") : qsTr("+ Add a lane")
                    onAdd: t.adds(group.ch, !group.music ? qsTr("New sound") : qsTr("New lane")) }
            }
            Repeater {
                id: lanes
                model: Rows { of: t.pads.length }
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
                    color: aimed || carried ? Rink.mix(tint, Rink.panel, .16) : OvcpLook.panel
                    border.width: chosen || aimed ? 2 : 1; border.color: chosen || aimed ? tint : OvcpLook.line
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
                    readonly property real after: hands.text ? hands.width + 26 : 0 // for the chip of its hand-over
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
                                    // the cut is where the song before ends, without what a crossfade has past it (#311, #341)
                                    const g = i ? geo[m] : geo[m - 1], before = g.songs[i ? i - 1 : g.songs.length - 1], end = g.x + before.x + before.w
                                    const at = i ? end - (ms[m].songs[i].join === "mix" ? ms[m].songs[i].over * t.scale : 0) : (geo[m].x + end) / 2
                                    // one that is in sight before any that is not
                                    const seen = end >= strip.contentX && end <= strip.contentX + strip.width
                                    if (!best || seen && !best.seen || seen === best.seen && Math.abs(at - x) < Math.abs(best.at - x))
                                        best = { addr: s.addr, before: m, place: ms[m].songs[i].place, joined: true, at: at, seen: seen, x: i ? at : end, span: h.sec, from: 0, note: "" }
                                }
                            if (best && h.tool === "mix") {
                                // over the cut, as it will be (#341)
                                const c = OvcpViews.crossing(best.addr, best.place, h.sec)
                                best.span = c.sec; best.from = c.over - c.sec; best.note = c.note
                            }
                            return best
                        }
                        let before = ms.length
                        for (let m = 0; m < ms.length; ++m) {
                            const g = geo[m]
                            // among the songs of a mix: into it, but for a mix and all songs of a link
                            if (h.kind !== "mix" && !h.all && ms[m].st !== "p" && ms[m].songs.length > 1 && x > g.x && x < g.x + g.w) {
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
                    LaneHead {
                        id: over
                        objectName: row.objectName + "-title"
                        width: 144; height: parent.height
                        view: t; lane: parent; column: col
                        onTapped: { t.player.open = row.s.addr; t.forceActiveFocus() }
                        onPlaced: (ch, at) => GameTypes.placeLane(row.s.addr, ch, at)
                        onThrown: t.thrown(row.s.addr)
                        onDoubleClicked: { t.written = row.s.name; t.naming = row.s.addr }
                    }
                    // dragged by its name: how far, and to how many places from its own; the others make room (#165)
                    property var grip: null // what it is held by
                    readonly property bool carried: t.lifted === row
                    property real dy: 0
                    readonly property real own: groups.base.tops[s.addr] || 0
                    readonly property var landing: carried ? groups.landing : null
                    y: own
                    z: carried ? 10 : 0
                    opacity: !carried ? 1 : t.binned ? .3 : .9
                    readonly property real aside: carried ? 0 : groups.y(s.addr) - own
                    transform: Translate { y: row.dy + row.slide }
                    property real slide: aside
                    Behavior on slide { enabled: !!t.lifted; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                    // where the line is in the strip
                    function lineX() {
                        const f = chosen && t.at ? t.find(s.addr, t.at.place) : null, g = f ? geo[f.mix] : null
                        return g ? g.x + g.songs[f.i].x + (t.at.sec - f.song.start) * t.scale : -1
                    }
                    // and where the lane plays for the arena
                    function playX() {
                        for (let m = 0; s.sounds && !s.preview && m < s.mixes.length && m < geo.length; ++m) {
                            const i = s.mixes[m].songs.findIndex(o => o.st === "p"), o = s.mixes[m].songs[i], sec = o ? OvcpViews.playhead(s.addr, o.clip) : -1
                            if (sec >= 0) return geo[m].x + geo[m].songs[i].x + (Math.min(o.end, sec) - o.start) * t.scale
                        }
                        return -1
                    }
                    function menuAt(p) { t.asked(s.addr, mapToItem(t, p.x, p.y)) }
                    TapHandler { acceptedButtons: Qt.RightButton; onTapped: e => row.menuAt(e.position) }
                    LaneBar { x: 1; y: 10; height: parent.height - 2 * y; tint: row.tint; lit: !!row.s.sounds }
                    // a double click on the name writes another: the pad's, everywhere
                    Field {
                        objectName: row.objectName + "-name"
                        visible: t.naming === row.s.addr && row.s.addr !== ""
                        x: 8; width: 132; height: 36; z: 21; anchors.verticalCenter: parent.verticalCenter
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
                        x: 16; width: 122; anchors.verticalCenter: parent.verticalCenter; spacing: 1
                        Txt { width: parent.width; text: row.s.name; px: t.tall >= 78 ? 17 : 14; font.weight: Font.Bold; color: Rink.strong }
                        PlayingMark { objectName: row.objectName + "-playing"; visible: !!row.s.sounds; tint: row.tint; moving: !row.s.paused; most: 127
                                      readonly property string rest: (OvcpGame.tick, row.s, OvcpViews.laneLeft(row.s.addr))
                                      text: (row.s.paused ? qsTr("PAUSED") : qsTr("PLAYING")) + (rest ? " · " + rest : "") }
                        Txt { objectName: row.objectName + "-note"; visible: t.tall >= 78; width: parent.width; px: 12; color: Rink.mute; wrapMode: Text.Wrap; maximumLineCount: 2
                              text: span || (row.s.goesOn ? qsTr("Runs by itself") : qsTr("Empty"))
                              readonly property string span: (OvcpGame.tick, row.s, OvcpViews.laneNote(row.s.addr, t.tall < (row.s.sounds ? 106 : 91) + (modes.two ? 23 : 0))) }
                        Item { visible: modes.visible; width: 1; height: 2 }
                        // the lane's switches, as in the covers (#151)
                        LaneModes {
                            id: modes
                            s: row.s; base: row.objectName; two: t.tall >= 98
                            // shown while the lane's middle is in sight
                            visible: row.s.addr !== "" && t.tall >= 56 && row.y + row.height / 2 + 12 > rows.contentY
                                     && row.y + row.height / 2 + 12 < rows.contentY + rows.height
                        }
                    }
                    // the lower edge: every lane's height
                    MouseArea {
                        objectName: row.objectName + "-edge"
                        z: 20; width: 144; height: 10; anchors.bottom: parent.bottom; anchors.bottomMargin: -4
                        preventStealing: true; cursorShape: Qt.SizeVerCursor
                        property real y0
                        property int was
                        onPressed: m => { t.player.open = row.s.addr; y0 = mapToItem(t, 0, m.y).y; was = t.tall }
                        onPositionChanged: m => { if (pressed) t.size(was + mapToItem(t, 0, m.y).y - y0) }
                    }
                    Rectangle { x: 144; y: 1; width: 1; height: parent.height - 2; color: OvcpLook.line }
                    PinchHandler { target: null; onScaleChanged: times => t.zoom(times, strip, centroid.position.x - strip.x) }
                    Flickable {
                        id: strip
                        objectName: "tl-" + row.s.addr + "-strip"
                        x: 145; width: parent.width - x - 6; height: parent.height
                        clip: true
                        contentWidth: Math.max(row.full + Math.max(60, row.after) + row.room, kept)
                        // a lane that gets shorter at a drop stays under the hand (#311), until it is scrolled back or zoomed
                        property real kept: 0
                        onMovementStarted: opening.stop()
                        function less() { if (kept) kept = Math.min(kept, contentX + width) }
                        onContentXChanged: if (kept) Qt.callLater(less) // after the change: a shorter lane moves it, and its width goes by this (#974)
                        flickableDirection: Flickable.HorizontalFlick
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.horizontal: ScrollBar { height: 6; policy: strip.contentWidth > strip.width ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
                        WheelHandler { acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad; acceptedModifiers: Qt.ControlModifier; onWheel: e => t.zoom(Math.pow(1.25, e.angleDelta.y / 120), strip, point.position.x) }
                        WheelHandler { acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad; acceptedModifiers: Qt.ShiftModifier; onWheel: e => t.size(t.tall + e.angleDelta.y / 120 * 14) }
                        LaneHead {
                            objectName: row.objectName + "-empty"
                            width: Math.max(strip.width, strip.contentWidth); height: strip.height
                            view: t; lane: row; column: col; songs: strip
                            onTapped: { t.player.open = row.s.addr; t.sel = null; t.forceActiveFocus() }
                            onPlaced: (ch, at) => GameTypes.placeLane(row.s.addr, ch, at)
                            onThrown: t.thrown(row.s.addr)
                        }
                        Txt { id: hint; visible: !row.s.mixes.length && !row.aimed; x: 14; height: strip.height; px: 14; color: Rink.mute; text: qsTr("Drag a song here") }
                        Repeater {
                            model: Rows { of: row.s.mixes.length }
                            Item {
                                id: mix
                                required property int index
                                readonly property var m: row.s.mixes[index] || ({ st: "w", name: "", songs: [] })
                                readonly property var g: row.geo[index] || ({ x: 0, w: 40, sec: 0, songs: [] })
                                readonly property bool playing: m.st === "p"
                                readonly property bool lit: playing || m.st === "n"
                                readonly property bool inHand: !!t.held && t.held.kind === "mix" && t.held.addr === row.s.addr && t.held.mix === index
                                readonly property var self: ({ kind: "mix", addr: row.s.addr, mix: index, alone: m.songs.length === 1, songs: m.songs, name: m.name, span: g.sec })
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
                                    color: mix.lit ? row.tint : Rink.mix(row.tint, OvcpLook.bg, .3)
                                    readonly property color ink: mix.lit ? Rink.accInk : Rink.strong
                                    Dots { id: dots; x: 10; anchors.verticalCenter: parent.verticalCenter; ink: bar.ink }
                                    // the name stays in sight while a long mix is scrolled past
                                    SourceMark { id: badge; objectName: "tl-spotify"; visible: mix.m.songs.some(s => s.spotify || s.venue || s.away) && bar.width > 60; badge: true; spotify: mix.m.songs.some(s => s.spotify); venue: mix.m.songs.some(s => s.venue); away: mix.m.songs.some(s => s.away); size: 14; x: Math.max(26, Math.min(bar.width - 200, strip.contentX - mix.x + 10)); anchors.verticalCenter: parent.verticalCenter }
                                    Txt { x: badge.x + (badge.visible ? badge.width + 6 : 0); width: Math.max(0, (apart.visible ? apart.x : lasts.x) - x - 8); height: parent.height; px: 13; font.weight: Font.Bold; color: bar.ink
                                          text: (mix.playing ? (row.s.paused ? qsTr("PAUSED") : qsTr("PLAYING")) + "  " : "") + mix.m.name }
                                    Grab { objectName: mix.objectName + "-bar"; anchors.fill: parent; movable: !mix.playing; what: mix.self
                                           onTapped: { t.pick(row.s.addr, mix.m.songs[0].place, "mix"); if (!mix.playing) { t.put(mix.m.songs[0].place, mix.m.songs[0].start); OvcpViews.makeMixNext(row.s.addr, mix.index) } } }
                                    Rectangle { visible: row.chosen && !!t.cur && t.sel.kind === "mix" && t.cur.mix === mix.index; anchors.fill: parent; radius: 8; color: "transparent"; border.width: 2; border.color: Rink.strong }
                                    Txt { id: apart; objectName: mix.objectName + "-unmix"; visible: !mix.playing && mix.m.songs.length > 1 && bar.width > 260
                                          anchors.right: lasts.left; anchors.rightMargin: 12; height: parent.height; text: qsTr("Unmix"); px: 12; font.weight: Font.DemiBold; color: bar.ink; opacity: ap.containsMouse ? 1 : .7
                                          font.underline: ap.containsMouse
                                          Hit { id: ap; onClicked: OvcpViews.unmix(row.s.addr, mix.index) } }
                                    Txt { id: lasts; anchors.right: parent.right; anchors.rightMargin: 10; height: parent.height; visible: bar.width > 100; text: Util.fmt(mix.g.sec); num: true; px: 12; color: bar.ink }
                                }
                                Repeater {
                                    model: Rows { of: t.inner >= 20 ? mix.m.songs.length : 0 }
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
                                            : ({ kind: "join", addr: row.s.addr, mix: mix.index, place: o.place, songs: [o], ends: o.join === "cut" || (o.spotify && mix.m.songs[index - 1].spotify), name: o.join === "mix" ? qsTr("Crossfade") : o.join === "delay" ? qsTr("Delay") : qsTr("Cut"), span: 0 })
                                        readonly property real fade: p !== o && p.fade !== undefined ? p.fade : o.fade
                                        objectName: "tl-" + row.s.addr + "-song-" + o.place
                                        property string text: o.name + " " + Util.fmt1(p.start) + "–" + Util.fmt1(p.end)
                                        x: g.x; width: g.w; y: 30; height: mix.height - 30
                                        opacity: t.held && t.held.kind === "song" && t.held.addr === row.s.addr && t.held.place === o.place ? .35 : 1
                                        Rectangle { anchors.fill: parent; radius: 6; color: row.tint; opacity: mix.playing ? .28 : .14 }
                                        Rectangle { anchors.fill: parent; radius: 6; color: "transparent"; border.width: piece.picked ? 2 : 1; border.color: piece.picked ? Rink.strong : Rink.mix(row.tint, OvcpLook.bg, .45) }
                                        // only what is in sight is drawn
                                        Wave {
                                            objectName: piece.objectName + "-wave"
                                            readonly property real x0: Math.max(0, Math.floor((strip.contentX - mix.x - piece.x) / 300) * 300)
                                            // under the names where there is no room below them
                                            readonly property bool low: parent.height < 96
                                            x: x0; y: low ? 3 : 40; height: parent.height - y - 4; opacity: low ? .55 : 1
                                            width: mix.x + piece.x > strip.contentX + strip.width + 300 ? 0 : Math.max(0, Math.min(piece.width - x0, strip.width + 600))
                                            tint: Rink.mix(row.tint, OvcpLook.bg, .8)
                                            from: piece.p.start + x0 / t.scale; to: from + width / t.scale
                                            song: piece.o.clip
                                            // as loud as it is heard
                                            gain: Math.pow(10, (OvcpViews.gains[song] || 0) / 20); levels: OvcpViews.levels[song] || []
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
                                                   if (t.cutting && !mix.playing) { t.player.open = row.s.addr; t.sel = null; t.forceActiveFocus(); OvcpViews.cutSong(row.s.addr, piece.o.place, piece.o.start, s, piece.o.end); t.player.line = { addr: row.s.addr, place: piece.o.place + 1, sec: s }; return }
                                                   t.pick(row.s.addr, piece.o.place, "song")
                                                   if (!mix.playing) t.put(piece.o.place, s)
                                                   // the song that plays goes on from there (#239); never a play of its own
                                                   else if (!t.cutting && piece.o.st === "p" && !row.s.preview && OvcpViews.playhead(row.s.addr, piece.o.clip) >= 0) { opening.stop(); OvcpViews.playFrom(row.s.addr, piece.o.clip, s) }
                                               }
                                               // where the scissors would cut
                                               Rectangle { visible: t.cutting && !mix.playing && body.containsMouse; x: (body.sec - piece.o.start) * t.scale; width: body.onLine ? 2 : 1; height: parent.height; color: body.onLine ? Rink.acc : Rink.strong
                                                           Txt { x: 5; y: parent.height - 20; text: Util.fmt1(body.sec); px: 11; num: true; font.weight: Font.Bold; color: Rink.strong; style: Text.Outline; styleColor: OvcpLook.bg } }
                                               what: ({ kind: "song", addr: row.s.addr, mix: mix.index, alone: mix.m.songs.length === 1, place: piece.o.place, songs: [piece.o], name: piece.o.name, span: piece.o.end - piece.o.start }) }
                                        // the names stay in sight while a long song is scrolled past
                                        Item {
                                            readonly property real from: 12 + (piece.o.join === "mix" ? Math.min(piece.o.joinSec * t.scale, piece.width / 2) : 0)
                                            x: Math.max(from, Math.min(piece.width - width - 10, strip.contentX - mix.x - piece.x + 8))
                                            y: 5; height: 32; width: Math.min(piece.width - from - 10, 220)
                                            visible: width > 36 && t.inner >= 36
                                            Rectangle { visible: t.inner < 96; anchors.fill: parent; anchors.margins: -2; radius: 6; color: Qt.alpha(OvcpLook.bg, .6) }
                                            OvcpCover { id: face; visible: AppSettings.covers; song: piece.o.clip; side: 32; radius: 5 }
                                            SourceMark { id: mark; visible: piece.o.spotify || !!piece.o.venue || !!piece.o.away; spotify: piece.o.spotify; venue: !!piece.o.venue; away: !!piece.o.away; size: 13; y: 2; anchors.left: face.visible ? face.right : parent.left; anchors.leftMargin: 8 }
                                            Txt { objectName: piece.objectName + "-name"; anchors.left: mark.visible ? mark.right : mark.left; anchors.leftMargin: mark.visible ? 5 : 0; anchors.right: parent.right; text: piece.o.name; px: 13; font.weight: Font.DemiBold; color: piece.o.missing || !!piece.o.check ? Rink.warn : Rink.strong }
                                            Txt { anchors.left: face.visible ? face.right : parent.left; anchors.leftMargin: 8; anchors.right: parent.right; y: 17; px: 11; num: true; color: Rink.mute
                                                  text: piece.o.missing ? qsTr("missing") : piece.o.check ? qsTr("check the points") : Util.fmt(piece.p.start) + " – " + Util.fmt(piece.p.end) }
                                        }
                                        // where it plays now
                                        Rectangle {
                                            readonly property real at: (OvcpGame.tick, piece.o.st === "p" && !row.s.preview ? OvcpViews.playhead(row.s.addr, piece.o.clip) : -1)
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
                                                    const by = (mapToItem(t, m.x, 0).x - x0) / t.scale, o = piece.o, span = o.length > 0 ? o.length : o.end + 600
                                                    const raw = side.atStart ? Math.max(0, Math.min(o.end - .5, o.start + by)) : Math.max(o.start + .5, Math.min(span, o.end + by))
                                                    const sec = t.snap(row.s.addr, o.place, raw)
                                                    t.edge = { addr: row.s.addr, place: o.place, left: side.atStart, start: side.atStart ? sec : o.start, end: side.atStart ? o.end : sec }
                                                    t.snapped = sec !== raw
                                                }
                                                onReleased: { const e = t.edge; if (e) { OvcpViews.setPart(e.addr, e.place, e.start, e.end); hold.restart() } }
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
                                                    if (o.join === "delay") {
                                                        t.edge = { addr: row.s.addr, place: o.place, start: o.start, end: o.end, left: false, join: Math.max(.1, Math.min(30, o.joinSec + dx / t.scale)) }
                                                        return
                                                    }
                                                    // both sides of the cut go with the hand; a crossfade begins on the line, in the song before
                                                    const was = mix.m.songs[piece.index - 1], begins = c => c.end - c.sec
                                                    let c = OvcpViews.crossingBy(row.s.addr, o.place, dx / t.scale)
                                                    const line = t.onLine(row.s.addr, was.place, begins(c)) ? OvcpViews.crossingBy(row.s.addr, o.place, t.at.sec - (was.end - o.joinSec)) : null
                                                    t.snapped = !!line && Math.abs(begins(line) - t.at.sec) < .003
                                                    if (t.snapped) c = line
                                                    t.edge = { addr: row.s.addr, place: o.place, start: c.start, end: o.end, left: false, join: c.sec, prev: { place: was.place, start: was.start, end: c.end } }
                                                }
                                                onReleased: { const e = t.edge; if (e) { OvcpViews.setJoin(e.addr, e.place, piece.o.join, e.join); hold.restart() } }
                                                onCanceled: t.edge = null
                                            }
                                        }
                                        // the fade-out's handle
                                        Rectangle {
                                            visible: piece.last && !mix.playing
                                            x: parent.width - piece.fade * t.scale - 7; y: -5; z: 5; width: 14; height: 14; radius: 7
                                            color: Rink.acc; border.width: 2; border.color: OvcpLook.bg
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
                                                onReleased: { const e = t.edge; if (e) { OvcpViews.setFade(e.addr, e.place, e.fade); hold.restart() } t.pick(row.s.addr, piece.o.place, "end") }
                                                onCanceled: t.edge = null
                                            }
                                        }
                                        // the transition alone, in the headphones (#90)
                                        OvcpEar {
                                            objectName: piece.objectName + "-join-ear"
                                            anchors.left: joint.right; anchors.leftMargin: 6; anchors.verticalCenter: joint.verticalCenter; z: 8
                                            shown: joint.visible && piece.joinPicked && (row.s, OvcpGame.canHearJoin(row.s.addr, piece.o.place))
                                            onClicked: OvcpGame.hearJoin(row.s.addr, piece.o.place)
                                        }
                                        Pill {
                                            id: joint
                                            objectName: piece.objectName + "-join"
                                            readonly property real before: piece.index > 0 && mix.g.songs[piece.index - 1] ? mix.g.songs[piece.index - 1].w : 0
                                            visible: piece.index > 0
                                            // without room for its words it is a sign, as wide as fits between the next ones: chosen at every zoom (#316)
                                            room: t.inner >= 60 && piece.width > 90 && before > 60 ? 0 : Math.max(12, Math.min(26, piece.width - 2, before - 2))
                                            icon: piece.o.join === "mix" ? t.mixIcon : piece.o.join === "delay" ? t.delayIcon : t.cutIcon
                                            x: (piece.o.join === "mix" ? Math.min(piece.width, piece.joinSec * t.scale) / 2 : piece.o.join === "delay" ? -piece.joinSec * t.scale / 2 : 0) - width / 2
                                            anchors.bottom: parent.bottom; anchors.bottomMargin: t.inner >= 60 ? 6 : 1; z: on ? 9 : 7
                                            text: piece.o.join === "mix" ? qsTr("Crossfade %1").arg(t.sec(piece.joinSec)) : piece.o.join === "delay" ? qsTr("Delay %1").arg(t.sec(piece.joinSec)) : qsTr("Cut")
                                            on: piece.joinPicked
                                            tip: piece.index > 0 && !mix.playing ? t.deletes(piece.o, mix.m.songs[piece.index - 1]) : ""
                                            note: piece.index > 0 && piece.o.join === "mix" && !mix.playing ? OvcpViews.crossing(row.s.addr, piece.o.place, piece.o.joinSec).note || "" : ""
                                            what: piece.joinHeld
                                            sized: piece.o.join !== "cut" && !mix.playing
                                            onBy: d => OvcpViews.setJoin(row.s.addr, piece.o.place, piece.o.join, Math.max(.1, piece.o.joinSec + d))
                                            onClicked: t.pick(row.s.addr, piece.o.place, "join")
                                        }
                                        Pill {
                                            objectName: piece.objectName + "-fadeout"
                                            visible: piece.last && piece.width > 110 && t.inner >= 60
                                            anchors.right: parent.right; anchors.rightMargin: 12; anchors.bottom: parent.bottom; anchors.bottomMargin: 6; z: 7
                                            text: piece.fade > 0 ? qsTr("Fade-out %1").arg(t.sec(piece.fade)) : qsTr("Plays out")
                                            on: !!t.cur && row.chosen && t.sel.kind === "end" && t.sel.place === piece.o.place
                                            tip: piece.fade > .2 && !mix.playing ? qsTr("Delete: the shortest fade-out") : ""
                                            sized: piece.fade > 0 && !mix.playing
                                            onBy: d => OvcpViews.setFade(row.s.addr, piece.o.place, piece.fade + d)
                                            onClicked: t.pick(row.s.addr, piece.o.place, "end")
                                        }
                                    }
                                }
                                // the line: what Space plays, dragged by its head
                                Rectangle {
                                    objectName: "tl-" + row.s.addr + "-head"
                                    readonly property var f: row.chosen && (!t.live || t.player.wound) && t.at ? t.find(row.s.addr, t.at.place) : null
                                    readonly property real sec: f ? t.at.sec : 0
                                    readonly property bool snapped: visible && t.snapped
                                    visible: !!f && f.mix === mix.index
                                    x: visible && mix.g.songs[f.i] ? mix.g.songs[f.i].x + (t.at.sec - f.song.start) * t.scale - (snapped ? 1.5 : 1) : 0
                                    y: -4; z: 30; width: snapped ? 3 : 2; height: parent.height + 6; color: snapped ? Rink.acc : Rink.strong
                                    Rectangle { x: -5; y: -2; width: 12; height: 12; radius: 3; color: parent.color; border.width: 1; border.color: OvcpLook.bg }
                                    MouseArea {
                                        x: -10; y: -6; width: 22; height: 22; preventStealing: true; cursorShape: Qt.SizeHorCursor
                                        onPositionChanged: m => {
                                            if (!pressed) return
                                            const x = mapToItem(mix, m.x, 0).x, gs = mix.g.songs
                                            let i = gs.length - 1
                                            while (i > 0 && gs[i].x > x) --i
                                            const o = mix.m.songs[i]
                                            t.player.line = { addr: row.s.addr, place: o.place, sec: Math.max(o.start, Math.min(o.end, o.start + (x - gs[i].x) / t.scale)) }
                                            if (t.going) OvcpViews.stopPreview(row.s.addr)
                                        }
                                    }
                                }
                                // between two presses: it plays on by itself, or waits for one (#266)
                                Item {
                                    id: between
                                    visible: mix.index < row.s.mixes.length - 1; x: parent.width; width: t.gap; height: parent.height; opacity: row.room ? 0 : 1
                                    objectName: row.objectName + "-gap-" + mix.index
                                    property string text: row.s.goesOn ? qsTr("Plays on by itself") : qsTr("Waits for the next press")
                                    JoinMark { id: meets; objectName: parent.objectName + "-meets"; anchors.centerIn: parent; into: row.s.mixes[mix.index + 1] || ({}) }
                                    OvcpIcon { visible: !meets.visible; anchors.centerIn: parent; size: 20; name: row.s.goesOn ? "goeson" : "press"; color: row.s.goesOn ? Rink.acc : Rink.mute }
                                    HoverHandler { id: gapOver }
                                    ToolTip {
                                        visible: gapOver.hovered && !meets.visible; delay: 300; x: 0; y: between.height / 2 + 14; padding: 8
                                        contentItem: Txt { text: between.text; px: 13; color: Rink.strong }
                                        background: Rectangle { radius: 8; color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line }
                                    }
                                }
                            }
                        }
                        // where it lands: itself, faint, or a line inside a mix
                        Rectangle {
                            id: ghost
                            objectName: "tl-" + row.s.addr + "-ghost"
                            visible: row.aimed && !!t.held && t.held.kind !== "tool" && !t.target.joined
                            readonly property real span: t.held ? t.held.span : 0
                            x: row.aimed ? t.target.x : 0; y: 8; height: row.height - 18
                            width: Math.max(60, Math.min(420, span * t.scale))
                            radius: 8; color: Rink.mix(row.tint, OvcpLook.bg, .3); opacity: .7
                            border.width: 2; border.color: row.tint
                            Txt { x: 10; width: parent.width - 16; height: Math.min(28, parent.height); text: t.held ? t.held.name : ""; px: 13; font.weight: Font.DemiBold; color: Rink.strong }
                        }
                        // what a crossfade or a delay will take
                        Rectangle {
                            objectName: "tl-" + row.s.addr + "-band"
                            visible: row.aimed && !!t.held && t.held.kind === "tool"
                            readonly property bool mix: visible && t.held.tool === "mix"
                            width: visible ? (t.target.span || 0) * t.scale : 0; height: parent.height - 48; y: 38; z: 8
                            x: visible ? t.target.x + (t.target.from || 0) * t.scale : 0
                            radius: 6; color: Qt.alpha(Rink.strong, .2); border.width: 2; border.color: Rink.strong
                            Curve { visible: parent.mix && width > 4; cross: true; anchors.fill: parent }
                            // why it is not in the middle of the cut
                            Rectangle {
                                visible: why.text !== ""
                                x: Math.max(strip.contentX + 4 - parent.x, Math.min(strip.contentX + strip.width - 4 - parent.x - width, (parent.width - width) / 2)); y: 6
                                width: why.implicitWidth + 16; height: 24; radius: 7; color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line
                                Txt { id: why; objectName: "tl-" + row.s.addr + "-why"; anchors.centerIn: parent; text: row.aimed && t.target.note || ""; px: 12; color: Rink.strong }
                            }
                        }
                        Rectangle { objectName: "tl-" + row.s.addr + "-line"; visible: row.aimed && !ghost.visible; x: row.aimed ? t.target.x - 2 : 0; y: 6; width: 4; height: parent.height - 12; radius: 2; color: Rink.strong; z: 9 }
                    }
                    // where it goes over to, after its last song; in sight at the strip's edge when that is not (#330)
                    LaneThen {
                        id: hands
                        objectName: row.objectName + "-then"
                        readonly property real end: (row.s.mixes.length ? row.full : hint.x + hint.implicitWidth) + 14 - strip.contentX
                        readonly property real last: strip.width - width - 8
                        then: row.s.then || ({}); opens: true; floats: end > last
                        visible: text !== "" && !row.aimed && end > 0
                        height: Math.min(28, row.height - 8)
                        x: strip.x + Math.min(end, last); anchors.verticalCenter: parent.verticalCenter
                        onClicked: t.handed(row.s.addr, hands)
                    }
                }
            }
        }
    }
    // an edge stays where it was let go until the server has answered
    Timer { id: hold; interval: 500; onTriggered: t.edge = null }
    Connections { target: OvcpViews; function onLanesChanged() { if (hold.running) { hold.stop(); t.edge = null } } }

    OvcpBin {
        id: bin
        objectName: "tl-bin"
        anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; anchors.bottomMargin: -t.under
        up: (!!t.held && !!t.held.addr && !t.landing) || !!t.lifted
        over: t.binned
        lane: t.lifted ? t.lifted.s : null
        readonly property var h: t.held || ({ kind: "", songs: [], ends: false })
        text: h.kind !== "join" ? qsTr("Take it off the lane") : qsTr("Take the transition away")
        note: h.kind !== "join" ? (h.songs.length > 1 ? qsTr("The songs stay in Media") : qsTr("The song stays in Media")) : h.ends ? qsTr("Each song gets a press of its own") : qsTr("The songs meet with a clean cut")
    }

    // what the hand holds
    Rectangle {
        objectName: "tl-held"
        rotation: t.binned ? -6 : 0
        visible: (!!t.held && t.held.kind !== "new" && !t.landing) || (!!t.lifted && t.binned)
        x: t.hand.x + 8; y: t.hand.y + 12; z: 100; radius: 9
        readonly property var songs: t.held && (t.held.kind === "mix" || t.held.kind === "song") && AppSettings.covers ? t.held.songs : []
        width: songs.length ? pile.width + 12 : what.implicitWidth + 28; height: songs.length ? 68 : 34
        color: OvcpLook.bg; opacity: .94; border.width: 2; border.color: Rink.acc
        // the covers tell what it is (#316), the first in front
        Item {
            id: pile
            objectName: "tl-held-covers"
            visible: parent.songs.length > 0
            x: 6; y: 6; width: 56 + 24 * (Math.min(6, parent.songs.length) - 1); height: 56
            Repeater { model: Math.min(6, pile.parent.songs.length); OvcpCover { required property int index; x: 24 * index; z: -index; song: pile.parent.songs[index] ? pile.parent.songs[index].clip : ""; side: 56; radius: 7 } }
        }
        Txt { id: what; objectName: "tl-held-name"; visible: !pile.visible; x: 14; height: parent.height; text: t.held ? t.held.name : t.lifted ? t.lifted.s.name : ""; px: 14; font.weight: Font.DemiBold; color: Rink.strong }
    }
}
