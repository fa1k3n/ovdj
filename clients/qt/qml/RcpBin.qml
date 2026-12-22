import QtQuick
import Puckspin.Core

// The Set list's bin (#138; design/ux/138-bin.png): it rises while something of a lane is dragged, over the buttons at the
// bottom, a little transparent so that the covers behind it show. Under what is dragged it is solid, its lid open and
// its edge red, and says what a drop does.
Item {
    id: bin
    property bool up: false
    property bool over: false
    property string text // what goes
    property string note // and what of it stays
    /// The point `p` of `item` is over it.
    function holds(item, p) { return up && contains(mapFromItem(item, p.x, p.y)) }
    width: 190; height: 214; z: 99
    visible: up
    property real rise: up ? 0 : 80
    Behavior on rise { enabled: bin.up; NumberAnimation { duration: 180; easing.type: Easing.OutCubic } }
    property real lid: over ? 1 : 0
    Behavior on lid { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }

    Canvas {
        id: can
        anchors.fill: parent
        opacity: bin.over ? 1 : .85
        transform: Translate { y: bin.rise }
        readonly property color edge: bin.over ? Rink.danger : "#93a5a9"
        property var key: [edge, bin.lid]
        onKeyChanged: requestPaint()
        onPaint: {
            const c = getContext("2d")
            c.reset()
            c.lineJoin = "round"; c.lineCap = "round"
            c.fillStyle = Qt.rgba(0, 0, 0, .35)
            c.beginPath(); c.ellipse(25, 199, 140, 14); c.fill()
            const steel = c.createLinearGradient(36, 0, 154, 0)
            steel.addColorStop(0, "#4a585c"); steel.addColorStop(.45, "#6d7e83"); steel.addColorStop(1, "#435054")
            c.strokeStyle = edge; c.lineWidth = 4
            c.fillStyle = steel
            c.beginPath(); c.moveTo(37, 74); c.lineTo(153, 74); c.lineTo(143, 198); c.quadraticCurveTo(142, 205, 135, 205)
            c.lineTo(55, 205); c.quadraticCurveTo(48, 205, 47, 198); c.closePath(); c.fill(); c.stroke()
            c.strokeStyle = "#2d383b"; c.lineWidth = 7
            for (const x of [-1, 0, 1]) { c.beginPath(); c.moveTo(95 + 25 * x, 92); c.lineTo(95 + 21 * x, 188); c.stroke() }
            // the lid, open from its right end
            c.translate(33, 66 - 6 * bin.lid); c.rotate(-.4 * bin.lid)
            c.strokeStyle = edge; c.lineWidth = 4
            c.beginPath(); c.moveTo(46, -12); c.lineTo(50, -21); c.lineTo(74, -21); c.lineTo(78, -12); c.stroke()
            c.fillStyle = steel
            c.beginPath(); c.roundedRect(0, -12, 124, 13, 5, 5); c.fill(); c.stroke()
        }
    }
    // at its left: what is in the hand hangs at the right of the pointer
    Rectangle {
        visible: bin.over
        anchors.right: parent.left; anchors.rightMargin: 4; anchors.bottom: parent.bottom; anchors.bottomMargin: 60
        width: Math.max(what.implicitWidth, stays.implicitWidth) + 28; height: stays.text ? 54 : 36; radius: 10
        color: RcpLook.bg; border.width: 1; border.color: Rink.danger
        Txt { id: what; objectName: bin.objectName + "-says"; x: 14; y: 8; text: bin.text; px: 15; font.weight: Font.Bold; color: Rink.strong }
        Txt { id: stays; x: 14; y: 29; text: bin.note; px: 12; color: Rink.mute }
    }
}
