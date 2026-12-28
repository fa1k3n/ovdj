import QtQuick
import Ovdj.Core

// What the shortcuts Next match and Someone else say (#453), inside their button: who comes after this match, or that the card is done.
Item {
    id: f
    property string kind
    property string icon
    property string color
    property string name // its own, when it has one
    property string sid
    readonly property bool goes: kind === "nextmatch"
    readonly property var next: OvcpGame.card.next || ({})
    readonly property var people: goes ? next.people || [] : []
    readonly property bool done: goes && !next.n
    readonly property bool low: height < 84
    readonly property string title: !goes ? name || qsTr("Someone else") : done ? qsTr("The card is done") : next.own || people.map(p => p.name).join(" – ") || next.name
    OvcpIcon { x: 14; y: f.low ? (f.height - height) / 2 : 12; name: f.icon; size: f.low ? 22 : 28; color: f.done ? OvcpLook.mute : f.color ? OvcpLook.tok(f.color) : OvcpLook.text }
    Row {
        visible: !f.low && f.width > 260 && AppSettings.covers
        anchors.right: parent.right; anchors.rightMargin: 12; y: 11; spacing: 7
        Repeater {
            model: f.people.slice(0, 4)
            Rectangle {
                required property var modelData
                visible: modelData.clip !== ""
                width: 46; height: 46; radius: 9; color: OvcpLook.tok(modelData.color)
                OvcpCover { anchors.centerIn: parent; side: 42; radius: 7; song: parent.modelData.clip }
            }
        }
    }
    Column {
        anchors.left: parent.left; anchors.leftMargin: f.low ? 48 : 14; anchors.right: parent.right; anchors.rightMargin: 12
        anchors.bottom: parent.bottom; anchors.bottomMargin: f.low ? (f.height - height) / 2 : 11
        spacing: 1
        Text { visible: f.goes && !f.low; text: (f.name || qsTr("Next match")).toUpperCase(); textFormat: Text.PlainText; color: f.done ? OvcpLook.mute : OvcpLook.acc
               width: parent.width; elide: Text.ElideRight; font.family: OvcpLook.font; font.pixelSize: 12; font.weight: Font.Bold; font.letterSpacing: 1 }
        Text { objectName: "ovcp-" + f.sid + "-title"; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: f.title; color: f.done ? OvcpLook.mute : OvcpLook.text
               font.family: OvcpLook.font; font.pixelSize: OvcpLook.padName - (f.low ? 6 : 2); font.weight: Font.Bold }
        Text { objectName: "ovcp-" + f.sid + "-under"; visible: !f.done; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; color: OvcpLook.mute
               text: f.goes ? qsTr("Match %1 of %2").arg(f.next.n || 0).arg(OvcpGame.card.count || 0) : qsTr("Everyone on the card"); font.family: OvcpLook.font; font.pixelSize: OvcpLook.padTrack - (f.low ? 2 : 0); font.weight: Font.Medium }
    }
}
