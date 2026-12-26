import QtQuick
import Ovdj.Core

// What makes a drawn thing a button (docs/gui-guide.md, 2 and 7): it is pressed by the mouse, by a finger, and by Return or Space
// when Tab has come to it, and a ring shows that. Where the thing is lower than 28 px the press reaches outside it.
MouseArea {
    id: hit
    property real least: 28
    property bool space: true // false on In-game, where Space is always the music's (DC-06)
    anchors.fill: parent
    anchors.margins: parent ? Math.min(0, (Math.min(parent.width, parent.height) - least) / 2) : 0
    hoverEnabled: true
    cursorShape: Qt.PointingHandCursor
    activeFocusOnTab: true
    Keys.onReturnPressed: clicked(null)
    Keys.onEnterPressed: clicked(null)
    Keys.onSpacePressed: e => { e.accepted = space; if (space && !e.isAutoRepeat) clicked(null) }
    Rectangle {
        visible: hit.activeFocus
        x: -hit.x - 3; y: -hit.y - 3; width: hit.parent ? hit.parent.width + 6 : 0; height: hit.parent ? hit.parent.height + 6 : 0
        radius: (hit.parent && hit.parent.radius || 0) + 3
        color: "transparent"; border.width: 2; border.color: Rink.acc
    }
}
