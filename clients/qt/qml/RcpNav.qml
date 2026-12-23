import QtQuick
import Ovdj.Core

// The menu beside every view, and how the arena's sound is.
Rectangle {
    id: nav
    property string view
    signal go(string view)
    width: 92
    color: RcpLook.navbg
    Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: RcpLook.line }
    Column {
        y: 14; anchors.horizontalCenter: parent.horizontalCenter; spacing: 6
        Repeater {
            model: [["in-game", qsTr("In-game"), "ingame"], ["planning", qsTr("Set list"), "planning"], ["tracks", qsTr("Media"), "tracks"],
                    ["sessions", qsTr("Sessions"), "sessions"], ["gametype", qsTr("Game type"), "flag"], ["settings", qsTr("Setup"), "setup"]]
            Rectangle {
                required property var modelData
                readonly property bool on: modelData[0] === nav.view
                objectName: "rcp-nav-" + modelData[0]
                property string text: modelData[1]
                width: 72; height: 66; radius: 9
                color: on ? RcpLook.navon : "transparent"
                Column {
                    anchors.centerIn: parent; spacing: 6
                    RcpIcon { name: modelData[2]; size: 24; color: parent.parent.on ? RcpLook.acc : RcpLook.navtext; anchors.horizontalCenter: parent.horizontalCenter }
                    Text { text: modelData[1]; color: parent.parent.on ? RcpLook.acc : RcpLook.navtext; font.family: RcpLook.font; font.pixelSize: 14
                           anchors.horizontalCenter: parent.horizontalCenter }
                }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: if (!parent.on) nav.go(modelData[0]) }
            }
        }
    }
    Column {
        anchors.bottom: parent.bottom; anchors.bottomMargin: 16; anchors.horizontalCenter: parent.horizontalCenter; spacing: 2
        Text { text: qsTr("Arena sound"); color: RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 13; anchors.horizontalCenter: parent.horizontalCenter }
        Text { objectName: "rcp-soundstate"; text: RcpGame.sound.state || "–"; anchors.horizontalCenter: parent.horizontalCenter
               color: RcpGame.sound.bad ? RcpLook.danger : RcpGame.sound.standby ? RcpLook.yellow : RcpGame.sound.ok ? RcpLook.ok : RcpLook.mute
               font.family: RcpLook.font; font.pixelSize: 13; font.weight: Font.DemiBold }
    }
}
