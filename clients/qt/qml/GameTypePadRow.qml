import QtQuick
import Ovdj.Core

// A pad in the Game type view (#88): its pictogram, name and songs, and whether In-game and the Stream Deck show it.
// Dragged up or down, also to another group (#264); a click selects it, a double click sets it up (#313).
Rectangle {
    id: row
    property var pad
    required property Item view // has `lifted`, the row in the hand
    required property LaneGroups groups
    property bool selected: false
    signal picked()
    signal edit()          // a double click
    signal asked(point at) // a right click
    readonly property color tint: Rink.lane(pad.color)
    objectName: "gt-pad-" + pad.addr
    property string text: pad.name
    property real dy: 0
    readonly property real own: groups.base.tops[pad.addr] || 0
    readonly property bool carried: view.lifted === row
    y: own
    height: 46
    radius: Rink.radius / 2
    z: hand.dragging ? 10 : 0
    color: selected || hand.dragging ? Rink.panel2 : "transparent"
    border.width: selected ? 1 : 0
    border.color: Rink.acc
    property real slide: carried ? 0 : groups.y(pad.addr) - own // the others make room
    Behavior on slide { enabled: !!row.view.lifted; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
    transform: Translate { y: row.carried ? row.dy : row.slide }

    TapHandler { acceptedButtons: Qt.RightButton; onTapped: e => { row.picked(); row.asked(e.position) } }
    MouseArea {
        id: hand
        anchors.fill: parent
        preventStealing: true
        cursorShape: dragging ? Qt.ClosedHandCursor : Qt.PointingHandCursor
        property bool dragging: false
        property bool told: false
        property real startY: 0
        function outerY(m) { return mapToItem(row.parent, m.x, m.y).y }
        onPressed: m => { startY = outerY(m); dragging = false; told = false; row.dy = 0 }
        onPositionChanged: m => {
            if (!pressed) return
            const dy = outerY(m) - startY
            if (!dragging && Math.abs(dy) > 8 && row.pad.stuck) { if (!told) OvcpViews.toast(row.pad.stuck); told = true; return } // it plays (#316)
            if (!dragging && Math.abs(dy) > 8) { dragging = true; row.view.lifted = row; row.picked() }
            if (dragging) row.dy = dy
        }
        onReleased: {
            const had = dragging, to = had ? row.groups.landing : null, addr = row.pad.addr
            dragging = false
            row.view.lifted = null
            row.dy = 0
            if (to && !to.own) GameTypes.placeLane(addr, to.ch, to.at)
            else if (!had && !told) row.picked()
        }
        onDoubleClicked: row.edit()
        onCanceled: { dragging = false; row.view.lifted = null; row.dy = 0 }
    }
    Row {
        x: 8; spacing: 12; anchors.verticalCenter: parent.verticalCenter
        opacity: row.pad.show ? 1 : 0.5
        Txt { width: 10; elide: Text.ElideNone; text: "⋮⋮"; px: 13; color: Rink.mute; anchors.verticalCenter: parent.verticalCenter }
        Rectangle { width: 28; height: 28; radius: 6; color: Rink.mix(row.tint, Rink.panel, 0.25); anchors.verticalCenter: parent.verticalCenter
            OvcpIcon { anchors.centerIn: parent; name: row.pad.icon; size: 19; color: row.tint } }
        Txt { width: Math.max(90, row.width - 330); text: row.pad.name; px: 15; font.weight: Font.DemiBold; color: Rink.strong; anchors.verticalCenter: parent.verticalCenter }
        Txt { objectName: row.objectName + "-songs"; px: 12; color: Rink.mute; anchors.verticalCenter: parent.verticalCenter
              text: (row.pad.total === 0 ? qsTr("no songs") : row.pad.total === 1 ? qsTr("1 song") : qsTr("%1 songs").arg(row.pad.total)) + (row.pad.goesOn ? qsTr(", back to back") : "") }
        LaneThen { then: row.pad.then; objectName: row.objectName + "-then"; most: 180; anchors.verticalCenter: parent.verticalCenter }
    }
    Toggle { objectName: "gt-show-" + row.pad.addr; anchors.right: parent.right; anchors.rightMargin: 4; anchors.verticalCenter: parent.verticalCenter
             on: row.pad.show; text: ""; onToggled: GameTypes.setShow(row.pad.addr, !row.pad.show) }
}
