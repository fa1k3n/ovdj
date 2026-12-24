import QtQuick
import Ovdj.Core

// Takes a bus off the page (#314). One that has lanes stays, and it is told why.
Rectangle {
    id: b
    property string named
    property int ch
    property string name
    objectName: named + "-bus-remove-" + ch
    width: 28; height: 28; radius: Rink.pillRadius(height)
    enabled: Ovcp.connected
    opacity: enabled ? 1 : .45
    color: over.containsMouse ? Rink.line : "transparent"
    Txt { anchors.centerIn: parent; text: "×"; px: 18; color: over.containsMouse ? Rink.strong : Rink.mute }
    MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: GameTypes.removeBus(b.ch) }
    HoverTip { objectName: b.objectName + "-tip"; shown: over.containsMouse; text: qsTr("Remove the bus %1").arg(b.name) }
}
