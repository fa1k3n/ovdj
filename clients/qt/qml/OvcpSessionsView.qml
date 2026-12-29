import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// Sessions on OVCP (#23) (DC-40): save, save as, load, load as a new game and delete the
// server's sessions. The teams are set here by hand for a game OVR does not report (#77); while
// OVR names them they are OVR's again at its next report (#191).
Item {
    id: v
    objectName: "view-sessions"
    property string arm: ""
    function doArm(k) { arm = k; disarm.restart() }
    Timer { id: disarm; interval: 4000; onTriggered: v.arm = "" }
    readonly property var cur: OvcpViews.session
    readonly property var teams: OvcpViews.teams
    // the fields follow the server unless being edited
    property bool teamsEdited: false
    function teamsFromServer() {
        homeName.text = teams.home || ""; homeShort.text = teams.homeCode || ""
        awayName.text = teams.away || ""; awayShort.text = teams.awayCode || ""
    }
    // the page is built once and kept (#416): it rests while another is shown, and is as new when it is opened
    // Not shown until the window says so: to be built is not to be left, which ends what is heard.
    property bool here: false
    onHereChanged: here ? enter() : leave()
    function enter() { teamsEdited = false; teamsFromServer() }
    function leave() { arm = "" }
    onTeamsChanged: if (!teamsEdited && !homeName.activeFocus && !homeShort.activeFocus && !awayName.activeFocus && !awayShort.activeFocus) teamsFromServer()
    Connections {
        target: OvcpViews
        function onNameTaken(name) { v.doArm("overwrite:" + name) }
        // only when it is the name still typed: the reply can come after the user typed the next one
        function onSaved(name) { if (name === saveName.text.trim()) saveName.text = "" }
    }

    Panel {
        id: curPanel
        width: parent.width * 0.42; height: parent.height
        title: qsTr("Current session")
        accent: Rink.warn
        Flickable {
        id: curFlick
        objectName: "session-scroll"
        anchors.fill: parent
        anchors.rightMargin: -4 // or the clip takes the last pixel of what is as wide as the panel
        contentHeight: curCol.height; clip: true; boundsBehavior: Flickable.StopAtBounds
        // to the format's form when it opens, and never left below the end when it closes
        function toEnd() { contentY = Math.max(0, contentHeight - height) }
        onContentHeightChanged: if (format.open || contentY > Math.max(0, contentHeight - height)) toEnd()
        Column {
            id: curCol
            width: curFlick.width - 4
            spacing: 10
            Txt { objectName: "session-current"; width: parent.width; text: v.cur.name || qsTr("Not saved yet"); px: 26; font.weight: Font.ExtraBold; color: Rink.strong }
            Txt { objectName: "session-status"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13
                  color: v.cur.modified ? Rink.warn : Rink.mute
                  text: !v.cur.name ? qsTr("Give it a name to keep it.")
                      : v.cur.modified ? qsTr("Unsaved changes. Engine keeps them until you load another session.") : qsTr("Saved: no changes since.") }
            Txt { objectName: "gametype-now"; visible: OvcpViews.lanes.length > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute
                  text: !GameTypes.name ? qsTr("Its lanes and shortcuts are no game type yet.") : GameTypes.dirty ? qsTr("Started from the game type %1. Changed since.").arg(GameTypes.name) : qsTr("Started from the game type %1.").arg(GameTypes.name) }
            Btn { objectName: "btn-save"; kind: "acc"; text: qsTr("Save"); enabled: !!v.cur.name; onClicked: OvcpViews.sessionSave("", false) }
            Txt { text: qsTr("Save as"); u: true; px: 11; color: Rink.mute; topPadding: 6 }
            Row { width: parent.width; spacing: 8
                Field { id: saveName; objectName: "session-name"; width: parent.width - saveAs.width - 8; maximumLength: 60; placeholderText: qsTr("For example Norrby U16")
                        onTextEdited: if (v.arm.startsWith("overwrite:")) v.arm = ""
                        onAccepted: saveAs.clicked() }
                Btn { id: saveAs; objectName: "btn-saveas"; height: 40
                      readonly property bool replacing: v.arm === "overwrite:" + saveName.text.trim()
                      kind: replacing ? "red" : ""
                      text: replacing ? qsTr("Replace it") : qsTr("Save as")
                      onClicked: {
                          const name = saveName.text.trim()
                          if (!name) { OvcpViews.toast(qsTr("Type a name for the session")); return }
                          OvcpViews.sessionSave(name, replacing)
                          if (replacing) v.arm = ""
                      } }
            }
            Txt { text: qsTr("Teams"); u: true; px: 12; font.weight: Font.DemiBold; color: Rink.mute; topPadding: 14 }
            Row { width: parent.width; spacing: 8
                Field { id: homeName; objectName: "team-home-name"; width: parent.width - 88; maximumLength: 40
                        placeholderText: qsTr("Home team"); onTextEdited: v.teamsEdited = true }
                Field { id: homeShort; objectName: "team-home-short"; width: 80; maximumLength: 4; font.capitalization: Font.AllUppercase
                        placeholderText: qsTr("Short"); onTextEdited: v.teamsEdited = true } }
            Row { width: parent.width; spacing: 8
                Field { id: awayName; objectName: "team-away-name"; width: parent.width - 88; maximumLength: 40
                        placeholderText: qsTr("Away team"); onTextEdited: v.teamsEdited = true }
                Field { id: awayShort; objectName: "team-away-short"; width: 80; maximumLength: 4; font.capitalization: Font.AllUppercase
                        placeholderText: qsTr("Short"); onTextEdited: v.teamsEdited = true } }
            Btn { objectName: "btn-teams"; text: qsTr("Use these teams")
                  onClicked: { v.teamsEdited = false; OvcpViews.setTeams(homeName.text, homeShort.text.toUpperCase(), awayName.text, awayShort.text.toUpperCase()) } }
            Txt { objectName: "teams-note"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                  text: v.teams.ovr ? qsTr("The teams come from the game followed on %1: a change here holds until its next report.").arg(OvcpViews.ovr.name)
                                    : qsTr("For a game %1 does not report. A short form left empty is made from the name. A new game keeps the teams; following a game on %1 (Setup) takes its teams.").arg(OvcpViews.ovr.name) }
            GameFormat { id: format; width: parent.width }
        }
        }
    }

    Panel {
        id: savedPanel
        // as high as its list asks for, up to half of the page: the rest is the game types'
        anchors.left: curPanel.right; anchors.leftMargin: 14; anchors.right: parent.right; height: Math.max(150, Math.min((parent.height - 14) * .45, 100 + Math.max(1, OvcpViews.sessions.length) * 66))
        title: qsTr("Saved sessions · %1").arg(OvcpViews.sessions.length)
        accent: Rink.warn
        ListView {
            id: lv
            anchors.fill: parent
            anchors.bottomMargin: 46
            clip: true
            spacing: 6
            model: OvcpViews.sessions
            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index
                readonly property bool current: modelData.name === v.cur.name
                objectName: "session-" + index
                width: lv.width; height: 60
                radius: Rink.radius
                color: current ? Rink.panel2 : "transparent"
                border.width: current ? 1 : 0
                border.color: Rink.warn
                Column {
                    x: 12; anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - buttons.width - 30
                    Txt { objectName: "session-" + row.index + "-name"; width: parent.width; text: row.modelData.name; color: Rink.strong; px: 16; font.weight: Font.Bold }
                    Txt { width: parent.width; px: 12; color: Rink.mute
                          objectName: "session-" + row.index + "-info"
                          text: (row.modelData.homeTeam || row.modelData.awayTeam
                                 ? (row.modelData.homeTeam || "–") + " – " + (row.modelData.awayTeam || "–")
                                 : row.modelData.game ? qsTr("Game %1").arg(row.modelData.game) : qsTr("No game")) + " · "
                                + qsTr("%1–%2").arg(row.modelData.home).arg(row.modelData.away)
                                + (row.modelData.songs >= 0 ? " · " + (row.modelData.songs === 1 ? qsTr("1 song") : qsTr("%1 songs").arg(row.modelData.songs)) : "")
                                + " · " + qsTr("saved %1").arg(Util.when(row.modelData.saved)) }
                }
                Row {
                    id: buttons
                    anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    function load(fresh) {
                        const k = (fresh ? "fresh:" : "load:") + row.modelData.name
                        if ((OvcpViews.playing || v.cur.modified) && v.arm !== k) {
                            v.doArm(k)
                            OvcpViews.toast(OvcpViews.playing ? qsTr("Music is playing: click again to stop it and load") : qsTr("This session has unsaved changes: click again to load anyway"))
                            return
                        }
                        v.arm = ""
                        OvcpViews.sessionLoad(row.modelData.name, fresh)
                    }
                    Btn { objectName: "session-" + row.index + "-continue"; size: 13; height: 34
                          kind: v.arm === "load:" + row.modelData.name ? "red" : ""
                          text: v.arm === "load:" + row.modelData.name ? qsTr("Click again") : qsTr("Continue"); onClicked: buttons.load(false) }
                    Btn { objectName: "session-" + row.index + "-fresh"; size: 13; height: 34
                          kind: v.arm === "fresh:" + row.modelData.name ? "red" : "acc"
                          text: v.arm === "fresh:" + row.modelData.name ? qsTr("Click again") : qsTr("New game"); onClicked: buttons.load(true) }
                    Btn { objectName: "session-" + row.index + "-delete"; size: 13; height: 34
                          kind: v.arm === "del:" + row.modelData.name ? "red" : ""
                          text: v.arm === "del:" + row.modelData.name ? qsTr("Delete?") : "✕"
                          onClicked: {
                              const k = "del:" + row.modelData.name
                              if (v.arm !== k) { v.doArm(k); OvcpViews.toast(qsTr("Click again to delete %1").arg(row.modelData.name)); return }
                              v.arm = ""
                              OvcpViews.sessionDelete(row.modelData.name)
                          } }
                }
            }
        }
        Txt { objectName: "sessions-empty"; visible: OvcpViews.sessions.length === 0; text: qsTr("No saved sessions yet. Save this one to start."); color: Rink.mute }
        Txt { anchors.bottom: parent.bottom; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
              text: qsTr("Continue loads a session as it was saved. New game loads its setup with the played marks cleared and the score 0–0. Loading stops the music.") }
    }
    GameTypesPanel { here: v.here; anchors.top: savedPanel.bottom; anchors.topMargin: 14; anchors.bottom: parent.bottom; anchors.left: savedPanel.left; anchors.right: parent.right }
    GameTypePreview { anchors.fill: parent; z: 200 }
}
