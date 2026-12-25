import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// The players of a team who have a goal song of their own (#402): number and song. The names come from OVR's line-up while a game is
// followed; they are only shown, and never saved.
Column {
    id: v
    property string key
    property string named
    property string side
    property var players: []
    spacing: 6

    Repeater {
        model: v.players
        Rectangle {
            id: row
            required property var modelData
            readonly property string named: v.named + "-" + modelData.number
            // the line-up may come later
            readonly property string who: (OvcpGame.sheet, OvcpGame.playerName(v.side, modelData.number))
            readonly property bool gone: (OvcpViews.songsRev, !OvcpViews.hasSong(modelData.clip))
            width: v.width; height: 42; radius: Rink.radius; color: "transparent"; border.width: 1; border.color: Rink.line
            Txt { id: number; objectName: row.named + "-number"; x: 12; width: 34; height: parent.height; num: true; px: 18; font.weight: Font.Bold; color: Rink.strong; text: row.modelData.number }
            Column {
                anchors.left: number.right; anchors.leftMargin: 8; anchors.right: change.left; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                Txt { objectName: row.named + "-song"; width: parent.width; px: 14; font.weight: Font.DemiBold; color: row.gone ? Rink.danger : Rink.strong
                      text: row.gone ? qsTr("%1: not found, the team's plays").arg(OvcpViews.songTitle(row.modelData.clip)) : OvcpViews.songTitle(row.modelData.clip) }
                Txt { objectName: row.named + "-name"; width: parent.width; visible: text !== ""; px: 12; color: Rink.mute; text: row.who }
            }
            Btn { id: change; objectName: row.named + "-change"; anchors.right: off.left; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; height: 28; size: 12; text: qsTr("Another song…"); onClicked: pick.ask(row.modelData.number) }
            Btn { id: off; objectName: row.named + "-remove"; anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; width: 30; height: 28; size: 14; text: "×"; onClicked: Automations.removePlayer(v.key, row.modelData.number) }
        }
    }
    Row {
        spacing: 8
        Field { id: number; objectName: v.named + "-new"; width: 96; implicitHeight: 34; font.pixelSize: 15; placeholderText: qsTr("Number"); maximumLength: 2
                inputMethodHints: Qt.ImhDigitsOnly; validator: IntValidator { bottom: 0; top: 99 }
                onAccepted: choose.clicked() }
        Btn { id: choose; objectName: v.named + "-choose"; height: 34; size: 13; text: qsTr("Choose a song…"); enabled: number.text !== ""; onClicked: if (number.text !== "") pick.ask(parseInt(number.text)) }
        Txt { objectName: v.named + "-new-name"; height: 34; px: 13; color: Rink.mute; text: number.text === "" ? "" : (OvcpGame.sheet, OvcpGame.playerName(v.side, parseInt(number.text))) }
    }

    Popup {
        id: pick
        property int who: -1
        function ask(n) { who = n; open() }
        parent: Overlay.overlay
        anchors.centerIn: parent
        width: parent ? Math.min(620, parent.width - 80) : 620; height: parent ? Math.min(620, parent.height - 80) : 620
        padding: 18; modal: true; focus: true
        background: Rectangle { radius: 12; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line }
        contentItem: Item {
            Txt { id: title; objectName: "player-song-title"; width: parent.width - cancel.width - 10; height: 34; px: 18; font.weight: Font.Bold; color: Rink.strong
                  text: { const n = OvcpGame.playerName(v.side, pick.who); return n ? qsTr("Goal song for %1 %2").arg(pick.who).arg(n) : qsTr("Goal song for number %1").arg(pick.who) } }
            Btn { id: cancel; objectName: "player-song-cancel"; anchors.right: parent.right; height: 34; size: 13; text: qsTr("Cancel"); onClicked: pick.close() }
            Loader {
                anchors.fill: parent; anchors.topMargin: 46; active: pick.visible
                sourceComponent: Component {
                    SongList {
                        name: "player-song"
                        hand: MouseArea { cursorShape: Qt.PointingHandCursor
                                          onClicked: { Automations.setPlayer(v.key, pick.who, parent.song.clip); number.text = ""; pick.close() } }
                    }
                }
            }
        }
    }
}
