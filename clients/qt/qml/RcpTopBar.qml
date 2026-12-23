import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// The bar over every view, as In-game's approved mockups: the date and time, the server, full screen.
Rectangle {
    id: bar
    // In-game: the landscape rises behind it. The score is In-game's alone, in the Game sheet's strip (#168)
    property bool open: false
    height: 70
    // Esc closes the sliders first, and only then stops the arena's music (#215)
    function escaped() { const was = mix.visible; mix.close(); return was }
    color: open ? "transparent" : RcpLook.bar
    Rectangle { visible: !bar.open; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: RcpLook.line }
    Row {
        id: brand
        x: 22; anchors.verticalCenter: parent.verticalCenter; spacing: 14
        Image { source: "qrc:/assets/ovdj-256.png"; width: 48; height: 48; smooth: true; mipmap: true }
        Column {
            anchors.verticalCenter: parent.verticalCenter
            Text { text: Names.product; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 21; font.weight: Font.Bold }
            Text { text: Names.longName; color: RcpLook.acc; font.family: RcpLook.font; font.pixelSize: 14; font.weight: Font.Medium }
        }
    }
    // what the server warns of (#218), in the room between the name and the clock, so that it covers nothing; a press closes it
    Rectangle {
        objectName: "rcp-warning"
        property string text: RcpGame.warning
        readonly property real room: tools.x - brand.x - brand.width - 48
        visible: text !== ""
        x: brand.x + brand.width + 24 + (room - width) / 2; anchors.verticalCenter: parent.verticalCenter
        width: Math.min(room, warned.implicitWidth + 62); height: 46; radius: 10
        color: shut.containsMouse ? RcpLook.navon : RcpLook.menu; border.width: 1.5; border.color: RcpLook.yellow
        Text { x: 14; anchors.verticalCenter: parent.verticalCenter; text: "!"; color: RcpLook.yellow; font.family: RcpLook.font; font.pixelSize: 20; font.weight: Font.Bold }
        Text { id: warned; x: 30; width: parent.width - 62; height: parent.height; verticalAlignment: Text.AlignVCenter; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight
               textFormat: Text.PlainText; text: parent.text; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 14; font.weight: Font.Medium; lineHeight: .95 }
        RcpIcon { anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; size: 16; stroke: 2.4; name: "M6 6l12 12M18 6L6 18"; color: RcpLook.mute }
        MouseArea { id: shut; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: RcpGame.closeWarning() }
    }
    Row {
        id: tools
        anchors.right: parent.right; anchors.rightMargin: 22; anchors.verticalCenter: parent.verticalCenter
        spacing: bar.width < 1400 ? 14 : 22
        // what is in the headphones (#90), from every view; a press: silence
        Rectangle {
            objectName: "headphones-now"
            property string text: heard.text
            visible: !!RcpGame.headphones.clip
            width: Math.min(bar.width < 1200 ? 200 : 300, heard.implicitWidth + 50); height: 32; radius: 16; anchors.verticalCenter: parent.verticalCenter
            color: hush.containsMouse ? RcpLook.navon : "transparent"; border.width: 1; border.color: RcpLook.acc
            RcpIcon { x: 10; anchors.verticalCenter: parent.verticalCenter; size: 18; stroke: 2; name: "M7 7h10v10H7z"; color: RcpLook.acc }
            Text { id: heard; x: 36; width: parent.width - 50; height: parent.height; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; textFormat: Text.PlainText
                   text: RcpGame.headphones.clip ? RcpViews.songTitle(RcpGame.headphones.clip) : ""; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 14; font.weight: Font.Medium }
            MouseArea { id: hush; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: RcpGame.stopHearing() }
        }
        // the headphones button (#215): while it is on a press of Play, a shortcut or a song is heard here alone
        RcpPress {
            objectName: "headphones-listen"
            readonly property bool on: RcpGame.listening
            visible: !!RcpGame.headphones.lane
            radius: 17; height: 34; width: on ? told.x + told.implicitWidth + 14 : 34; anchors.verticalCenter: parent.verticalCenter
            property string text: on ? qsTr("Listening") : qsTr("Listen in the headphones")
            onTapped: RcpGame.setListening(!on)
            Rectangle { anchors.fill: parent; radius: 17; color: parent.on ? RcpLook.pfl : lh.hovered ? RcpLook.navon : "transparent"; border.width: 1; border.color: RcpLook.pfl }
            HoverHandler { id: lh }
            RcpIcon { x: 7; anchors.verticalCenter: parent.verticalCenter; size: 20; stroke: 2; name: "headphones"; color: parent.on ? RcpLook.onpfl : RcpLook.pfl }
            Text { id: told; visible: parent.on; x: 34; anchors.verticalCenter: parent.verticalCenter; text: qsTr("HEADPHONES ONLY"); color: RcpLook.onpfl; font.family: RcpLook.font; font.pixelSize: 14; font.weight: Font.Bold }
        }
        // their level, and how much of the arena is in them
        RcpPress {
            objectName: "headphones-mix"
            visible: !!RcpGame.headphones.lane
            radius: 8; width: 34; height: 34; anchors.verticalCenter: parent.verticalCenter
            property string text: qsTr("The headphones' sound")
            onTapped: mix.visible ? mix.close() : mix.open()
            Rectangle { anchors.fill: parent; radius: 8; color: mh.hovered || mix.visible ? RcpLook.navon : "transparent" }
            HoverHandler { id: mh }
            RcpIcon { anchors.centerIn: parent; size: 22; color: RcpLook.navtext; name: "setup" }

            Popup {
                id: mix
                y: 42; x: parent.width - width; width: 340; padding: 16
                closePolicy: Popup.CloseOnPressOutsideParent
                background: Rectangle { radius: 10; color: RcpLook.bg; border.width: 1; border.color: RcpLook.line }
                contentItem: Column {
                    spacing: 10
                    Txt { text: qsTr("Headphones"); px: 15; font.weight: Font.Bold; color: Rink.strong }
                    Item { width: parent.width; height: 38
                        Txt { height: 38; text: qsTr("Volume"); px: 14; color: Rink.ink }
                        Slide { anchors.right: parent.right; name: "headphones-level"; span: 170; at: RcpGame.headphones.level || 0; onTo: x => RcpGame.setEarLevel(x) } }
                    Item { width: parent.width; height: 38
                        Txt { height: 38; text: qsTr("Arena"); px: 14; color: Rink.ink }
                        Slide { anchors.right: parent.right; name: "headphones-blend"; span: 170; at: RcpGame.headphones.blend || 0; onTo: x => RcpGame.setEarBlend(x) } }
                    Txt { objectName: "headphones-blend-says"; width: parent.width; wrapMode: Text.Wrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                          readonly property real b: RcpGame.headphones.blend || 0
                          text: b === 0 ? qsTr("Only what you listen to") : b === 1 ? qsTr("Only what the arena hears") : qsTr("What you listen to, with %1 % of what the arena hears").arg(Math.round(b * 100)) }
                }
            }
        }
        Text { id: today; color: RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 15; anchors.verticalCenter: parent.verticalCenter
               text: (RcpGame.tick, new Date().toLocaleString(Qt.locale(), qsTr("ddd MMM d, HH:mm"))) }
        Row {
            spacing: 7; anchors.verticalCenter: parent.verticalCenter
            Rectangle { width: 8; height: 8; radius: 4; anchors.verticalCenter: parent.verticalCenter
                        color: RcpGame.up ? RcpLook.ok : "transparent"; border.color: RcpGame.up ? RcpLook.ok : RcpLook.mute; border.width: 1.5 }
            Text { objectName: "rcp-conn"; text: RcpGame.up ? qsTr("Connected") : Rcp.access === "none" ? qsTr("Not paired") : RcpGame.wasUp ? qsTr("Offline") : qsTr("Connecting…")
                   color: RcpGame.up ? RcpLook.ok : RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 15; font.weight: Font.DemiBold }
        }
        // F11 does the same (DC-57)
        RcpPress {
            objectName: "full-screen"
            key: "fullscreen"; radius: 8
            width: 34; height: 34; anchors.verticalCenter: parent.verticalCenter
            property string text: AppSettings.fullScreen ? qsTr("Leave full screen") : qsTr("Full screen")
            onTapped: AppSettings.fullScreen = !AppSettings.fullScreen
            Rectangle { anchors.fill: parent; radius: 8; color: fh.hovered ? RcpLook.navon : "transparent" }
            HoverHandler { id: fh }
            RcpIcon { anchors.centerIn: parent; size: 20; color: RcpLook.navtext; name: AppSettings.fullScreen ? "window" : "fullscreen" }
        }
    }
}
