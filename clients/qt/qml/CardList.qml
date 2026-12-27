import QtQuick
import Ovdj.Core

// The card in In-game (#453), over the strip at the bottom: a press on a match is that it is now. What plays, plays on.
Item {
    id: v
    property bool shown: false
    property real under: 40 // so far from the bottom
    signal closed()
    visible: shown
    MouseArea { anchors.fill: parent; onClicked: v.closed() }
    Rectangle {
        objectName: "match-list"
        anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; anchors.bottomMargin: v.under
        width: Math.min(560, parent.width - 40); height: Math.min(all.contentHeight + 16, parent.height - v.under - 20); radius: 12; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
        MouseArea { anchors.fill: parent }
        Flickable {
            id: all
            anchors.fill: parent; anchors.margins: 8; contentHeight: col.height; clip: true; boundsBehavior: Flickable.StopAtBounds
            Column {
                id: col
                width: parent.width; spacing: 6
                Repeater {
                    model: OvcpGame.card.matches || []
                    Rectangle {
                        id: m
                        required property var modelData
                        objectName: "match-go-" + modelData.n
                        property string text: modelData.name
                        width: col.width; height: 54; radius: 9; color: over.containsMouse ? OvcpLook.panel2 : "transparent"; border.width: 1; border.color: modelData.now ? OvcpLook.home : OvcpLook.line
                        Text { x: 16; anchors.verticalCenter: parent.verticalCenter; text: m.modelData.n; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 22; font.weight: Font.Bold }
                        Column {
                            x: 54; width: parent.width - x - 90; anchors.verticalCenter: parent.verticalCenter
                            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: m.modelData.people.map(p => p.name).join(" – ") || qsTr("Nobody yet"); color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 17; font.weight: Font.DemiBold }
                            Text { visible: m.modelData.own !== ""; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: m.modelData.own; color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 13 }
                        }
                        Text { anchors.right: parent.right; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter; text: (m.modelData.now ? qsTr("Now") : m.modelData.done ? qsTr("Done") : "").toUpperCase()
                               color: m.modelData.now ? OvcpLook.home : OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 12; font.weight: Font.Bold; font.letterSpacing: 1 }
                        Hit { id: over; space: false; onClicked: { const n = m.modelData.n; v.closed(); OvcpGame.goMatch(n) } }
                    }
                }
                Text { visible: !(OvcpGame.card.matches || []).length; width: parent.width - 20; x: 10; wrapMode: Text.WordWrap; text: qsTr("The card is made in Set list, under Card."); color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 15 }
            }
        }
    }
}
