import QtQuick
import Ovdj.Core

// One song as an editor's track (#132): a ruler, its waveform with the part that plays between two yellow edges, its level
// as a line across, and under it the whole song with a box round what is seen. A drag that begins inside the part takes it
// out to a lane (#181); one from outside it moves the line, as a click does. What is dragged is told once, when it is let
// go. Times in seconds.
Item {
    id: w
    property string song
    property real length: 0
    property real start: 0
    property real end: 0          // 0: to the song's end
    property real db: 0
    property real at: -1          // the line
    property bool going: false    // the line moves
    property int tall: 100        // of the room, %
    property int under: 0         // below the overview, for the page
    property color tint: Rink.acc
    signal put(real sec)
    signal moveStart(real to)
    signal moveEnd(real to)
    signal stepStart(real by)
    signal stepEnd(real by)
    signal level(real db)
    property var levels: []       // the points between which it moves (#133), [[ms, dB], …], on top of it
    signal points(var all)
    // the part in the hand, at a point of this item
    signal carried(point p)
    signal dropped(point p)
    signal lost()

    // ---- what is seen
    readonly property int pad: 10
    readonly property real wide: Math.max(1, width - 2 * pad)
    readonly property real least: length > 0 ? wide / length : 1 // px a second: the whole song
    readonly property real most: Math.max(least, 150)
    property real zoomed: 0                                      // 0: the whole song, however wide the window
    readonly property real pps: zoomed > 0 ? Math.max(least, Math.min(most, zoomed)) : least
    readonly property real span: wide / pps
    property real begin: 0
    readonly property real from: Math.max(0, Math.min(length - span, begin))
    readonly property real zoomAt: most > least ? Math.log(pps / least) / Math.log(most / least) : 0
    property var before: null
    function xOf(s) { return pad + (s - from) * pps }
    function sOf(x) { return Math.max(0, Math.min(length, from + (x - pad) / pps)) }
    // what is at `x` stays there: without one the line when it is in sight, else the middle
    function zoomTo(p, x) {
        if (length <= 0) return
        if (x === undefined) { x = xOf(at); if (at < 0 || x < pad || x > width - pad) x = width / 2 }
        const s = from + (x - pad) / pps
        p = Math.max(least, Math.min(most, p))
        before = null
        zoomed = p < least * 1.001 ? 0 : p
        begin = s - (x - pad) / p
    }
    function zoom(by, x) { zoomTo(pps * by, x) }
    function slideTo(at) { zoomTo(least * Math.pow(most / least, at)) }
    // the whole song; asked again, back to where it was
    function whole() {
        if (before) { const b = before; before = null; zoomed = b.zoomed; begin = b.begin; return }
        if (zoomed <= 0) return
        const b = { zoomed: zoomed, begin: from }
        zoomed = 0; begin = 0
        before = b
    }
    function show(s) { if (s >= 0 && (s < from || s > from + span)) begin = s - span / 10 }
    onSongChanged: { cancel(); wait.stop(); moved = null; part = null; lev = null; hold.stop(); zoomed = 0; begin = 0; before = null }
    // while it plays the page is turned, unless someone looks elsewhere
    onAtChanged: if (going && !mode && at > from + span && at < from + span + 2) begin = at - span / 20

    // ---- what is in the hand: "take", "line", "level", "point", "start" or "end"
    property string mode: ""
    property var part: null       // {a, b}, until the server has answered
    property var lev: null
    property real spot: -1        // the line in the hand
    readonly property real line: spot >= 0 ? spot : at
    readonly property real a: part ? part.a : start
    readonly property real b: part ? part.b : end > 0 ? end : length
    readonly property real gainDb: lev !== null ? lev : db
    // the level's points: the server's, or what the hand made of them until it has answered
    property var moved: null
    readonly property string told: JSON.stringify(levels)
    readonly property var pts: moved || JSON.parse(told)
    readonly property int mostPoints: 32
    onToldChanged: if (mode !== "point" && moved && same(moved, levels)) { wait.stop(); moved = null }
    Timer { id: wait; interval: 1500; onTriggered: if (w.mode !== "point") w.moved = null }
    function same(a, b) { return a.length === b.length && a.every((p, i) => Math.round(p[0]) === Math.round(b[i][0]) && Math.abs(p[1] - b[i][1]) < .051) }
    function levelAt(s) { return Util.levelAt(pts, gainDb, s * 1000) }
    // the points as they are now, told to the server
    function tell(all) { moved = all; wait.restart(); points(all) }
    // What is dragged of the level is heard while it is dragged (#343): told every 50 ms when it is another, which the engine glides
    // to without a gap. `first` is what it was, for Esc.
    property var first: null
    property string said: ""
    function feel() {
        const now = mode === "point" ? JSON.stringify(moved) : mode === "level" ? JSON.stringify(lev) : ""
        if (!now || now === "null" || now === said) return
        said = now
        if (mode === "point") points(moved); else level(lev)
    }
    onModeChanged: if (mode === "point" || mode === "level") { said = ""; first = { mode: mode, song: song, points: JSON.parse(told), db: db } }
    Timer { interval: 50; repeat: true; triggeredOnStart: true; running: w.mode === "point" || w.mode === "level"; onTriggered: w.feel() }
    // point `i` to `s` seconds at `db` in all, between its neighbours
    function placed(i, s, db) {
        const all = pts.map(p => [p[0], p[1]])
        const lo = i ? all[i - 1][0] + 10 : 0, hi = i < all.length - 1 ? all[i + 1][0] - 10 : Math.floor(length * 1000)
        all[i] = [Math.round(Math.max(lo, Math.min(hi, s * 1000))), Math.round(Math.max(-30, Math.min(30, db - gainDb)) * 10) / 10]
        return all
    }
    function addPoint(s) {
        const ms = Math.round(s * 1000)
        if (pts.length >= mostPoints || pts.some(p => Math.abs(p[0] - ms) < 10)) return
        const all = pts.map(p => [p[0], p[1]])
        all.push([ms, Math.round((levelAt(s) - gainDb) * 10) / 10])
        all.sort((a, b) => a[0] - b[0])
        tell(all)
        const i = all.findIndex(p => p[0] === ms)
        Qt.callLater(() => { const d = dots.itemAt(i); if (d) d.forceActiveFocus() })
    }
    function dropPoint(i) { mode = ""; tell(pts.filter((p, k) => k !== i)) }
    property bool snapped: false
    readonly property real shortest: .5
    // a time within 8 px of the line, when it stands still, is the line's
    function snap(s) { snapped = !going && at >= 0 && Math.abs(s - at) * pps <= 8; return snapped ? at : s }
    function cancel() {
        const m = mode
        mode = ""; snapped = false
        if (m === "take") lost()
        if (m === "point") moved = null
        if (first && first.mode === m && first.song === song && said) { if (m === "point") points(first.points); else level(first.db) } // it was heard: back
        if (m) { part = null; lev = null; spot = -1 }
    }
    function kept() { mode = ""; snapped = false; hold.restart() }
    Timer { id: hold; interval: 600; onTriggered: { w.part = null; w.lev = null } }
    // the server has answered: its word is the same as what was let go
    function answered() {
        if (!hold.running || mode) return
        if (part && (Math.abs(part.a - start) > .002 || Math.abs(part.b - (end > 0 ? end : length)) > .06)) return
        if (lev !== null && Math.abs(lev - db) > .051) return
        hold.stop(); part = null; lev = null
    }
    onStartChanged: Qt.callLater(answered)
    onEndChanged: Qt.callLater(answered)
    onDbChanged: Qt.callLater(answered)
    // dragged past the end of what is seen: it goes on
    property real pulled: 0
    Timer {
        interval: 30; repeat: true
        running: (w.mode === "line" || w.mode === "start" || w.mode === "end") && w.pulled !== 0
        onTriggered: { w.begin = Math.max(0, Math.min(w.length - w.span, w.from + w.pulled * w.span / 60)); if (w.mode === "line") w.spot = w.sOf(ground.mouseX) }
    }
    function pull(x) { pulled = x < 0 ? -1 : x > width ? 1 : 0 }

    // ---- the ruler
    Item {
        id: ruler
        width: parent.width; height: 18; clip: true
        readonly property real every: [.5, 1, 2, 5, 10, 15, 30, 60, 120, 300, 600].find(s => s * w.pps >= 56) || 1200
        readonly property int first: Math.ceil(w.from / every - .001)
        Repeater {
            model: w.length > 0 ? Math.max(0, Math.floor(Math.min(w.length, w.from + w.span) / ruler.every + .001) - ruler.first + 1) : 0
            Item {
                required property int index
                readonly property real sec: (ruler.first + index) * ruler.every
                x: w.xOf(sec); height: 18; width: 1
                Rectangle { width: 1; height: 14; color: Rink.mix(Rink.mute, Rink.panel, .5) }
                Txt { x: 4; height: 14; px: 11; num: true; visible: parent.x + x + implicitWidth <= ruler.width; color: Rink.mute; elide: Text.ElideNone; text: ruler.every < 1 ? Util.fmt1(parent.sec) : Util.fmt(parent.sec) }
            }
        }
    }

    // ---- the waveform
    readonly property real room: height - ruler.height - 2 - 12 - strip.height - under
    Rectangle {
        id: track
        objectName: "media-wave"
        y: ruler.height + 2; width: parent.width; height: Math.max(90, w.room * w.tall / 100)
        radius: 8; clip: true
        color: OvcpLook.panel2
        readonly property real mid: height / 2
        // the level: 0 dB in the middle, +10 at the top and −20 at the bottom
        readonly property real reach: mid - 34
        function yOf(db) { return mid - (db >= 0 ? db / 10 : db / 20) * reach }
        function dbOf(y) { const d = (mid - y) / reach, v = d >= 0 ? d * 10 : d * 20; return Math.abs(v) < .35 ? 0 : Math.max(-20, Math.min(10, Math.round(v * 10) / 10)) }
        readonly property real levelY: yOf(w.gainDb)

        Rectangle {
            id: chosen
            objectName: "media-part"
            readonly property bool roomy: width > 210
            x: Math.max(0, w.xOf(w.a)); width: Math.max(0, Math.min(track.width, w.xOf(w.b)) - x); height: parent.height
            visible: w.length > 0
            color: Qt.alpha(w.tint, w.mode === "take" ? .3 : ground.containsMouse && ground.inside(ground.mouseX) ? .2 : .12)
        }
        Wave {
            id: wave
            objectName: "waveform"
            readonly property real x1: Math.max(0, w.xOf(0))
            x: x1; width: Math.max(0, Math.min(track.width, w.xOf(w.length)) - x1)
            y: 26; height: parent.height - 2 * y // the loudest is under the times
            from: w.sOf(x1); to: w.sOf(x1 + width)
            song: w.length > 0 ? w.song : ""
            tint: w.tint
            gain: Math.pow(10, w.gainDb / 20); levels: w.pts
        }
        // what does not play is dimmed, with stripes
        component Off: Item {
            clip: true; height: parent.height; visible: width > 0 && w.length > 0
            Rectangle { anchors.fill: parent; color: Qt.alpha(OvcpLook.bg, .55) }
            Canvas {
                width: track.width; height: track.height; x: -parent.x
                readonly property color ink: OvcpLook.bg
                onInkChanged: requestPaint()
                onPaint: {
                    const c = getContext("2d")
                    c.clearRect(0, 0, width, height)
                    c.strokeStyle = Qt.alpha(ink, .5); c.lineWidth = 5
                    c.beginPath()
                    for (let x = -height; x < width; x += 14) { c.moveTo(x, height); c.lineTo(x + height, 0) }
                    c.stroke()
                }
            }
        }
        Off { x: 0; width: Math.max(0, Math.min(track.width, w.xOf(w.a))) }
        Off { x: Math.max(0, Math.min(track.width, w.xOf(w.b))); width: track.width - x }

        // the level, under what is dragged but over the sound
        readonly property color ink: Rink.mix(Rink.warn, "#ffffff", .7)
        Canvas {
            objectName: "media-level-line"
            anchors.fill: parent; visible: w.song !== ""
            readonly property var key: [JSON.stringify(w.pts), w.gainDb, w.from, w.pps, w.mode, track.ink, width, height]
            onKeyChanged: requestPaint()
            onPaint: {
                const c = getContext("2d")
                c.clearRect(0, 0, width, height)
                c.beginPath()
                for (let x = 0; x <= width; x += 2) c.lineTo(x, track.yOf(w.levelAt(w.sOf(x))))
                c.lineJoin = "round"
                // a dark edge, for it crosses the sound
                if (w.pts.length) { c.strokeStyle = Qt.alpha(OvcpLook.bg, .6); c.lineWidth = 5; c.stroke() }
                c.strokeStyle = track.ink; c.lineWidth = w.mode === "level" ? 3 : 2; c.stroke()
            }
        }

        MouseArea {
            id: ground
            objectName: "track-line"
            anchors.fill: parent
            enabled: w.length > 0
            hoverEnabled: true; preventStealing: true
            property real x0
            property real y0
            property bool taken // the press was inside the part
            function inside(x) { return x >= w.xOf(w.a) && x <= w.xOf(w.b) }
            function near(x, y) { return Math.abs(y - track.yOf(w.levelAt(w.sOf(x)))) < 6 }
            readonly property bool onLevel: near(mouseX, mouseY)
            cursorShape: w.mode === "take" ? Qt.ClosedHandCursor : w.mode === "level" || (!pressed && onLevel) ? Qt.SizeVerCursor : (pressed ? w.mode !== "line" && taken : inside(mouseX)) ? Qt.OpenHandCursor : Qt.PointingHandCursor
            property bool live: false
            onPressed: m => { x0 = m.x; y0 = m.y; taken = inside(m.x); live = true; w.mode = ""; hold.stop(); w.part = null; w.lev = null }
            onPositionChanged: m => {
                if (!pressed || !live) return
                const dx = m.x - x0, dy = m.y - y0
                if (!w.mode) {
                    // on the level's line, up or down is the level and along is the part
                    if (near(x0, y0) && Math.abs(dy) > 3 && Math.abs(dy) > Math.abs(dx)) w.mode = "level"
                    else if (taken ? Math.hypot(dx, dy) > 8 : Math.abs(dx) > 4) w.mode = taken ? "take" : "line"
                    else return
                }
                if (w.mode === "level") w.lev = Math.max(-20, Math.min(10, Math.round((track.dbOf(m.y) - Util.levelAt(w.pts, 0, w.sOf(x0) * 1000)) * 10) / 10))
                else if (w.mode === "line") { w.pull(m.x); w.spot = w.sOf(m.x) }
                else if (w.mode === "take") w.carried(mapToItem(w, m.x, m.y))
            }
            onReleased: m => {
                if (!live) return
                live = false
                const mode = w.mode
                if (mode === "line") { const s = w.spot; w.mode = ""; w.spot = -1; w.put(s) }
                else if (mode === "level") { const d = w.lev; w.kept(); w.level(d) }
                else if (mode === "take") { w.mode = ""; w.dropped(mapToItem(w, m.x, m.y)) }
                else if (near(m.x, m.y)) w.addPoint(w.sOf(m.x))
                else w.put(w.sOf(m.x))
            }
            onCanceled: { live = false; w.cancel() }
        }
        // where a click on the level makes a point
        Rectangle {
            visible: ground.containsMouse && !ground.pressed && ground.onLevel && w.song !== "" && w.pts.length < w.mostPoints
            x: ground.mouseX - 6; y: track.yOf(w.levelAt(w.sOf(ground.mouseX))) - 6; width: 12; height: 12; radius: 6
            color: Qt.alpha(track.ink, .5); border.width: 1; border.color: OvcpLook.bg
        }
        // the drag was let go of with Esc: the rest of it is nothing
        Connections { target: w; function onModeChanged() { if (!w.mode) ground.live = false } }

        component Edge: Rectangle {
            id: edge
            property bool first: true
            readonly property real rest: first ? w.a : w.b
            width: 8; height: parent.height; radius: 4
            x: w.xOf(rest) - (first ? width : 0)
            visible: w.length > 0
            color: grip.containsMouse || grip.pressed ? Rink.mix(Rink.warn, "#ffffff", .7) : Rink.warn
            Rectangle { anchors.fill: parent; anchors.margins: -3; radius: 6; color: "transparent"; border.color: Rink.strong; border.width: 2; visible: edge.activeFocus }
            activeFocusOnTab: true
            Keys.onPressed: e => {
                if (e.key !== Qt.Key_Left && e.key !== Qt.Key_Right) return
                e.accepted = true
                const by = (e.key === Qt.Key_Left ? -1 : 1) * (e.modifiers & Qt.ShiftModifier ? 1 : .1)
                first ? w.stepStart(by) : w.stepEnd(by)
            }
            // its time: beside it inside the part, or outside where the part is narrow
            Rectangle {
                readonly property bool inside: chosen.roomy
                x: edge.first === inside ? edge.width : -width
                width: says.implicitWidth + 14; height: 20; radius: 5; color: edge.color
                Txt { id: says; objectName: edge.first ? "start-value" : "end-value"; anchors.centerIn: parent; num: true; px: 12; font.weight: Font.Bold; color: Rink.bg; elide: Text.ElideNone
                      text: edge.first ? qsTr("In %1").arg(Util.fmt1(w.a)) : w.b < w.length - .05 ? qsTr("Out %1").arg(Util.fmt1(w.b)) : qsTr("To the end") }
            }
            MouseArea {
                id: grip
                anchors.fill: parent; anchors.margins: -4
                hoverEnabled: true; preventStealing: true; cursorShape: Qt.SizeHorCursor
                property real x0
                property real was
                property bool live: false
                onPressed: m => { edge.forceActiveFocus(); hold.stop(); w.part = null; w.mode = ""; x0 = mapToItem(track, m.x, 0).x; was = edge.rest; live = true }
                onPositionChanged: m => {
                    const x = mapToItem(track, m.x, 0).x
                    if (!pressed || !live || !w.mode && Math.abs(x - x0) < 3) return // a click is no drag
                    w.mode = edge.first ? "start" : "end"
                    w.pull(x)
                    const s = w.snap(w.sOf(x + (edge.first ? edge.width / 2 : -edge.width / 2)))
                    w.part = edge.first ? { a: Math.max(0, Math.min(w.b - w.shortest, s)), b: w.b } : { a: w.a, b: Math.min(w.length, Math.max(w.a + w.shortest, s)) }
                }
                onReleased: { if (live && w.mode) { const p = w.part; w.kept(); edge.first ? w.moveStart(p.a) : w.moveEnd(p.b) } live = false }
                onCanceled: { live = false; w.cancel() }
                Connections { target: w; function onModeChanged() { if (!w.mode) grip.live = false } }
            }
        }
        Edge { objectName: "start-grip"; first: true }
        Edge { objectName: "end-grip"; first: false }

        // the line
        Rectangle {
            objectName: "playhead"
            visible: w.line >= 0 && w.length > 0 && w.line >= w.from - .01 && w.line <= w.from + w.span + .01
            x: w.xOf(w.line) - width / 2; width: w.snapped ? 3 : 2; height: parent.height; color: w.snapped ? Rink.acc : Rink.strong
            Rectangle { anchors.horizontalCenter: parent.horizontalCenter; y: 0; width: 12; height: 8; radius: 3; color: parent.color; border.width: 1; border.color: OvcpLook.bg }
        }

        // the level's own hold: what it is, dragged, and set to 0 dB by a double click
        Rectangle {
            objectName: "media-level"
            property string text: tells.text
            x: 12; y: track.levelY - height / 2; width: tells.implicitWidth + 18; height: 22; radius: 11; color: track.ink
            visible: w.song !== ""
            Txt { id: tells; anchors.centerIn: parent; px: 12; num: true; font.weight: Font.Bold; color: "#0f2128"; elide: Text.ElideNone; text: w.fmtDb(w.gainDb) }
            MouseArea {
                anchors.fill: parent; anchors.margins: -4; preventStealing: true; cursorShape: Qt.SizeVerCursor
                property bool live: false
                onPressed: { live = true; w.mode = "" }
                onPositionChanged: m => { if (!pressed || !live) return; const y = mapToItem(track, 0, m.y).y; if (!w.mode && Math.abs(y - track.levelY) < 3) return; w.mode = "level"; w.lev = track.dbOf(y) }
                onReleased: { if (live && w.mode === "level") { const d = w.lev; w.kept(); w.level(d) } live = false }
                onDoubleClicked: w.level(0)
                onCanceled: { live = false; w.cancel() }
            }
        }
        // the level's points: dragged up, down and along, moved by the arrow keys, taken away by Delete or a double click
        Repeater {
            id: dots
            model: w.pts.length
            Rectangle {
                id: dot
                required property int index
                readonly property var p: w.pts[index] || [0, 0]
                readonly property real sec: p[0] / 1000
                readonly property real db: w.levelAt(sec)
                readonly property bool held: w.mode === "point" && hand.live
                objectName: "level-point-" + index
                property string text: w.fmtDb(db) + " · " + Util.fmt1(sec)
                x: w.xOf(sec) - 7; y: track.yOf(db) - 7; width: 14; height: 14; radius: 7
                // one that is held stays, also when the window is made smaller: hidden, it would be let go of and put back (#576)
                visible: w.song !== "" && (held || sec >= w.from - .01 && sec <= w.from + w.span + .01)
                color: track.ink; border.width: 2; border.color: OvcpLook.bg
                activeFocusOnTab: true
                Rectangle { anchors.fill: parent; anchors.margins: -4; radius: 11; color: "transparent"; border.width: 2; border.color: Rink.strong; visible: dot.activeFocus || dot.held || hand.containsMouse }
                Rectangle {
                    visible: dot.activeFocus || dot.held || hand.containsMouse
                    width: tellsDot.implicitWidth + 18; height: 22; radius: 11; color: track.ink
                    x: Math.max(4 - dot.x, Math.min(track.width - 4 - width - dot.x, 7 - width / 2))
                    y: dot.y + 46 < track.height ? 24 : -32
                    Txt { id: tellsDot; anchors.centerIn: parent; px: 12; num: true; font.weight: Font.Bold; color: "#0f2128"; elide: Text.ElideNone; text: dot.text }
                }
                Keys.onPressed: e => {
                    const by = e.modifiers & Qt.ShiftModifier ? 1 : .1
                    if (e.key === Qt.Key_Delete || e.key === Qt.Key_Backspace) w.dropPoint(index)
                    else if (e.key === Qt.Key_Left || e.key === Qt.Key_Right) w.tell(w.placed(index, sec + (e.key === Qt.Key_Left ? -by : by), db))
                    else if (e.key === Qt.Key_Up || e.key === Qt.Key_Down) w.tell(w.placed(index, sec, Math.max(-20, Math.min(10, db + (e.key === Qt.Key_Down ? -by : by)))))
                    else return
                    e.accepted = true
                }
                MouseArea {
                    id: hand
                    anchors.fill: parent; anchors.margins: -5
                    hoverEnabled: true; preventStealing: true; cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                    property bool live: false
                    property point from0
                    onPressed: m => { dot.forceActiveFocus(); w.mode = ""; from0 = mapToItem(track, m.x, m.y); live = true }
                    onPositionChanged: m => {
                        if (!pressed || !live) return
                        const at = mapToItem(track, m.x, m.y)
                        if (!w.mode && Math.hypot(at.x - from0.x, at.y - from0.y) < 3) return
                        w.mode = "point"
                        w.moved = w.placed(dot.index, w.sOf(at.x), track.dbOf(at.y))
                    }
                    onReleased: { if (live && w.mode === "point") { const all = w.moved; w.mode = ""; w.tell(all) } live = false }
                    onDoubleClicked: { live = false; w.dropPoint(dot.index) }
                    onCanceled: { live = false; w.cancel() }
                    Connections { target: w; function onModeChanged() { if (!w.mode) hand.live = false } }
                }
            }
        }
        // two fingers on a touchpad count as the wheel (#344); while something is dragged, a second finger does nothing
        WheelHandler { enabled: !w.mode; acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad; acceptedModifiers: Qt.ControlModifier; onWheel: e => w.zoom(Math.pow(1.25, e.angleDelta.y / 120), point.position.x) }
        WheelHandler { enabled: !w.mode; acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad; acceptedModifiers: Qt.ShiftModifier; onWheel: e => AppSettings.songHeight = w.tall + (e.angleDelta.y || e.angleDelta.x) / 120 * 8 }
        WheelHandler {
            enabled: !w.mode; acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
            acceptedModifiers: Qt.NoModifier; orientation: Qt.Horizontal
            onWheel: e => w.begin = Math.max(0, Math.min(w.length - w.span, w.from - e.angleDelta.x / 120 * w.span / 8))
        }
        PinchHandler { enabled: !w.mode; target: null; onScaleChanged: by => w.zoom(by, centroid.position.x) }
    }
    function fmtDb(d) { return Math.abs(d) < .05 ? qsTr("0 dB") : (d > 0 ? "+" : "−") + Math.abs(d).toFixed(1) + " dB" }

    // ---- the whole song, and what of it is seen
    Rectangle {
        id: strip
        objectName: "media-overview"
        anchors.top: track.bottom; anchors.topMargin: 12
        width: parent.width; height: 38; radius: 6; clip: true
        color: OvcpLook.panel2
        readonly property real k: w.length > 0 ? width / w.length : 0
        Wave { anchors.fill: parent; song: w.length > 0 ? w.song : ""; from: 0; to: w.length; tint: Rink.mix(w.tint, OvcpLook.bg, .6); gain: wave.gain; levels: w.pts }
        Rectangle { width: w.a * strip.k; height: parent.height; color: Qt.alpha(OvcpLook.bg, .6) }
        Rectangle { x: w.b * strip.k; width: parent.width - x; height: parent.height; color: Qt.alpha(OvcpLook.bg, .6) }
        Rectangle { visible: w.line >= 0 && w.length > 0; x: w.line * strip.k - 1; width: 1; height: parent.height; color: Rink.strong }
        Rectangle {
            id: seen
            objectName: "media-seen"
            x: w.from * strip.k; width: Math.max(12, w.span * strip.k); height: parent.height; radius: 6
            visible: w.length > 0
            color: Qt.alpha(w.tint, .08); border.width: 2; border.color: w.tint
        }
        // the box is dragged; a click beside it brings it there
        MouseArea {
            anchors.fill: parent; preventStealing: true; hoverEnabled: true; enabled: w.length > 0
            cursorShape: pressed ? Qt.ClosedHandCursor : w.zoomed > 0 && mouseX >= seen.x && mouseX <= seen.x + seen.width ? Qt.OpenHandCursor : Qt.PointingHandCursor
            property real off
            function go(x) { w.before = null; w.begin = Math.max(0, Math.min(w.length - w.span, (x - off) / strip.k)) }
            onPressed: m => { const on = m.x >= seen.x && m.x <= seen.x + seen.width; off = on ? m.x - seen.x : seen.width / 2; if (!on) go(m.x) }
            onPositionChanged: m => { if (pressed) go(m.x) }
        }
    }
}
