import QtQuick
import Puckspin.Core

// The Set list's bin (#138; design/ux/138-bin.png): it rises while something of a lane is dragged, over the buttons at the
// bottom with a little spring, transparent so that the covers behind it show (#170). Under what is dragged it is solid, its lid open and
// its edge red, and says what a drop does. A lane goes in it too, but not one that plays for the arena.
Item {
    id: bin
    property bool up: false
    property bool over: false
    property string text // what goes
    property string note // and what of it stays
    property var lane: null // it is this lane that is dragged
    readonly property bool stays: !!lane && !!lane.sounds && !lane.paused // that one it does not take
    readonly property bool takes: over && !stays
    /// The point `p` of `item` is over it.
    function holds(item, p) { return up && contains(mapFromItem(item, p.x, p.y)) }
    width: 190; height: 214; z: 99
    visible: up
    // it pops up: from small and below, a little too large, and back
    property real pop: 0
    onUpChanged: if (up) rising.restart(); else { rising.stop(); pop = 0 }
    NumberAnimation { id: rising; target: bin; property: "pop"; from: 0; to: 1; duration: 320; easing.type: Easing.OutBack; easing.overshoot: 2.2 }
    property real lid: takes ? 1 : 0
    Behavior on lid { NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }

    Canvas {
        id: can
        anchors.fill: parent
        opacity: Math.min(1, 2 * bin.pop) * (bin.takes ? 1 : .65)
        transform: [Scale { origin.x: 95; origin.y: 205; xScale: .3 + .7 * bin.pop; yScale: .3 + .7 * bin.pop }, Translate { y: 70 * (1 - bin.pop) }]
        readonly property color edge: bin.takes ? Rink.danger : "#93a5a9"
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
        width: Math.max(what.implicitWidth, rest.implicitWidth) + 28; height: rest.text ? 54 : 36; radius: 10
        color: RcpLook.bg; border.width: 1; border.color: bin.takes ? Rink.danger : RcpLook.line
        Txt { id: what; objectName: bin.objectName + "-says"; x: 14; y: 8; text: !bin.lane ? bin.text : bin.stays ? qsTr("This lane plays") : qsTr("Remove the lane"); px: 15; font.weight: Font.Bold; color: Rink.strong }
        Txt { id: rest; x: 14; y: 29; text: !bin.lane ? bin.note : bin.stays ? qsTr("Stop it first") : qsTr("You are asked first"); px: 12; color: Rink.mute }
    }
}
