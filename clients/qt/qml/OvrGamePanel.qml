import QtQuick
import Ovdj.Core

// Settings › Game time and match data (#191), as the web screen's Setup page of that name: what feeds each of the two,
// the game followed on OVR (#77), and the day's games to choose it from. In-game shows the Game sheet with match data.
Panel {
    id: og
    objectName: "ovr-game"
    title: qsTr("Game time and match data")
    accent: Rink.home
    height: col.height + 60
    readonly property var o: OvcpViews.ovr
    property bool listOpen: false

    Column {
        id: col
        width: parent.width
        spacing: 12
        component Feed: Row {
            id: feed
            property string section
            property string label
            property string note
            property var choices: []   // [adapter, text]
            spacing: 14
            Column { width: col.width - pick.width - 14; spacing: 2
                Txt { text: feed.label; px: 15; font.weight: Font.DemiBold; color: Rink.strong }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute; text: feed.note }
                Txt { objectName: "feed-" + feed.section + "-state"; visible: text !== ""; px: 13
                      text: og.o[feed.section + "Text"] || ""; color: og.o[feed.section + "Warn"] ? Rink.warn : Rink.ok } }
            Row { id: pick; spacing: 6
                Repeater {
                    model: feed.choices
                    Btn {
                        required property var modelData
                        objectName: "feed-" + feed.section + "-" + modelData[0]
                        height: 36; text: modelData[1]
                        kind: og.o[feed.section] === modelData[0] ? "acc" : ""
                        onClicked: {
                            if (modelData[0] === "ovr" && !og.o.game) og.listOpen = true
                            OvcpViews.setFeed(feed.section, modelData[0])
                        }
                    }
                } }
        }
        Feed { section: "gametime"; label: qsTr("Game time"); choices: [["off", qsTr("By hand")]].concat(og.o.scoreboard ? [["gpio", qsTr("Scoreboard")]] : [], [["ovr", qsTr("OVR")]])
               note: qsTr("The score, the period, the clock and the penalties. OVR is 10 to 25 seconds late: good to show, not to start music from. A change by hand holds until its next report.") }
        Feed { section: "matchdata"; label: qsTr("Match data"); choices: [["off", qsTr("Off")], ["ovr", qsTr("OVR")]]
               note: qsTr("The events and the line-ups, from the league's game service (OVR). With OVR the Game sheet shows on In-game.") }
        Row { width: parent.width; spacing: 8
            Column { width: parent.width - change.width - 8
                Txt { text: qsTr("Game on OVR"); u: true; px: 11; color: Rink.mute }
                Txt { objectName: "ovr-game-text"; width: parent.width; text: og.o.text || ""; px: 15; color: Rink.strong } }
            Btn { id: change; objectName: "btn-ovr-change"; height: 40; text: og.listOpen ? qsTr("Close") : qsTr("Change …")
                  onClicked: { og.listOpen = !og.listOpen; if (og.listOpen) OvcpViews.loadGames() } } }
        Column {
            objectName: "ovr-games"
            visible: og.listOpen
            width: parent.width; spacing: 4
            Txt { objectName: "ovr-games-note"; visible: !!OvcpViews.gamesNote; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone
                  text: OvcpViews.gamesNote; px: 13; color: Rink.mute }
            Repeater {
                model: OvcpViews.games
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
                    Hit {
                                onClicked: { og.listOpen = false; OvcpViews.chooseGame(modelData.id) } }
                }
            }
        }
    }
}
