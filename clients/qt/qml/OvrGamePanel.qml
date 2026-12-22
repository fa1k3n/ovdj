import QtQuick
import Puckspin.Core

// Settings › Game on OVR (#77), as the web screen's Setup › OVR connection: the OVR connection on or off, the game
// followed, and the day's games to choose it from. Setup only: In-game shows the Game sheet while it is on.
Panel {
    id: og
    objectName: "ovr-game"
    title: qsTr("Game on OVR")
    accent: Rink.home
    height: col.height + 60
    readonly property var o: RcpViews.ovr
    property bool listOpen: false

    Column {
        id: col
        width: parent.width
        spacing: 12
        Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute
              text: qsTr("Match events, line-ups and the teams from the league's game service (OVR). On: the Game sheet shows on In-game and the server keeps reading the game. Off: reading stops; the game stays chosen.") }
        Row { spacing: 14
            Toggle { objectName: "ovr-switch"; on: og.o.on; text: og.o.on ? qsTr("On") : qsTr("Off"); anchors.verticalCenter: parent.verticalCenter
                     onToggled: {
                         RcpViews.setOvr(!og.o.on)
                         if (!og.o.on && !og.o.game) { og.listOpen = true }
                     } }
            Txt { objectName: "ovr-state"; anchors.verticalCenter: parent.verticalCenter; px: 13
                  color: og.o.connected ? Rink.ok : Rink.mute
                  text: !og.o.on ? "" : og.o.connected ? qsTr("Connected") : og.o.game ? qsTr("Waiting for OVR …") : qsTr("Choose a game") } }
        Row { width: parent.width; spacing: 8
            Column { width: parent.width - change.width - 8
                Txt { text: qsTr("Game"); u: true; px: 11; color: Rink.mute }
                Txt { objectName: "ovr-game-text"; width: parent.width; text: og.o.text || ""; px: 15; color: Rink.strong } }
            Btn { id: change; objectName: "btn-ovr-change"; height: 40; text: og.listOpen ? qsTr("Close") : qsTr("Change …")
                  onClicked: { og.listOpen = !og.listOpen; if (og.listOpen) RcpViews.loadGames() } } }
        Column {
            objectName: "ovr-games"
            visible: og.listOpen
            width: parent.width; spacing: 4
            Txt { objectName: "ovr-games-note"; visible: !!RcpViews.gamesNote; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone
                  text: RcpViews.gamesNote; px: 13; color: Rink.mute }
            Repeater {
                model: RcpViews.games
                Rectangle {
                    required property var modelData
                    required property int index
                    objectName: "ovr-game-" + index
                    property string text: modelData.home + " – " + modelData.away
                    width: col.width; height: 50
                    radius: Rink.radius / 2
                    color: modelData.current ? Rink.panel2 : "transparent"
                    border.width: modelData.current ? 1 : 0; border.color: og.accent
                    Row {
                        x: 10; spacing: 14; anchors.verticalCenter: parent.verticalCenter
                        Txt { text: modelData.time; num: true; px: 15; color: Rink.strong; width: 50; anchors.verticalCenter: parent.verticalCenter }
                        Column { anchors.verticalCenter: parent.verticalCenter
                            Txt { width: col.width - 190; text: modelData.home + " – " + modelData.away; px: 14; font.weight: Font.DemiBold; color: Rink.strong }
                            Txt { width: col.width - 190; text: modelData.league + " · " + modelData.arena; px: 12; color: Rink.mute } }
                        Txt { text: modelData.status === "live" ? qsTr("live") : modelData.status === "final" ? qsTr("final") : qsTr("later"); u: true; px: 11
                              color: modelData.status === "live" ? Rink.warn : Rink.mute; anchors.verticalCenter: parent.verticalCenter }
                    }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                onClicked: { og.listOpen = false; RcpViews.chooseGame(modelData.id) } }
                }
            }
        }
    }
}
