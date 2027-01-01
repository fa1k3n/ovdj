import QtQuick
import Ovdj.Core

// "Am I ready?" on In-game (#401), beside "Nothing playing" before the game: what to look at, or one green line. It is not there while
// anything plays, nor once the game goes on. Its × closes it (#823) until
// another game or session, or until there is something new to look at.
Rectangle {
    id: card
    signal go(string view)
    readonly property bool ready: GameCheck.is === "ok"
    readonly property color tone: ready ? OvcpLook.ok : GameCheck.is === "bad" ? OvcpLook.danger : OvcpLook.yellow
    height: ready ? 60 : 86; radius: 12
    color: Rink.mix(tone, OvcpLook.bg, .11); border.width: 1.5; border.color: tone
    component Press: OvcpPress {
        id: p
        property string text
        property bool main: false
        width: lab.implicitWidth + 36; height: 44; radius: 10
        anchors.verticalCenter: parent.verticalCenter
        Rectangle { anchors.fill: parent; radius: 10; color: p.main ? OvcpLook.acc : OvcpLook.panel2; border.width: p.main ? 0 : 1; border.color: OvcpLook.line }
        Text { id: lab; anchors.centerIn: parent; text: p.text; color: p.main ? OvcpLook.onacc : OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 16; font.weight: Font.DemiBold }
    }
    CheckMark { id: mark; x: 18; anchors.verticalCenter: parent.verticalCenter; is: GameCheck.is; size: card.ready ? 24 : 32 }
    Column {
        anchors.left: mark.right; anchors.leftMargin: 14; anchors.right: keys.left; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter; spacing: 3
        Text { objectName: "check-card-title"; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: card.ready ? 17 : 19; font.weight: Font.Bold
               text: card.ready || !GameCheck.game ? GameCheck.title : qsTr("Before the game: %1").arg(GameCheck.title) }
        Text { objectName: "check-card-brief"; visible: !card.ready; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15; text: GameCheck.brief }
    }
    Row {
        id: keys
        anchors.right: parent.right; anchors.rightMargin: 14; height: parent.height; spacing: 8
        Press { objectName: "check-card-test"; visible: card.ready; text: qsTr("Test sound"); onTapped: { GameCheck.open = "sound"; card.go("check") } }
        Press { objectName: "check-card-look"; main: !card.ready; text: card.ready ? qsTr("See") : qsTr("Look"); onTapped: { GameCheck.open = ""; card.go("check") } }
        OvcpPress {
            id: shut
            objectName: "check-card-close"
            width: 44; height: 44; radius: 10; anchors.verticalCenter: parent.verticalCenter
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Close"); Accessible.onPressAction: tapped()
            OvcpIcon { anchors.centerIn: parent; size: 16; stroke: 2.4; name: "M6 6l12 12M18 6L6 18"; color: over.hovered ? OvcpLook.text : OvcpLook.mute }
            HoverHandler { id: over }
            HoverTip { shown: over.hovered && !shut.pressed; text: qsTr("Close") }
            onTapped: GameCheck.close()
        }
    }
}
