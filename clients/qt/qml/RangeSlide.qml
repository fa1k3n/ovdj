import QtQuick

// A line with a handle at each end of what is chosen, from 0 to 1. A press takes the nearest one.
Item {
    id: r
    property string name
    property real from: 0
    property real to: 1
    signal moved(real from, real to)
    objectName: name
    height: 24
    readonly property real room: width - 16
    Rectangle { x: 8; y: 10; width: r.room; height: 4; radius: 2; color: Rink.line }
    Rectangle { x: 8 + r.from * r.room; y: 10; width: Math.max(0, (r.to - r.from) * r.room); height: 4; color: Rink.acc }
    Repeater {
        model: [r.from, r.to]
        Rectangle { required property real modelData; x: modelData * r.room; y: 4; width: 16; height: 16; radius: 8; color: mouse.containsMouse || mouse.pressed ? Rink.strong : Rink.ink }
    }
    MouseArea {
        id: mouse
        anchors.fill: parent; hoverEnabled: true; preventStealing: true; cursorShape: Qt.PointingHandCursor
        property bool low: false
        function go(x) {
            const at = Math.max(0, Math.min(1, (x - 8) / r.room))
            low ? r.moved(Math.min(at, r.to), r.to) : r.moved(r.from, Math.max(at, r.from))
        }
        onPressed: m => {
            const at = (m.x - 8) / r.room, a = Math.abs(at - r.from), b = Math.abs(at - r.to)
            low = a === b ? at < r.from : a < b
            go(m.x)
        }
        onPositionChanged: m => { if (pressed) go(m.x) }
    }
}
