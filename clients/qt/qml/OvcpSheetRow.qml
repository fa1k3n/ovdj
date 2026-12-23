import QtQuick
import Ovdj.Core

// A Game sheet row (DC-28, DC-29): a click strikes it through when it has been read out; held 3 s when struck, it
// is undone, with a ring filling around the pointer. Letting go early, or moving off the row, changes nothing.
Rectangle {
    id: row
    property string rowKey: ""
    property bool struck: false
    property bool cursorRow: false
    /// Where the ring is drawn (the screen's overlay).
    property OvcpRing ring: null
    property int rowh: 46
    height: rowh
    color: cursorRow ? OvcpLook.paper2 : "transparent"
    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: OvcpLook.rule }
    Text { visible: row.cursorRow; x: 14; anchors.verticalCenter: parent.verticalCenter; text: "▶"; color: OvcpLook.ink; font.pixelSize: 14 }

    readonly property int holdMs: 3000
    property double t0: 0
    property bool holding: false
    property double heldAt: 0
    Timer {
        id: holdTimer; interval: 16; repeat: true; running: row.holding
        onTriggered: {
            const f = Math.min(1, (Date.now() - row.t0) / row.holdMs)
            row.ring.progress = f
            if (f >= 1) { row.endHold(); row.heldAt = Date.now(); OvcpGame.undoRow(row.rowKey) }
        }
    }
    function endHold() { holding = false; if (ring) ring.visible = false }
    MouseArea {
        id: area
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onPressed: (m) => {
            if (!OvcpGame.rowRead(row.rowKey) || !row.ring) return
            row.t0 = Date.now()
            row.ring.touch = m.source !== Qt.MouseEventNotSynthesized
            const p = mapToItem(row.ring.parent, m.x, m.y)
            row.ring.at(p.x, p.y); row.ring.progress = 0; row.ring.visible = true
            row.holding = true
        }
        onPositionChanged: (m) => {
            if (!row.holding) return
            if (m.x < 0 || m.y < 0 || m.x > width || m.y > height) { row.endHold(); return }
            const p = mapToItem(row.ring.parent, m.x, m.y); row.ring.at(p.x, p.y)
        }
        onReleased: row.endHold()
        onCanceled: row.endHold()
        onClicked: { if (Date.now() - row.heldAt > 600) OvcpGame.clickRow(row.rowKey) }
    }
}
