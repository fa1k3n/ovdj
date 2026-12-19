import QtQuick
import QtQuick.Controls.Basic
import RinkDJ.Core

// Save, load and delete sessions; the teams (DC-09, requirements/01-se-sessions.md).
Item {
    id: v
    objectName: "view-sessions"
    property string arm: ""
    function doArm(k) { arm = k; disarm.restart() }
    Timer { id: disarm; interval: 4000; onTriggered: v.arm = "" }
    Connections {
        target: Engine
        function onEngineError(text, code, name) { if (code === "exists") v.doArm("overwrite:" + name) }
        // only when it is the name still typed: the message can come after the user typed the next one
        function onToast(text) { if (text === "Saved " + saveName.text.trim()) saveName.text = "" }
    }
    function teamsFromEngine() {
        homeName.text = Engine.teams.home.name; homeShort.text = Engine.teams.home.short
        awayName.text = Engine.teams.away.name; awayShort.text = Engine.teams.away.short
    }
    Component.onCompleted: teamsFromEngine()
    Connections { target: Engine; function onStateChanged() { if (!homeName.activeFocus && !homeShort.activeFocus && !awayName.activeFocus && !awayShort.activeFocus && !v.teamsEdited) v.teamsFromEngine() } }
    property bool teamsEdited: false

    Panel {
        id: cur
        width: parent.width * 0.42; height: parent.height
        title: qsTr("Current session")
        accent: Rink.warn
        Column {
            width: parent.width
            spacing: 10
            Txt { objectName: "session-current"; width: parent.width; text: Engine.session || qsTr("Not saved yet"); px: 26; font.weight: Font.ExtraBold; color: Rink.lcars ? Rink.warn : Rink.strong }
            Txt { objectName: "session-status"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13
                  color: Engine.dirty ? Rink.warn : Rink.mute
                  text: Engine.dirty ? qsTr("Changes since it was last saved. The engine keeps them anyway, until you load another session.")
                                     : Engine.session ? qsTr("Saved: no changes since.") : qsTr("Give it a name to keep it.") }
            Btn { objectName: "btn-save"; kind: "acc"; text: qsTr("Save"); enabled: Engine.session !== ""; onClicked: Engine.sessionSave("", false) }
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
                          if (!name) { Engine.toast(qsTr("Type a name for the session")); return }
                          Engine.sessionSave(name, replacing)
                          if (replacing) v.arm = ""
                      } }
            }
            Txt { text: qsTr("Teams"); u: true; px: 12; font.weight: Font.DemiBold; color: Rink.lcars ? Rink.warn : Rink.mute; topPadding: 14 }
            Txt { text: qsTr("Home team"); u: true; px: 11; color: Rink.mute }
            Row { width: parent.width; spacing: 8
                Field { id: homeName; objectName: "team-home-name"; width: parent.width - 88; maximumLength: 40; onTextEdited: v.teamsEdited = true }
                Field { id: homeShort; objectName: "team-home-short"; width: 80; maximumLength: 4; font.capitalization: Font.AllUppercase; onTextEdited: v.teamsEdited = true } }
            Txt { text: qsTr("Away team"); u: true; px: 11; color: Rink.mute }
            Row { width: parent.width; spacing: 8
                Field { id: awayName; objectName: "team-away-name"; width: parent.width - 88; maximumLength: 40; onTextEdited: v.teamsEdited = true }
                Field { id: awayShort; objectName: "team-away-short"; width: 80; maximumLength: 4; font.capitalization: Font.AllUppercase; onTextEdited: v.teamsEdited = true } }
            Btn { objectName: "btn-teams"; text: qsTr("Use these teams")
                  onClicked: { v.teamsEdited = false; Engine.setTeams(homeName.text, homeShort.text, awayName.text, awayShort.text) } }
            Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                  text: qsTr("The scoreboard shows the short forms (up to 4 letters); the goal buttons show the names.") }
        }
    }

    Panel {
        anchors.left: cur.right; anchors.leftMargin: 14; anchors.right: parent.right; height: parent.height
        title: qsTr("Saved sessions · %1").arg(Engine.sessions.length)
        accent: Rink.warn
        ListView {
            id: lv
            anchors.fill: parent
            anchors.bottomMargin: 46
            clip: true
            spacing: 6
            model: Engine.sessions
            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index
                readonly property bool current: modelData.name === Engine.session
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
                          text: qsTr("%1 vs %2 · %3 tracks · saved %4").arg(row.modelData.home).arg(row.modelData.away).arg(row.modelData.tracks).arg(Util.when(row.modelData.saved)) }
                }
                Row {
                    id: buttons
                    anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    function load(fresh) {
                        const k = (fresh ? "fresh:" : "load:") + row.modelData.name
                        if ((Engine.now || Engine.dirty) && v.arm !== k) {
                            v.doArm(k)
                            Engine.toast(Engine.now ? qsTr("Music is playing: click again to stop it and load") : qsTr("This session has unsaved changes: click again to load anyway"))
                            return
                        }
                        v.arm = ""
                        Engine.sessionLoad(row.modelData.name, fresh)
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
                              if (v.arm !== k) { v.doArm(k); Engine.toast(qsTr("Click again to delete %1").arg(row.modelData.name)); return }
                              v.arm = ""
                              Engine.sessionDelete(row.modelData.name)
                          } }
                }
            }
        }
        Txt { objectName: "sessions-empty"; visible: Engine.sessions.length === 0; text: qsTr("No saved sessions yet. Save this one to start."); color: Rink.mute }
        Txt { anchors.bottom: parent.bottom; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
              text: qsTr("Continue loads a session as it was saved. New game loads its setup with the played marks cleared and the score 0–0. Loading stops the music.") }
    }
}
