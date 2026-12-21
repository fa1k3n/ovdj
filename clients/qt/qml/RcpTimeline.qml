import QtQuick
import QtQuick.Controls.Basic
import RinkDJ.Core

// Planning's timeline (#98): every lane shows its mixes by the second, with their sound, all at one scale and one height,
// as an editor's tracks. A mix is dragged by the bar above it, one song by its body, and a transition from the tools onto
// the place between two songs, which makes them one mix. Edges and the round handle of a fade-out are dragged. What is
// clicked is set in the panel below. A song is known by its place in the lane's plan, 1 the first. Times in seconds.
Item {
    id: t
    objectName: "timeline"
    readonly property var pads: RcpViews.lanes.filter(l => !l.pad)
    property string open: ""
    readonly property var lane: pads.find(l => l.addr === open) || pads[0] || null
    readonly property string opened: lane ? lane.addr : ""
    property real inset: 0 // the tools begin here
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

    // ---- what is selected: {addr, place, kind}, kind "song", "join" (how the song follows the one before) or "end"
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
    function pick(addr, place, kind) { open = addr; sel = { addr: addr, place: place, kind: kind }; forceActiveFocus() }
    function sec(s) { return s < 0.05 ? "0 s" : (Math.round(s * 10) / 10) + " s" }

    // ---- where everything is
    // an edge or a fade in the hand: {addr, place, start, end, fade, left}
    property var edge: null
    // a new press begins with nothing left of the last one
    function fresh() { hold.stop(); edge = null }
    function part(addr, s) { return edge && edge.addr === addr && edge.place === s.place ? edge : s }
    // the songs of a mix: [{x, w}] in px, and how long it all is
    function layout(addr, songs) {
        let at = 0, off = 0
        const out = []
        for (let i = 0; i < songs.length; ++i) {
            const s = songs[i], p = part(addr, s), d = p.end - p.start
            if (i && s.join === "mix") at -= Math.min(s.joinSec, d, out[i - 1].d)
            else if (i && s.join === "delay") at += s.joinSec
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
    onEdgeChanged: if (edge) touched = true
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
    onOpenedChanged: sel = null
    Component.onCompleted: Qt.callLater(fit)

    // ---- the hand: {kind: "mix"|"song"|"new"|"tool", addr, mix, place, alone, clip, tool, sec, songs, name, long}
    property var held: null
    property point hand
    // where it lands: {addr, before, place, joined, x}: before mix `before`, or as the song `place`, into a mix
    property var target: null
    property bool landing: false
    Timer { id: landed; interval: 600; onTriggered: t.letGo() }
    // let go only when what the hand holds is not there now
    Connections {
        target: RcpViews
        function onLanesChanged() {
            const h = t.held
            if (!h || t.landing) return t.letGo()
            const l = h.addr ? t.pads.find(x => x.addr === h.addr) : null, m = l ? l.mixes[h.mix] : null
            if (h.addr && (!m || m.st === "p" || (h.kind === "song" ? !m.songs.some(s => s.place === h.place && s.name === h.name) : m.name !== h.name))) t.letGo()
        }
    }
    function letGo() { target = null; held = null; landing = false; landed.stop() }
    function aim(p) {
        hand = p
        target = null
        for (let i = 0; i < lanes.count; ++i) {
            const l = lanes.itemAt(i)
            if (l.contains(l.mapFromItem(t, p.x, p.y)) && rows.contains(rows.mapFromItem(t, p.x, p.y)))
                target = l.place(l.strip.contentItem.mapFromItem(t, p.x, p.y).x)
        }
    }
    function drop() {
        const h = held, g = target
        if (!h || !g)
            return letGo()
        if (h.addr === g.addr && !g.joined && (h.kind === "mix" || h.alone) && (g.before === h.mix || g.before === h.mix + 1))
            return letGo()
        landing = true
        landed.restart()
        if (h.kind === "tool") {
            RcpViews.setJoin(g.addr, g.place, h.tool, h.sec)
            pick(g.addr, g.place, "join")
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
    Keys.onEscapePressed: e => { e.accepted = !!held || !!sel; if (held) letGo(); else sel = null }
    Keys.onPressed: e => {
        if (e.key === Qt.Key_Z && e.modifiers === Qt.ShiftModifier) whole()
        else if (e.modifiers & Qt.ControlModifier && (e.key === Qt.Key_Plus || e.key === Qt.Key_Equal)) zoom(1.35)
        else if (e.modifiers & Qt.ControlModifier && e.key === Qt.Key_Minus) zoom(1 / 1.35)
        else return
        e.accepted = true
    }
    Keys.onDeletePressed: if (cur && sel.kind === "song" && cur.st !== "p") RcpViews.removeAlone(sel.addr, sel.place)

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
            if (!dragging && Math.hypot(m.x - from.x, m.y - from.y) > 8) { dragging = true; t.held = what }
            if (dragging && t.held) t.aim(mapToItem(t, m.x, m.y))
        }
        onReleased: { if (dragging) t.drop(); else if (containsMouse) tapped(); dragging = false }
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
        signal clicked()
        width: words.implicitWidth + 20; height: 24; radius: 12
        color: on ? Rink.acc : RcpLook.bg
        border.width: 1; border.color: on ? Rink.acc : Rink.mix(Rink.strong, Rink.panel, .5)
        Txt { id: words; anchors.centerIn: parent; text: pill.text; px: 12; font.weight: Font.Bold; color: pill.on ? Rink.accInk : Rink.strong }
        MouseArea { anchors.fill: parent; anchors.margins: -3; cursorShape: Qt.PointingHandCursor; onClicked: pill.clicked() }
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

    // ---- the tools
    Row {
        id: tools
        x: t.inset; z: 50; height: 40; spacing: 8
        Repeater {
            model: [{ tool: "cut", sec: 0, text: qsTr("Cut"), icon: "M4 6h5v12H4M20 6h-5v12h5M12 3v18" },
                    { tool: "mix", sec: 2, text: qsTr("Crossfade"), icon: "M4 6c8 0 8 12 16 12M4 18c8 0 8-12 16-12" },
                    { tool: "delay", sec: 1, text: qsTr("Delay"), icon: "M3 6h5v12H3zM16 6h5v12h-5zM12 6v2M12 11v2M12 16v2" }]
            Rectangle {
                id: chip
                required property var modelData
                objectName: "tl-tool-" + modelData.tool
                property string text: modelData.text
                width: 46; height: 38; radius: Rink.pillRadius(38)
                color: over.containsMouse ? Rink.line : "transparent"
                border.width: 1; border.color: Rink.mix(Rink.acc, Rink.panel, .5)
                RcpIcon { anchors.centerIn: parent; name: chip.modelData.icon; size: 20; stroke: 2; color: Rink.strong }
                Tip { objectName: chip.objectName + "-tip"; on: over.containsMouse && !t.held; text: qsTr("%1: drag it between two songs").arg(chip.modelData.text) }
                Grab { id: over; anchors.fill: parent
                       what: ({ kind: "tool", addr: "", tool: chip.modelData.tool, sec: chip.modelData.sec, songs: [], name: chip.modelData.text, long: 0 }) }
            }
        }
    }
    Row {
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
                width: 130; height: 38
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
        Item { width: 6; height: 1 }
        Btn {
            objectName: "tl-listen"
            readonly property bool going: !!t.lane && !!t.lane.preview
            readonly property var mix: !t.lane ? null : t.cur ? t.lane.mixes[t.cur.mix] : t.lane.mixes.find(m => m.st === "n") || t.lane.mixes[0] || null
            kind: going ? "red" : "acc"; icon: going ? "" : "play"
            text: going ? qsTr("Stop") : qsTr("Listen to the mix")
            enabled: going || (!!mix && mix.st !== "p" && !mix.missing)
            onClicked: going ? RcpViews.stopPreview(t.opened) : RcpViews.listen(t.opened, mix.songs[0].place, -1)
        }
    }

    // ---- the lanes
    Flickable {
        id: rows
        anchors.top: tools.bottom; anchors.topMargin: 10; anchors.bottom: panel.top; anchors.bottomMargin: 10
        width: parent.width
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
                    MouseArea { width: 134; height: parent.height; cursorShape: Qt.PointingHandCursor; onClicked: t.open = row.s.addr }
                    Rectangle { x: 1; y: 10; width: 4; height: parent.height - 2 * y; radius: 2; color: row.tint }
                    Column {
                        x: 16; width: 112; anchors.verticalCenter: parent.verticalCenter; spacing: 1
                        Txt { width: parent.width; text: row.s.name; px: t.tall >= 78 ? 17 : 14; font.weight: Font.Bold; color: Rink.strong }
                        Txt { visible: t.tall >= 78; width: parent.width; px: 12; color: Rink.mute; wrapMode: Text.Wrap; maximumLineCount: 2
                              text: row.s.auto ? qsTr("Runs by itself") : row.s.mixes.length ? "" : qsTr("Empty") }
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
                        MouseArea { width: strip.contentWidth; height: strip.height; onClicked: { t.open = row.s.addr; t.sel = null } }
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
                                           onTapped: { t.open = row.s.addr; RcpViews.makeMixNext(row.s.addr, mix.index) } }
                                    Txt { id: apart; objectName: mix.objectName + "-unmix"; visible: !mix.playing && mix.m.songs.length > 1 && bar.width > 260
                                          anchors.right: lasts.left; anchors.rightMargin: 12; height: parent.height; text: qsTr("Unmix"); px: 12; font.weight: Font.DemiBold; color: bar.ink; opacity: ap.containsMouse ? 1 : .7
                                          font.underline: ap.containsMouse
                                          MouseArea { id: ap; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: RcpViews.unmix(row.s.addr, mix.index) } }
                                    Txt { id: lasts; anchors.right: off.visible ? off.left : parent.right; anchors.rightMargin: off.visible ? 4 : 10; height: parent.height; visible: bar.width > 100; text: Util.fmt(mix.g.sec); num: true; px: 12; color: bar.ink }
                                    Txt { id: off; objectName: mix.objectName + "-remove"; visible: !mix.playing && bar.width > 50; width: 24; height: parent.height; anchors.right: parent.right; horizontalAlignment: Text.AlignHCenter
                                          text: "✕"; px: 12; color: bar.ink; opacity: of.containsMouse ? 1 : .6
                                          MouseArea { id: of; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: RcpViews.removeMix(row.s.addr, mix.index) } }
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
                                        Grab { anchors.fill: parent; movable: !mix.playing; onTapped: t.pick(row.s.addr, piece.o.place, "song")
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
                                            readonly property real at: (RcpGame.tick, piece.o.st === "p" || row.s.preview === piece.o.clip ? RcpViews.playhead(row.s.addr, piece.o.clip) : -1)
                                            visible: at >= piece.o.start && at <= piece.o.end
                                            x: (at - piece.o.start) * t.scale; width: 2; height: parent.height; color: Rink.strong; z: 6
                                        }
                                        Curve { visible: piece.o.join === "mix" && width > 4; cross: true; width: Math.min(piece.width, piece.o.joinSec * t.scale); height: parent.height; opacity: .8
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
                                                    t.edge = { addr: row.s.addr, place: o.place, left: side.atStart,
                                                               start: side.atStart ? Math.max(0, Math.min(o.end - .5, o.start + by)) : o.start,
                                                               end: side.atStart ? o.end : Math.max(o.start + .5, Math.min(long, o.end + by)) }
                                                }
                                                onReleased: { const e = t.edge; if (e) { RcpViews.setPart(e.addr, e.place, e.start, e.end); hold.restart() } }
                                                onCanceled: t.edge = null
                                            }
                                        }
                                        Side { atStart: true }
                                        Side { atStart: false }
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
                                                    if (pressed && (t.edge || Math.abs(mapToItem(t, m.x, 0).x - x0) >= 3)) t.edge = { addr: row.s.addr, place: piece.o.place, start: piece.o.start, end: piece.o.end, left: false,
                                                                            fade: Math.max(.2, Math.min(piece.o.end - piece.o.start, was - (mapToItem(t, m.x, 0).x - x0) / t.scale)) }
                                                }
                                                onReleased: { const e = t.edge; if (e) { RcpViews.setFade(e.addr, e.place, e.fade); hold.restart() } t.pick(row.s.addr, piece.o.place, "end") }
                                                onCanceled: t.edge = null
                                            }
                                        }
                                        Pill {
                                            objectName: piece.objectName + "-join"
                                            visible: piece.index > 0 && t.inner >= 60 && piece.width > 90 && mix.g.songs[piece.index - 1].w > 60 // else they lie on each other
                                            x: (piece.o.join === "mix" ? Math.min(piece.width, piece.o.joinSec * t.scale) / 2 : piece.o.join === "delay" ? -piece.o.joinSec * t.scale / 2 : 0) - width / 2
                                            anchors.bottom: parent.bottom; anchors.bottomMargin: 6; z: 7
                                            text: piece.o.join === "mix" ? qsTr("Crossfade %1").arg(t.sec(piece.o.joinSec)) : piece.o.join === "delay" ? qsTr("Delay %1").arg(t.sec(piece.o.joinSec)) : qsTr("Cut")
                                            on: !!t.cur && row.chosen && t.sel.kind === "join" && t.sel.place === piece.o.place
                                            onClicked: t.pick(row.s.addr, piece.o.place, "join")
                                        }
                                        Pill {
                                            objectName: piece.objectName + "-fadeout"
                                            visible: piece.last && piece.width > 110 && t.inner >= 60
                                            anchors.right: parent.right; anchors.rightMargin: 12; anchors.bottom: parent.bottom; anchors.bottomMargin: 6; z: 7
                                            text: piece.fade > 0 ? qsTr("Fade-out %1").arg(t.sec(piece.fade)) : qsTr("Plays out")
                                            on: !!t.cur && row.chosen && t.sel.kind === "end" && t.sel.place === piece.o.place
                                            onClicked: t.pick(row.s.addr, piece.o.place, "end")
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

    // ---- what is selected, set exactly
    component Step: Row {
        id: step
        property string label
        property string value
        property string name
        property bool can: true
        signal by(real sec)
        spacing: 6
        Txt { height: 34; text: step.label; px: 13; color: Rink.mute; rightPadding: 4 }
        Btn { objectName: step.name + "-less"; width: 34; height: 34; text: "−"; enabled: step.can; onClicked: step.by(-.1) }
        Txt { objectName: step.name; height: 34; width: Math.max(52, implicitWidth); horizontalAlignment: Text.AlignHCenter; text: step.value; num: true; px: 15; font.weight: Font.Bold; color: Rink.strong }
        Btn { objectName: step.name + "-more"; width: 34; height: 34; text: "+"; enabled: step.can; onClicked: step.by(.1) }
    }
    Rectangle {
        id: panel
        objectName: "tl-panel"
        anchors.bottom: parent.bottom
        width: parent.width - 374; height: 176; radius: 12
        color: RcpLook.panel; border.width: 1; border.color: RcpLook.line
        readonly property var c: t.cur
        readonly property string kind: c ? t.sel.kind : ""
        readonly property bool can: !!c && c.st !== "p"
        readonly property color tint: t.lane ? Rink.lane(t.lane.color) : Rink.acc
        Txt { visible: !panel.c; anchors.fill: parent; anchors.margins: 20; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; maximumLineCount: 3; lineHeight: 1.2; px: 15; color: Rink.mute
              text: t.held && t.target && t.held.kind !== "tool" ? (t.target.joined ? qsTr("Drop it: into the mix.") : qsTr("Drop it: on its own.")) + " " + qsTr("Esc puts it back.")
                  : t.held && t.held.kind === "tool" ? qsTr("Drop it between two songs: they become one mix.")
                  : qsTr("Click a song, a transition or a fade-out to set it.\nDrop a transition between two songs to make them a mix.") }
        Item {
            visible: !!panel.c
            anchors.fill: parent; anchors.margins: 14
            Row { spacing: 10
                Txt { objectName: "tl-title"; px: 15; font.weight: Font.Bold; color: Rink.strong; text: panel.kind === "join" ? qsTr("Between the songs") : panel.kind === "end" ? qsTr("The end of the mix") : qsTr("The song") }
                Txt { px: 14; color: Rink.mute; text: !panel.c ? "" : panel.kind === "join" ? panel.c.before.name + " → " + panel.c.song.name : panel.c.song.name } }
            // the sound there: the song, its last seconds, or four seconds on each side
            Rectangle {
                id: view
                y: 26; width: parent.width; height: 50; radius: 8; color: RcpLook.bg; clip: true
                readonly property var o: panel.c ? panel.c.song : ({ clip: "", start: 0, end: 0, fade: 0 })
                readonly property var b: panel.c && panel.c.before ? panel.c.before : o
                readonly property bool two: panel.kind === "join"
                readonly property real span: two ? 4 : panel.kind === "end" ? Math.min(o.end - o.start, Math.max(7, o.fade + 3)) : o.end - o.start
                Wave { width: view.two ? view.width / 2 : view.width; height: parent.height; tint: panel.tint; song: view.two ? view.b.clip : view.o.clip
                       to: view.two ? view.b.end : view.o.end; from: to - view.span }
                Wave { visible: view.two; x: view.width / 2; width: view.width / 2; height: parent.height; tint: Rink.mix(panel.tint, Rink.strong, .6); song: view.o.clip; from: view.o.start; to: view.o.start + view.span }
                Rectangle { visible: view.two; x: view.width / 2 - 1; width: 2; height: parent.height; color: Rink.strong }
                Curve { visible: panel.kind === "end" && view.o.fade > 0; anchors.right: parent.right; height: parent.height; width: view.width * Math.min(1, view.o.fade / view.span); ink: Rink.acc }
            }
            Flow {
                y: 96; width: parent.width - play.width - 10; spacing: 14
                visible: panel.kind === "song"
                Step { name: "tl-start"; label: qsTr("Start"); can: panel.can; value: Util.fmt1(view.o.start); onBy: d => RcpViews.setPart(t.sel.addr, t.sel.place, view.o.start + d, view.o.end) }
                Step { name: "tl-end"; label: qsTr("End"); can: panel.can; value: Util.fmt1(view.o.end); onBy: d => RcpViews.setPart(t.sel.addr, t.sel.place, view.o.start, view.o.end + d) }
                Btn { objectName: "tl-out"; height: 34; text: qsTr("Take it off"); enabled: panel.can; onClicked: RcpViews.removeAlone(t.sel.addr, t.sel.place) }
            }
            Flow {
                y: 96; width: parent.width - play.width - 10; spacing: 14
                visible: panel.kind === "end"
                Step { name: "tl-fade"; label: qsTr("Fade-out"); can: panel.can; value: t.sec(view.o.fade); onBy: d => RcpViews.setFade(t.sel.addr, t.sel.place, view.o.fade + d) }
                Step { name: "tl-silent"; label: qsTr("Silent at"); can: panel.can; value: Util.fmt1(view.o.end); onBy: d => RcpViews.setPart(t.sel.addr, t.sel.place, view.o.start, view.o.end + d) }
            }
            Row {
                id: ways
                y: 82; spacing: 8
                visible: panel.kind === "join"
                // Spotify plays one song at a time
                readonly property bool streams: !!panel.c && !!panel.c.before && panel.c.before.spotify && panel.c.song.spotify
                Btn { objectName: "tl-join-cut"; height: 34; size: 13; text: qsTr("Cut"); kind: view.o.join === "cut" ? "acc" : ""; enabled: panel.can && !parent.streams; onClicked: RcpViews.setJoin(t.sel.addr, t.sel.place, "cut", 0) }
                Btn { objectName: "tl-join-mix"; height: 34; size: 13; text: qsTr("Crossfade"); kind: view.o.join === "mix" ? "acc" : ""; enabled: panel.can && !parent.streams; onClicked: RcpViews.setJoin(t.sel.addr, t.sel.place, "mix", 2) }
                Btn { objectName: "tl-join-delay"; height: 34; size: 13; text: qsTr("Delay"); kind: view.o.join === "delay" ? "acc" : ""; enabled: panel.can; onClicked: RcpViews.setJoin(t.sel.addr, t.sel.place, "delay", 1) }
                Btn { objectName: "tl-join-end"; height: 34; size: 13; text: qsTr("Split here"); enabled: panel.can; onClicked: RcpViews.setJoin(t.sel.addr, t.sel.place, "end", 0) }
                Step { visible: view.o.join !== "cut"; name: "tl-long"; label: ""; can: panel.can; value: t.sec(view.o.joinSec || 0); onBy: d => RcpViews.setJoin(t.sel.addr, t.sel.place, view.o.join, view.o.joinSec + d) }
            }
            Row {
                y: 120; spacing: 18
                visible: panel.kind === "join"
                Step { name: "tl-leaves"; label: qsTr("Leaves at"); can: panel.can; value: Util.fmt1(view.b.end); onBy: d => RcpViews.setPart(t.sel.addr, t.sel.place - 1, view.b.start, view.b.end + d) }
                Step { name: "tl-comes"; label: qsTr("Comes in at"); can: panel.can; value: Util.fmt1(view.o.start); onBy: d => RcpViews.setPart(t.sel.addr, t.sel.place, view.o.start + d, view.o.end) }
            }
            Btn {
                id: play
                objectName: "tl-listen-here"
                anchors.right: parent.right; anchors.bottom: parent.bottom
                readonly property bool going: !!t.lane && !!t.lane.preview
                kind: going ? "red" : "acc"; icon: going ? "" : "play"
                text: going ? qsTr("Stop") : panel.kind === "join" ? qsTr("Listen to it") : panel.kind === "end" ? qsTr("Listen to the end") : qsTr("Listen")
                enabled: going || (panel.can && !view.o.missing)
                onClicked: {
                    if (going) return RcpViews.stopPreview(t.opened)
                    if (panel.kind === "join") RcpViews.listen(t.sel.addr, t.sel.place - 1, Math.max(view.b.start, view.b.end - 3 - (view.o.join === "mix" ? view.o.joinSec : 0)))
                    else RcpViews.listen(t.sel.addr, t.sel.place, panel.kind === "end" ? Math.max(view.o.start, view.o.end - view.o.fade - 3) : -1)
                }
            }
        }
    }

    // what the hand holds
    Rectangle {
        objectName: "tl-held"
        visible: !!t.held && t.held.kind !== "new" && !t.landing
        x: t.hand.x + 8; y: t.hand.y + 12; z: 100; width: what.implicitWidth + 28; height: 34; radius: 9
        color: RcpLook.bg; opacity: .94; border.width: 2; border.color: Rink.acc
        Txt { id: what; x: 14; height: parent.height; text: t.held ? t.held.name : ""; px: 14; font.weight: Font.DemiBold; color: Rink.strong }
    }
}
