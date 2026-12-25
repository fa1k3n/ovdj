import QtQuick
import Ovdj.Core
import "splashart.js" as Art

// The splash (#131, #348): a puck, a skate and a bandy ball swing in and go round a record, sink into it as its grooves, the stick
// swings in as its tonearm, and the name comes up (splashart.js). The credits stand under it from the start. It stays while the app
// connects and reads the server's lanes (at least 4.5 s, so that the credits can be read, at most 8 s), then fades; a click or a
// key skips it.
// A window of its own with nothing behind the drawing (#167): the desktop shows through. What lies there is not known, so
// the colours are its own, not the look's, and what is read has a dark edge or plate. Without compositing it is on black.
Window {
    id: own
    signal closed()
    readonly property real k: Math.max(1, Math.min(Screen.width * .5, 960) / 640)
    width: Math.round((640 + 2 * Art.SIDE) * k); height: Math.round((360 + Art.ABOVE + Art.BELOW) * k)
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
        readonly property real length: Art.LENGTH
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
                const c = getContext("2d")
                c.reset(); c.scale(k, k); c.translate(Art.SIDE, Art.ABOVE)
                Art.draw(c, sp.t, Names.product, Names.longName)
            }
        }
        // the credits, as a painting program's splash has them: text, so that they can be read and tested
        Rectangle { anchors.fill: credits; anchors.margins: -12 * art.k; radius: 10 * art.k; color: sp.dark; opacity: .82 * credits.opacity }
        Column {
            id: credits
            objectName: "splash-credits"
            x: (Art.SIDE + 52) * art.k; y: (Art.ABOVE + 276) * art.k; width: (640 - 104) * art.k
            spacing: 4 * art.k
            opacity: Math.max(0, Math.min(1, (sp.t - 0.3) / 0.4))
            Text { objectName: "splash-step"; text: Names.desktop + " " + Qt.application.version + " · " + sp.step; color: "#b4c4c8"; font.family: "Barlow"; font.weight: Font.Medium; font.pixelSize: 13 * art.k; textFormat: Text.PlainText }
            Text { text: qsTr("Created by Johan Falkenström. Free software under the GNU GPL 3. ovdj.se"); color: "#b4c4c8"; font.family: "Barlow"; font.weight: Font.Medium; font.pixelSize: 13 * art.k }
            Text { text: qsTr("Sharing is caring: pass it on to the next club's DJ."); color: sp.teal; font.family: "Barlow"; font.weight: Font.Medium; font.pixelSize: 13 * art.k }
        }
    }
}
