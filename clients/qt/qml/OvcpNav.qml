import QtQuick
import Ovdj.Core

// The menu beside every view, and how the arena's sound is.
Rectangle {
    id: nav
    property string view
    property bool under: false // on a page under the chosen one, which a press goes back to
    signal go(string view)
    width: 92
    color: OvcpLook.navbg
    Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: OvcpLook.line }
    Column {
        y: 14; anchors.horizontalCenter: parent.horizontalCenter; spacing: 6
        Repeater {
            model: [["in-game", qsTr("In-game"), "ingame"], ["planning", qsTr("Set list"), "planning"], ["tracks", qsTr("Media"), "tracks"], ["mixer", qsTr("Mixer"), "mixer"], ["automation", qsTr("Automation & Alerts"), "automation"],
                    ["sessions", qsTr("Sessions"), "sessions"], ["settings", qsTr("Setup"), "setup"]].filter(m => !Ovcp.limited || m[0] === "in-game" || m[0] === "settings") // what the role may not do is not shown (#846)
            Rectangle {
                required property var modelData
                readonly property bool on: modelData[0] === nav.view
                objectName: "ovcp-nav-" + modelData[0]
                property string text: modelData[1]
                width: 72; height: 66; radius: 9
                color: on ? OvcpLook.navon : "transparent"
                Column {
                    anchors.centerIn: parent; spacing: 6
                    OvcpIcon { name: modelData[2]; size: 24; color: parent.parent.on ? OvcpLook.acc : OvcpLook.navtext; anchors.horizontalCenter: parent.horizontalCenter }
                    Text { text: modelData[1]; color: parent.parent.on ? OvcpLook.acc : OvcpLook.navtext; font.family: OvcpLook.font; font.pixelSize: modelData[0] === "automation" || modelData[1].length > 11 ? 12 : 14; lineHeight: .9; wrapMode: Text.WordWrap
                           width: 70; horizontalAlignment: Text.AlignHCenter; anchors.horizontalCenter: parent.horizontalCenter }
                }
                // a bus is muted, or the master is down: seen from every page (#322)
                Rectangle { objectName: "ovcp-nav-muted"; visible: modelData[0] === "mixer" && OvcpGame.mixer.muted; x: 46; y: 8; width: 11; height: 11; radius: 6; color: OvcpLook.danger; border.width: 2; border.color: OvcpLook.navbg }
                Hit { space: false; onClicked: if (!parent.on || nav.under) nav.go(modelData[0]) }
            }
        }
    }
    Column {
        anchors.bottom: parent.bottom; anchors.bottomMargin: 16; anchors.horizontalCenter: parent.horizontalCenter; spacing: 2
        Text { text: qsTr("Arena sound"); color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 13; anchors.horizontalCenter: parent.horizontalCenter }
        Text { objectName: "ovcp-soundstate"; text: OvcpGame.sound.state || "–"; anchors.horizontalCenter: parent.horizontalCenter
               color: OvcpGame.sound.bad ? OvcpLook.danger : OvcpGame.sound.standby ? OvcpLook.yellow : OvcpGame.sound.ok ? OvcpLook.ok : OvcpLook.mute
               font.family: OvcpLook.font; font.pixelSize: 13; font.weight: Font.DemiBold }
    }
}
