import QtQuick
import Ovdj.Core

// The box is gone (#404): over every view, what this computer can play itself, what it plays, and that the box is back.
Rectangle {
    id: bar
    objectName: "local-bar"
    readonly property bool on: LocalPlay.plays !== "" && !LocalPlay.trying
    visible: LocalPlay.offered || on
    width: Math.min(row.implicitWidth + 40, parent.width - 40); height: row.height + 24; radius: 10
    // red while the sound does not go through the box, as nothing else on the screen is true then
    color: LocalPlay.back ? "#cfe8c9" : on ? "#b3372e" : "#e8dcb3"
    border.width: 2; border.color: Qt.darker(color, 1.25)
    readonly property color ink: on && !LocalPlay.back ? "white" : "#2e2717"

    MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onWheel: w => w.accepted = true } // nothing under it is pressed through it

    component Press: OvcpPress {
        property string text
        property bool strong: false
        radius: 8; width: pt.implicitWidth + 32; height: 44
        Rectangle { anchors.fill: parent; radius: 8; color: parent.strong ? bar.ink : "transparent"; border.color: bar.ink; border.width: 1.5 }
        Text { id: pt; anchors.centerIn: parent; text: parent.text; textFormat: Text.PlainText; color: parent.strong ? bar.color : bar.ink
               font.family: OvcpLook.font; font.pixelSize: 17; font.weight: Font.Bold }
    }

    Row {
        id: row
        anchors.centerIn: parent; spacing: 12
        Column {
            anchors.verticalCenter: parent.verticalCenter; spacing: 2
            width: Math.min(Math.max(head.implicitWidth, more.implicitWidth), bar.parent.width - 520)
            Text { id: head; objectName: "local-head"; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; color: bar.ink
                   font.family: OvcpLook.font; font.pixelSize: 18; font.weight: Font.Bold
                   text: LocalPlay.back ? qsTr("%1 is back. This computer still plays %2").arg(Names.engine).arg(LocalPlay.song)
                       : bar.on ? qsTr("THIS COMPUTER PLAYS: %1").arg(LocalPlay.song)
                       : qsTr("%1 has been gone for %2. Play locally?").arg(Names.engine).arg(LocalPlay.gone) }
            Text { id: more; objectName: "local-more"; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; color: bar.ink
                   font.family: OvcpLook.font; font.pixelSize: 14
                   text: LocalPlay.back ? qsTr("Stop it here when it suits, then go on as usual.")
                       : LocalPlay.error ? LocalPlay.error
                       : bar.on ? qsTr("Not through %1, which has been gone for %2.").arg(Names.engine).arg(LocalPlay.gone)
                       : qsTr("Is there still music in the arena? Then only the network is gone, and Engine plays on.") }
        }
        Press { objectName: "local-break"; visible: !LocalPlay.back && LocalPlay.breaks.length > 0; strong: !bar.on; text: LocalPlay.plays === "break" ? qsTr("Next song") : qsTr("Break music")
                onTapped: LocalPlay.playBreak() }
        Press { objectName: "local-goal"; visible: !LocalPlay.back && !!LocalPlay.goal.name; strong: !bar.on; text: qsTr("Goal song"); onTapped: LocalPlay.playGoal() }
        Press { objectName: "local-stop"; visible: bar.on; strong: true; text: LocalPlay.back ? qsTr("Stop it here") : qsTr("Stop"); onTapped: LocalPlay.stop() }
    }
}
