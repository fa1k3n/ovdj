import QtQuick
import Puckspin.Core

// A small button for how a waveform is looked at, with its name under the mouse.
Item {
    id: tool
    property alias icon: pic.name
    property string tip
    property bool on: false
    property bool atRight: false // its name goes to the left: it is at the window's edge
    signal clicked()
    width: 32; height: 38
    Rectangle { anchors.centerIn: parent; width: 30; height: 30; radius: 7; color: tool.on ? Rink.mix(Rink.acc, Rink.panel, .3) : over.containsMouse ? Rink.line : "transparent" }
    RcpIcon { id: pic; anchors.centerIn: parent; size: 18; stroke: 2; color: tool.on || over.containsMouse ? Rink.strong : Rink.mute }
    MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: tool.clicked() }
    Rectangle {
        visible: over.containsMouse && !tool.on
        x: tool.atRight ? parent.width - width : 0; y: parent.height + 6; z: 60; width: says.implicitWidth + 20; height: 30; radius: 7
        color: RcpLook.bg; border.width: 1; border.color: RcpLook.line
        Txt { id: says; x: 10; height: parent.height; px: 13; color: Rink.strong; text: tool.tip }
    }
}
