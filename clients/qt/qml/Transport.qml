import QtQuick
import Ovdj.Core

// The buttons that play the set list's chosen lane, the same in both its views (#164).
Row {
    id: bar
    property string name // before its buttons' names
    required property var player
    property bool room: true // for how long it is, too
    height: 40; spacing: 2
    component Tip: Rectangle {
        property bool on: false
        property string text
        visible: on
        anchors.horizontalCenter: parent.horizontalCenter; anchors.top: parent.bottom; anchors.topMargin: 6
        width: says.implicitWidth + 20; height: 28; radius: 8
        color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line
        Txt { id: says; anchors.centerIn: parent; text: parent.text; px: 13; color: Rink.strong }
    }
    component Go: Item {
        id: go
        property alias icon: sign.name
        property string tip
        signal clicked()
        width: 36; height: 40; opacity: enabled ? 1 : .4
        enabled: !!bar.player.at && !bar.player.live
        Rectangle { anchors.centerIn: parent; width: 34; height: 34; radius: 8; color: on.containsMouse ? Rink.line : "transparent" }
        OvcpIcon { id: sign; anchors.centerIn: parent; size: 18; stroke: 2; color: on.containsMouse ? Rink.strong : Rink.ink }
        MouseArea { id: on; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: go.clicked() }
        Tip { on: on.containsMouse; text: go.tip }
    }
    Go { objectName: bar.name + "-first"; icon: "M6 5v14M19 5l-9 7 9 7z"; tip: qsTr("To the start (Home)"); onClicked: bar.player.toStart() }
    Go { objectName: bar.name + "-prev"; icon: "M20 12H9M13 7l-5 5 5 5M4 5v14"; tip: qsTr("To the song before"); onClicked: bar.player.jump(-1) }
    Rectangle {
        id: main
        objectName: bar.name + "-play"
        readonly property bool sounds: bar.player.live ? !bar.player.lane.paused : bar.player.going
        property string text: sounds ? qsTr("Pause") : qsTr("Play")
        width: 52; height: 40; radius: 20
        enabled: bar.player.live || !!bar.player.at; opacity: enabled ? 1 : .4
        color: go1.containsMouse ? Rink.mix(Rink.acc, Rink.strong, .85) : Rink.acc
        OvcpIcon { anchors.centerIn: parent; size: 20; stroke: 2.4; name: main.sounds ? "M8 5v14M16 5v14" : "M8 5l11 7-11 7z"; color: Rink.accInk }
        MouseArea { id: go1; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: bar.player.playPause() }
        Tip { on: go1.containsMouse; text: main.sounds ? qsTr("Pause (Space)") : qsTr("Play from the line (Space)") }
    }
    Go { objectName: bar.name + "-stop"; icon: "M7 7h10v10H7z"; tip: qsTr("Stop, and back to the start"); onClicked: bar.player.stop() }
    Go { objectName: bar.name + "-next"; icon: "M4 12h11M11 7l5 5-5 5M20 5v14"; tip: qsTr("To the next song"); onClicked: bar.player.jump(1) }
    Txt { objectName: bar.name + "-time"; leftPadding: 10; height: 40; px: 18; num: true; font.weight: Font.Bold; color: Rink.strong; visible: !!bar.player.at && !bar.player.live; text: Util.fmt1(bar.player.clock.at) }
    Txt { height: 40; px: 13; num: true; color: Rink.mute; visible: !!bar.player.at && !bar.player.live && bar.room; text: " / " + Util.fmt(bar.player.clock.of) }
}
