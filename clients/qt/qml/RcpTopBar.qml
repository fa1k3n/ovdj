import QtQuick
import Puckspin.Core

// The bar over every view, as In-game's approved mockups: the match, the date and time, the server, full screen.
Rectangle {
    id: bar
    readonly property bool offline: !RcpGame.up
    // In-game: the landscape rises behind it, and the score is in the Game sheet's strip
    property bool open: false
    height: 70
    color: open ? "transparent" : RcpLook.bar
    Rectangle { visible: !bar.open; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: RcpLook.line }
    Row {
        x: 22; anchors.verticalCenter: parent.verticalCenter; spacing: 14
        Image { source: "qrc:/assets/puckspin-256.png"; width: 48; height: 48; smooth: true; mipmap: true }
        Column {
            anchors.verticalCenter: parent.verticalCenter
            Text { text: "Puckspin"; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 21; font.weight: Font.Bold }
            Text { text: "Hockey music planner"; color: RcpLook.acc; font.family: RcpLook.font; font.pixelSize: 14; font.weight: Font.Medium }
        }
    }
    Loader { active: !bar.open; anchors.horizontalCenter: parent.horizontalCenter; sourceComponent: Component { RcpScore { height: 70; opacity: bar.offline ? .35 : 1; enabled: !bar.offline } } }
    Row {
        anchors.right: parent.right; anchors.rightMargin: 22; anchors.verticalCenter: parent.verticalCenter
        spacing: bar.width < 1400 ? 14 : 22
        Text { id: today; color: RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 15; anchors.verticalCenter: parent.verticalCenter
               text: (RcpGame.tick, Qt.formatDateTime(new Date(), "ddd MMM d, HH:mm")) }
        Row {
            spacing: 7; anchors.verticalCenter: parent.verticalCenter
            Rectangle { width: 8; height: 8; radius: 4; anchors.verticalCenter: parent.verticalCenter
                        color: RcpGame.up ? RcpLook.ok : "transparent"; border.color: RcpGame.up ? RcpLook.ok : RcpLook.mute; border.width: 1.5 }
            Text { objectName: "rcp-conn"; text: RcpGame.up ? "Connected" : RcpGame.wasUp ? "Offline" : "Connecting…"
                   color: RcpGame.up ? RcpLook.ok : RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 15; font.weight: Font.DemiBold }
        }
        // F11 does the same (DC-57)
        RcpPress {
            objectName: "full-screen"
            key: "fullscreen"; radius: 8
            width: 34; height: 34; anchors.verticalCenter: parent.verticalCenter
            property string text: AppSettings.fullScreen ? "Leave full screen" : "Full screen"
            onTapped: AppSettings.fullScreen = !AppSettings.fullScreen
            Rectangle { anchors.fill: parent; radius: 8; color: fh.hovered ? RcpLook.navon : "transparent" }
            HoverHandler { id: fh }
            RcpIcon { anchors.centerIn: parent; size: 20; color: RcpLook.navtext; name: AppSettings.fullScreen ? "window" : "fullscreen" }
        }
    }
}
