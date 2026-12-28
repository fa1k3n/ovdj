import QtQuick
import QtQuick.Controls
import Ovdj.Core

// The songs that are not found (#401), each with its shortcut and why.
CheckDialog {
    id: box
    signal shows(string lane)
    named: "check-songs"
    title: GameCheck.missing.length === 1 ? qsTr("1 song is not found") : qsTr("%1 songs are not found").arg(GameCheck.missing.length)
    says: qsTr("They are skipped in the game. A shortcut with no other song is silent.")
    Repeater {
        model: GameCheck.missing
        Rectangle {
            id: one
            required property var modelData
            required property int index
            width: box.inner; height: 86; radius: 10; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
            CheckMark { id: mark; x: 14; anchors.verticalCenter: parent.verticalCenter; size: 22; is: one.modelData.silent ? "bad" : "warn" }
            Column {
                anchors.left: mark.right; anchors.leftMargin: 14; anchors.right: show.left; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter; spacing: 1
                Row { width: parent.width; spacing: 8
                    Txt { id: name; objectName: "check-song-" + one.index; width: Math.min(implicitWidth, parent.width * .65); px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: one.modelData.title }
                    Txt { width: parent.width - name.width - 8; px: 14; color: Rink.mute; text: one.modelData.artist; anchors.baseline: name.baseline } }
                Txt { objectName: "check-song-where-" + one.index; width: parent.width; px: 14; text: one.modelData.where }
                Txt { objectName: "check-song-why-" + one.index; width: parent.width; px: 13; color: Rink.mute; text: one.modelData.why }
            }
            Btn { id: show; objectName: "check-song-show-" + one.index; anchors.right: parent.right; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter; height: 32; size: 13
                  text: qsTr("Show in Set list"); onClicked: box.shows(one.modelData.lane) }
        }
    }
}
