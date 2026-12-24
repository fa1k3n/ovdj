import QtQuick
import Ovdj.Core

// One of a lane's switches (plays on by itself, shuffle, repeat, what Stop does), in the Set list's covers and its timeline alike (#151).
Rectangle {
    id: mode
    property string addr
    property string flag
    property bool on
    property alias icon: pic.name
    property string says // what it does, under the mouse as that of the headphones (#317)
    readonly property alias over: hand.containsMouse
    width: 20; height: 18; radius: 5
    color: on ? Rink.mix(Rink.acc, Rink.panel, .35) : over ? Rink.line : "transparent"
    border.width: 1; border.color: on ? Rink.acc : Rink.mix(Rink.mute, Rink.panel, .35)
    OvcpIcon { id: pic; anchors.centerIn: parent; size: 13; color: mode.on ? Rink.strong : Rink.mute }
    MouseArea { id: hand; anchors.fill: parent; anchors.margins: -3; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: GameTypes.setFlag(mode.addr, mode.flag, !mode.on) }
    HoverTip { shown: mode.over; text: mode.says }
}
