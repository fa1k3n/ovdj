import QtQuick
import Ovdj.Core

// Settings › Game time and match data (#191), as the web screen's Setup page of that name: what feeds each of the two,
// the site that the game is on (#467), the game followed there (#77), and the day's games to choose it from. In-game shows the Game sheet with match data.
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
            Column { width: col.width - pick.width - 14; spacing: 2; anchors.verticalCenter: parent.verticalCenter
                Txt { text: feed.label; px: 15; font.weight: Font.DemiBold; color: Rink.strong }
                Txt { objectName: "feed-" + feed.section + "-note"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute; text: feed.note }
                Txt { objectName: "feed-" + feed.section + "-state"; visible: text !== ""; px: 13
                      text: og.o[feed.section + "Text"] || ""; color: og.o[feed.section + "Warn"] ? Rink.warn : Rink.ok } }
            Row { id: pick; spacing: 8; anchors.verticalCenter: parent.verticalCenter
                Repeater {
                    model: feed.choices
                    Btn {
                        required property var modelData
                        objectName: "feed-" + feed.section + "-" + modelData[0]
                        height: 44; text: modelData[1]
                        kind: og.o[feed.section] === modelData[0] ? "acc" : ""
                        onClicked: {
                            if (modelData[0] === og.o.site && !og.o.game) og.listOpen = true
                            OvcpViews.setFeed(feed.section, modelData[0])
                        }
                    }
                } }
        }
        component Line: Rectangle { width: col.width; height: 1; color: Rink.line }
        // with nothing fed the choice is kept here: the buttons under it say the site
        Row { spacing: 14
            Column { width: col.width - sites.width - 14; spacing: 2; anchors.verticalCenter: parent.verticalCenter
                Txt { text: qsTr("The game is on"); px: 15; font.weight: Font.DemiBold; color: Rink.strong }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute; text: qsTr("Where the league reports it.") } }
            Row { id: sites; spacing: 8; anchors.verticalCenter: parent.verticalCenter
                Repeater {
                    model: [["ovr", "OVR", qsTr("Ice hockey")], ["profixio", "Profixio", qsTr("Handball, basketball")], ["genius", "Genius Sports", "Basketligan"]]
                    Btn {
                        required property var modelData
                        objectName: "site-" + modelData[0]
                        height: 44; text: modelData[1]; sub: modelData[2]
                        kind: og.o.site === modelData[0] ? "acc" : ""
                        onClicked: {
                            if (og.o.site === modelData[0]) return
                            og.listOpen = og.o.on   // another site has other games
                            OvcpViews.setSite(modelData[0])
                        }
                    }
                } }
        }
        Line {}
        Feed { section: "gametime"; label: qsTr("Game time"); choices: [["off", qsTr("By hand")]].concat(og.o.scoreboard ? [["gpio", qsTr("Scoreboard")]] : [], [[og.o.site, og.o.name]])
               // Genius Sports gives new data every 30 s, and it is asked every 10 s (#680)
               note: (og.o.site === "genius" ? qsTr("The score, the period, the clock and the penalties. %1 can be 40 seconds late: good to show, not to start music from.")
                                             : qsTr("The score, the period, the clock and the penalties. %1 is some seconds late: good to show, not to start music from.")).arg(og.o.name) }
        Line {}
        Feed { section: "matchdata"; label: qsTr("Match data"); choices: [["off", qsTr("Off")], [og.o.site, og.o.name]]
               note: qsTr("The events and the line-ups. With them the Game sheet shows on In-game.") }
        Line {}
        Row { width: parent.width; spacing: 8
            Column { width: parent.width - change.width - 8
                Txt { text: qsTr("Game on %1").arg(og.o.name); px: 15; font.weight: Font.DemiBold; color: Rink.strong }
                Txt { objectName: "ovr-game-text"; width: parent.width; text: og.o.text || ""; px: 13; color: Rink.mute } }
            Btn { id: change; objectName: "btn-ovr-change"; height: 44; text: og.listOpen ? qsTr("Close") : qsTr("Change …")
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
