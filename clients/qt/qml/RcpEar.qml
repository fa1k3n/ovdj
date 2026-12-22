import QtQuick
import Puckspin.Core

// The headphones button (#90) of a shortcut, a song or a transition: it is heard in the operator's headphones, and by nobody in
// the arena; again: silence. Not there when the venue has no headphones.
Rectangle {
    id: ear
    property bool on: false
    property bool shown: true
    property string text: on ? qsTr("Stop listening") : qsTr("Listen in the headphones")
    readonly property alias hovered: over.containsMouse
    signal clicked()
    visible: shown && !!RcpGame.headphones.lane
    width: 30; height: 30; radius: height / 2
    color: on ? Rink.acc : over.containsMouse ? Rink.line : Rink.panel
    border.width: 1; border.color: on ? Rink.acc : Rink.mix(Rink.acc, Rink.panel, .5)
    RcpIcon { anchors.centerIn: parent; size: Math.round(ear.height * .58); stroke: 2; name: "headphones"; color: ear.on ? Rink.accInk : over.containsMouse ? Rink.strong : Rink.ink }
    MouseArea { id: over; anchors.fill: parent; anchors.margins: -3; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: ear.clicked() }
}
