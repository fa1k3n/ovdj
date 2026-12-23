import QtQuick
import Puckspin.Core

// The heading of a group of lanes (#264), and the button that adds one to it.
Item {
    id: h
    property var group: ({ ch: 0, name: "", lanes: [] })
    property string named // begins its items' names
    property string adds: qsTr("+ Add a lane")
    property bool lit: false // the lane in the hand lands here
    signal add()
    objectName: named + "-group-" + group.ch
    property string text: group.name
    height: 34
    Txt { id: name; anchors.verticalCenter: parent.verticalCenter; text: h.group.name; px: 15; font.weight: Font.Bold; color: h.lit ? Rink.acc : Rink.strong; width: Math.min(implicitWidth, h.width / 2) }
    Rectangle { anchors.left: name.right; anchors.leftMargin: 10; anchors.right: more.left; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; height: h.lit ? 2 : 1; color: h.lit ? Rink.acc : RcpLook.line }
    Btn { id: more; objectName: h.named + "-add-" + h.group.ch; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; height: 28; size: 13; text: h.adds; enabled: Rcp.connected; onClicked: h.add() }
    Txt { visible: !h.group.lanes.length; y: h.height + 8; text: qsTr("Drag a lane here, or add one"); px: 13; color: Rink.mute }
}
