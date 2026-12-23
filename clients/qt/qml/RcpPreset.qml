import QtQuick
import Ovdj.Core

// A sound-effect pad (DC-25): one sound, played alongside; a tap while it plays stops it.
RcpPress {
    id: pp
    required property string addr
    required property string name
    required property string song
    required property bool playing
    required property bool empty
    required property string icon
    required property string color
    required property string len
    objectName: "rcp-preset-" + addr
    key: "pad:" + addr
    radius: 10
    property string text: name
    opacity: empty ? 0.55 : 1
    onTapped: RcpGame.tapPreset(addr)

    Rectangle {
        anchors.fill: parent; radius: 10; clip: true
        color: RcpLook.panel
        border.color: pp.playing ? RcpLook.home : RcpLook.line; border.width: pp.playing ? 2 : 1.5
        Rectangle {
            visible: pp.playing
            x: 1; y: 1; height: parent.height - 2; radius: 9
            width: (parent.width - 2) * (RcpGame.tick, RcpGame.fill(pp.addr))
            color: Qt.rgba(240 / 255, 160 / 255, 80 / 255, .38)
        }
    }
    Row {
        anchors.left: parent.left; anchors.leftMargin: 12; anchors.right: parent.right; anchors.rightMargin: 8
        anchors.verticalCenter: parent.verticalCenter
        spacing: 10
        RcpIcon { name: pp.icon; color: RcpLook.tok(pp.color); size: 22; anchors.verticalCenter: parent.verticalCenter }
        Column {
            width: parent.width - 32
            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: pp.name; color: RcpLook.text
                   font.family: RcpLook.font; font.pixelSize: RcpLook.ppadName; font.weight: Font.Bold }
            Text { text: pp.playing ? (RcpGame.tick, RcpGame.leftText(pp.addr, qsTr("PLAYING"))) : pp.len
                   color: pp.playing ? RcpLook.presetPlaying : RcpLook.mute
                   font.family: RcpLook.font; font.pixelSize: Math.round(RcpLook.ppadLen); font.weight: pp.playing ? Font.Bold : Font.Medium }
        }
    }
}
