import QtQuick
import Ovdj.Core

// The splash (#131): a puck slides in, spins and becomes a record, the stick swings in as its tonearm, and the name and
// the credits come up. It stays while the app connects and reads the server's lanes (at least 4.5 s,
// so that the credits can be read, at most 8 s), then fades; a click or a key skips it. Drawn as the agreed mockup (design/ux, 2026-12-22).
// A window of its own with nothing behind the drawing (#167): the desktop shows through. What lies there is not known, so
// the colours are its own, not the look's, and what is read has a dark edge or plate. Without compositing it is on black.
Window {
    id: own
    signal closed()
    readonly property real k: Math.max(1, Math.min(Screen.width * .5, 960) / 640)
    width: Math.round(640 * k); height: Math.round(360 * k)
    // the middle of the screen; under Wayland the desktop places it
    x: Screen.virtualX + Math.round((Screen.width - width) / 2); y: Screen.virtualY + Math.round((Screen.height - height) / 2)
    flags: Qt.Window | Qt.FramelessWindowHint
    color: "transparent"
    title: Names.desktop
    transientParent: null // else it waits for the main window, which waits for it
    visible: true
    onClosing: e => { e.accepted = sp.over; sp.finish() }

    Item {
        id: sp
        objectName: "splash"
        anchors.fill: parent
        focus: true
        readonly property bool clear: own.color.a === 0
        property bool over: false
        property real t: 0                 // seconds into the animation
        readonly property real length: 2.8
        readonly property bool ready: OvcpGame.up
        property bool read: false          // it has stood long enough to read the credits (#236)
        property bool done: false
        readonly property string step: !Ovcp.connected ? qsTr("Connecting to %1 …").arg(Ovcp.address)
                                      : !OvcpGame.up ? qsTr("Reading the lanes …") : OvcpGame.reading || qsTr("Ready")
        function finish() { if (!done) { done = true; fade.start() } }
        // over when the animation, the reading time and the start are; never longer than 8 s
        function check() { if (t >= length && read && ready) finish() }
        Timer { interval: 4500; running: true; onTriggered: { sp.read = true; sp.check() } }
        onReadyChanged: check()
        Timer { interval: 8000; running: true; onTriggered: sp.finish() }
        NumberAnimation on t { id: run; from: 0; to: sp.length; duration: sp.length * 1000; running: true; onFinished: sp.check() }
        onTChanged: art.requestPaint()
        NumberAnimation { id: fade; target: sp; property: "opacity"; to: 0; duration: 300; onFinished: { sp.over = true; own.closed() } }
        MouseArea { anchors.fill: parent; onClicked: sp.finish() }
        Keys.onPressed: e => { sp.finish(); e.accepted = true }
        Component.onCompleted: own.requestActivate()

        readonly property color teal: "#5eead4"
        readonly property color dark: "#0a1519"

        Canvas {
            id: art
            objectName: "splash-art"
            readonly property real k: own.k
            anchors.fill: parent
            renderStrategy: Canvas.Cooperative
            onPaint: {
                const c = getContext("2d"), t = sp.t, S = k
                c.reset(); c.scale(S, S)
                const ease = x => { x = Math.max(0, Math.min(1, x)); return x * x * (3 - 2 * x) }
                const out = x => { x = Math.max(0, Math.min(1, x)); return 1 - Math.pow(1 - x, 3) }
                const lerp = (a, b, q) => a + (b - a) * q
                const rgb = (col) => [col.r * 255, col.g * 255, col.b * 255]
                const mix = (a, b, q) => { const A = Array.isArray(a) ? a : rgb(a), B = Array.isArray(b) ? b : rgb(b)
                    return "rgb(" + A.map((x, i) => Math.round(lerp(x, B[i], q))).join(",") + ")" }
                const INK = [238, 243, 244], REC = [10, 21, 25], PUCK = [22, 24, 26], TEAL = [94, 234, 212]
                const circle = (x, y, r, fill, stroke, w) => { c.beginPath(); c.arc(x, y, r, 0, 2 * Math.PI)
                    if (fill) { c.fillStyle = fill; c.fill() } if (stroke) { c.strokeStyle = stroke; c.lineWidth = w; c.stroke() } }
                const cx = 230, cy = 150
                const a = out(t / 0.5)
                const x0 = 44 // it comes up inside the window: its edge is not to be seen
                const px = lerp(x0, cx, a), py = cy + lerp(70, 0, a) - Math.sin(a * Math.PI) * 30
                const come = ease(t / 0.18)
                const morph = ease((t - 0.9) / 0.6)
                const r = lerp(34, 92, ease((t - 0.45) / 1.0))
                // the trail: the logo's swoosh
                const tr = 1 - ease((t - 0.7) / 0.6)
                if (tr > 0) {
                    c.beginPath()
                    for (let i = 0; i < 30; ++i) {
                        const b = a * i / 29, x = lerp(x0, cx, b), y = cy + lerp(70, 0, b) - Math.sin(b * Math.PI) * 30 + r * 0.85
                        if (i) c.lineTo(x, y); else c.moveTo(x, y)
                    }
                    const g = c.createLinearGradient(x0, 0, Math.max(x0 + 1, px), 0)
                    g.addColorStop(0, "rgba(" + TEAL.join(",") + ",0)"); g.addColorStop(1, "rgba(" + TEAL.join(",") + "," + tr * .85 + ")")
                    c.strokeStyle = g; c.lineWidth = 5; c.lineCap = "round"; c.lineJoin = "round"; c.stroke()
                }
                const side = 1 - morph
                c.globalAlpha = come
                if (side > 0) circle(px, py + 6 * side, r, "rgb(8,9,10)")
                circle(px, py, r, mix(PUCK, REC, morph), mix([40, 44, 48], INK, morph), lerp(2, 8, morph))
                // dark round the ring too: it is seen on a white desktop
                if (morph > 0) { c.beginPath(); c.arc(px, py, r + 5, 0, 2 * Math.PI); c.strokeStyle = "rgba(10,21,25," + morph * .8 + ")"; c.lineWidth = 2; c.stroke() }
                const sd = 190 - 1440 * (1 - out(Math.min(t, 2.0) / 2.0)), spin = sd * Math.PI / 180
                if (morph < 1) {
                    c.strokeStyle = mix([52, 56, 60], REC, morph); c.lineWidth = 2
                    for (let i = 0; i < 24; ++i) {
                        const an = spin + i * 2 * Math.PI / 24
                        c.beginPath(); c.moveTo(px + Math.cos(an) * r * .86, py + Math.sin(an) * r * .86)
                        c.lineTo(px + Math.cos(an) * r * .97, py + Math.sin(an) * r * .97); c.stroke()
                    }
                }
                // a sheen that turns, then the record's grooves
                const grooves = [[.74, .8], [.58, .75], [.42, .9]]
                for (let i = 0; i < 3; ++i) {
                    const q = ease((t - 0.95 - i * 0.12) / 0.4)
                    if (q <= 0) continue
                    const st = (sd + i * 6) * Math.PI / 180
                    c.beginPath(); c.arc(px, py, r * grooves[i][0], st, st + lerp(10, 70, q) * Math.PI / 180)
                    c.strokeStyle = mix(REC, INK, grooves[i][1] * q); c.lineWidth = 4.5; c.lineCap = "butt"; c.stroke()
                }
                if (morph < 1) {
                    c.beginPath(); c.arc(px, py, r * .6, spin, spin + 50 * Math.PI / 180)
                    c.strokeStyle = mix([70, 74, 78], REC, morph); c.lineWidth = 3; c.stroke()
                }
                c.globalAlpha = 1
                // the label grows from the middle
                const lab = ease((t - 1.1) / 0.45)
                if (lab > 0) circle(px, py, r * .25 * lab, mix(INK, INK, 0))
                // the stick swings in as the tonearm
                const sw = out((t - 1.45) / 0.45)
                if (sw > 0) {
                    const ang = lerp(-75, 0, sw) * Math.PI / 180, pv = [px + 92, py - 96], kk = r / 76
                    const P = (x, y) => { const X = px + (x - 116) * kk - pv[0], Y = py + (y - 124) * kk - pv[1]
                        return [pv[0] + X * Math.cos(ang) - Y * Math.sin(ang), pv[1] + X * Math.sin(ang) + Y * Math.cos(ang)] }
                    const a1 = P(206, 36), a2 = P(160, 168), tc = mix(TEAL, TEAL, 0)
                    c.beginPath(); c.moveTo(a1[0], a1[1]); c.lineTo(a2[0], a2[1]); c.strokeStyle = tc; c.lineWidth = 11 * kk; c.lineCap = "butt"; c.stroke()
                    circle(a1[0], a1[1], 9 * kk, tc); circle(a2[0], a2[1], 5.5 * kk, tc)
                    const blade = [[154, 160], [176, 172], [174, 186], [166, 198], [148, 206], [96, 214], [88, 210], [94, 202], [140, 186]].map(p => P(p[0], p[1]))
                    c.beginPath(); blade.forEach((p, i) => i ? c.lineTo(p[0], p[1]) : c.moveTo(p[0], p[1])); c.closePath(); c.fillStyle = tc; c.fill()
                }
                // the name
                const nm = ease((t - 1.8) / 0.5)
                if (nm > 0) {
                    const nx = cx + 130 + lerp(20, 0, nm)
                    const word = (text, y, font, fill, edge) => { c.font = font; c.lineJoin = "round"
                        c.strokeStyle = "rgba(10,21,25,.85)"; c.lineWidth = edge; c.strokeText(text, nx, y); c.fillStyle = fill; c.fillText(text, nx, y) }
                    c.globalAlpha = nm
                    c.textBaseline = "top"
                    word(Names.product, cy - 40, "bold 46px Barlow", "rgb(238,243,244)", 7)
                    word(Names.longName, cy + 16, "500 17px Barlow", "rgb(" + TEAL.join(",") + ")", 5)
                    c.globalAlpha = 1
                }
            }
        }
        // the credits, as a painting program's splash has them: text, so that they can be read and tested
        Rectangle { anchors.fill: credits; anchors.margins: -12 * art.k; radius: 10 * art.k; color: sp.dark; opacity: .82 * credits.opacity }
        Column {
            id: credits
            objectName: "splash-credits"
            x: 52 * art.k; y: 276 * art.k; width: parent.width - 104 * art.k
            spacing: 4 * art.k
            opacity: Math.max(0, Math.min(1, (sp.t - 2.0) / 0.5))
            Text { objectName: "splash-step"; text: Names.desktop + " " + Qt.application.version + " · " + sp.step; color: "#b4c4c8"; font.family: "Barlow"; font.weight: Font.Medium; font.pixelSize: 13 * art.k; textFormat: Text.PlainText }
            Text { text: qsTr("Created by Johan Falkenström. Free software under the GNU GPL 3. ovdj.se"); color: "#b4c4c8"; font.family: "Barlow"; font.weight: Font.Medium; font.pixelSize: 13 * art.k }
            Text { text: qsTr("Sharing is caring: pass it on to the next club's DJ."); color: sp.teal; font.family: "Barlow"; font.weight: Font.Medium; font.pixelSize: 13 * art.k }
        }
    }
}
