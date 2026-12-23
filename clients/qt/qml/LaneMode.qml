import QtQuick
import QtQuick.Shapes
import Puckspin.Core

// One of a lane's switches (plays on by itself, shuffle, repeat, what Stop does), in the Set list's covers and its timeline alike (#151).
Rectangle {
    id: mode
    property string addr
    property string flag
    property bool on
    property alias icon: pic.name
    readonly property alias over: hand.containsMouse
    width: 20; height: 18; radius: 5
    color: on ? Rink.mix(Rink.acc, Rink.panel, .35) : over ? Rink.line : "transparent"
    border.width: 1; border.color: on ? Rink.acc : Rink.mix(Rink.mute, Rink.panel, .35)
    RcpIcon { id: pic; anchors.centerIn: parent; size: 13; renderer: Shape.GeometryRenderer; color: mode.on ? Rink.strong : Rink.mute }
    MouseArea { id: hand; anchors.fill: parent; anchors.margins: -3; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: GameTypes.setFlag(mode.addr, mode.flag, !mode.on) }
}
