import QtQuick
import Ovdj.Core

// Where the show is (#453), in the scoreboard's place: "Match 2 of 4". A press shows the card, to go back or past a match.
Rectangle {
    id: tab
    objectName: "ovcp-match"
    readonly property var card: OvcpGame.card
    readonly property var is: (card.matches || [])[(card.now || 0) - 1] || null
    property bool open: false
    signal pressed()
    property string text: words.text + (who.text ? " " + who.text : "")
    height: 32; width: Math.max(300, row.implicitWidth + 44); radius: 9
    color: OvcpLook.menu; border.color: OvcpLook.line
    Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: 10; color: parent.color } // square bottom
    Row {
        id: row
        anchors.centerIn: parent; spacing: 14
        Text { id: words; objectName: "ovcp-match-now"; anchors.verticalCenter: parent.verticalCenter; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 16; font.weight: Font.DemiBold
               text: tab.is ? qsTr("Match %1 of %2").arg(tab.is.n).arg(tab.card.count) : qsTr("No match on the card yet") }
        Text { id: who; objectName: "ovcp-match-who"; visible: text !== ""; anchors.verticalCenter: parent.verticalCenter; width: Math.min(implicitWidth, 420); elide: Text.ElideRight; textFormat: Text.PlainText; color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 15
               text: tab.is ? tab.is.own || tab.is.people.map(p => p.name).join(" – ") : "" }
        OvcpIcon { name: tab.open ? "M7 10l5 5 5-5" : "M7 14l5-5 5 5"; size: 16; color: OvcpLook.mute; anchors.verticalCenter: parent.verticalCenter }
    }
    Hit { space: false; onClicked: tab.pressed() }
}
