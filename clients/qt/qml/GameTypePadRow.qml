import QtQuick
import Puckspin.Core

// A pad in the Game type view (#88): its pictogram, name and songs, and whether In-game and the Stream Deck show it.
// Dragged up or down among its kind; a click selects it.
Rectangle {
    id: row
    property var pad
    property int index: 0
    property int count: 1
    property bool selected: false
    signal picked()
    readonly property color tint: Rink.lane(pad.color)
    objectName: "gt-pad-" + pad.addr
    property string text: pad.name
    property real dy: 0
    // how many places the drag has moved it, within the list
    readonly property int by: Math.max(-index, Math.min(count - 1 - index, Math.round(dy / (height + 2))))
    height: 46
    radius: Rink.radius / 2
    z: hand.dragging ? 10 : 0
    color: selected || hand.dragging ? Rink.panel2 : "transparent"
    border.width: selected ? 1 : 0
    border.color: Rink.acc
    transform: Translate { y: hand.dragging ? row.dy : 0 }

    MouseArea {
        id: hand
        anchors.fill: parent
        preventStealing: true
        cursorShape: dragging ? Qt.ClosedHandCursor : Qt.PointingHandCursor
        property bool dragging: false
        property real startY: 0
        function outerY(m) { return mapToItem(row.parent, m.x, m.y).y }
        onPressed: m => { startY = outerY(m); dragging = false; row.dy = 0 }
        onPositionChanged: m => {
            if (!pressed) return
            const dy = outerY(m) - startY
            if (!dragging && Math.abs(dy) > 8) { dragging = true; row.picked() }
            if (dragging) row.dy = dy
        }
        onReleased: {
            const by = dragging ? row.by : 0
            dragging = false
            row.dy = 0
            if (by) GameTypes.movePad(row.pad.addr, by)
            else row.picked()
        }
        onCanceled: { dragging = false; row.dy = 0 }
    }
    Row {
        x: 8; spacing: 12; anchors.verticalCenter: parent.verticalCenter
        opacity: row.pad.show ? 1 : 0.5
        Txt { width: 10; elide: Text.ElideNone; text: "⋮⋮"; px: 13; color: Rink.mute; anchors.verticalCenter: parent.verticalCenter }
        Rectangle { width: 28; height: 28; radius: 6; color: Rink.mix(row.tint, Rink.panel, 0.25); anchors.verticalCenter: parent.verticalCenter
            RcpIcon { anchors.centerIn: parent; name: row.pad.icon; size: 19; color: row.tint } }
        Txt { width: Math.max(90, row.width - 330); text: row.pad.name; px: 15; font.weight: Font.DemiBold; color: Rink.strong; anchors.verticalCenter: parent.verticalCenter }
        Txt { objectName: row.objectName + "-songs"; px: 12; color: Rink.mute; anchors.verticalCenter: parent.verticalCenter
              text: (row.pad.total === 0 ? qsTr("no songs") : row.pad.total === 1 ? qsTr("1 song") : qsTr("%1 songs").arg(row.pad.total)) + (row.pad.goesOn ? qsTr(", back to back") : "") }
        LaneThen { then: row.pad.then; objectName: row.objectName + "-then"; most: 160; anchors.verticalCenter: parent.verticalCenter }
    }
    Toggle { objectName: "gt-show-" + row.pad.addr; anchors.right: parent.right; anchors.rightMargin: 4; anchors.verticalCenter: parent.verticalCenter
             on: row.pad.show; text: ""; onToggled: GameTypes.setShow(row.pad.addr, !row.pad.show) }
}
