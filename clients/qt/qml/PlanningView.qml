import QtQuick
import QtQuick.Controls.Basic
import RinkDJ.Core

// Every slot's tracks in play order, and the queue (DC-07).
Item {
    id: v
    objectName: "view-planning"
    property bool armNewGame: false
    Timer { id: disarm; interval: 4000; onTriggered: v.armNewGame = false }
    readonly property var mark: ({ x: "✓", p: "▶", n: "›", w: "·" })

    Row {
        id: bar
        width: parent.width; height: 40
        spacing: 12
        Txt { text: qsTr("Slots in play order"); u: true; px: 13; font.weight: Font.DemiBold; color: Rink.strong; anchors.verticalCenter: parent.verticalCenter }
        Txt { width: bar.width - 520; text: qsTr("✓ played · ▶ playing · › next · click a track to make it next, or a played one to un-gray it"); px: 12; color: Rink.mute; anchors.verticalCenter: parent.verticalCenter }
        Btn { objectName: "btn-reshuffle"; icon: "shuffle"; text: qsTr("Reshuffle waiting"); onClicked: Engine.reshuffle() }
        Btn {
            objectName: "btn-newgame"
            kind: v.armNewGame ? "red" : "acc"
            text: v.armNewGame ? qsTr("Click again: new game") : qsTr("New game")
            onClicked: {
                if (!v.armNewGame) { v.armNewGame = true; disarm.restart(); return }
                v.armNewGame = false
                Engine.newGame()
            }
        }
    }

    ScrollView {
        id: slotsArea
        anchors.top: bar.bottom; anchors.topMargin: 12; anchors.bottom: parent.bottom
        width: parent.width * 0.62
        clip: true
        contentWidth: availableWidth
        Flow {
            width: slotsArea.availableWidth
            spacing: 12
            Repeater {
                model: Engine.slotList
                Panel {
                    id: card
                    required property var modelData
                    readonly property var s: modelData
                    readonly property int played: Util.playedCount(s)
                    objectName: "plan-" + s.id
                    width: (slotsArea.availableWidth - 12) / 2
                    height: 74 + s.tracks.length * 30
                    title: s.name
                    accent: Rink.tok(s.c)
                    Txt { y: -14; anchors.right: parent.right; text: s.mode + " · " + qsTr("%1/%2 played").arg(card.played).arg(s.tracks.length); u: true; px: 11; color: Rink.mute }
                    Column {
                        y: 4; width: parent.width
                        Repeater {
                            model: card.s.tracks
                            Rectangle {
                                required property var modelData
                                required property int index
                                readonly property string st: Util.trackState(card.s, index, Engine.now)
                                objectName: "plan-" + card.s.id + "-" + index
                                property string text: v.mark[st] + " " + modelData.t
                                width: parent.width; height: 30
                                radius: Rink.radius / 2
                                color: st === "p" ? Rink.mix(card.accent, Rink.panel, 0.3) : st === "n" ? Rink.panel2 : "transparent"
                                Row {
                                    anchors.verticalCenter: parent.verticalCenter; x: 6; spacing: 8
                                    Txt { width: 14; text: v.mark[parent.parent.st]; color: card.accent; font.weight: Font.Bold }
                                    Cover { title: modelData.t; played: parent.parent.st === "x"; size: 20; anchors.verticalCenter: parent.verticalCenter }
                                    Txt { width: card.width - 90; text: modelData.t; px: 14
                                          color: parent.parent.st === "x" ? Rink.mute : Rink.strong; font.strikeout: false }
                                }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Engine.setNext(card.s.id, index) }
                            }
                        }
                    }
                }
            }
        }
    }

    Panel {
        anchors.top: slotsArea.top; anchors.bottom: parent.bottom
        anchors.left: slotsArea.right; anchors.leftMargin: 14; anchors.right: parent.right
        title: qsTr("Queue")
        Toggle { objectName: "toggle-auto-plan"; y: -30; anchors.right: parent.right; on: Engine.autoAdvance; text: qsTr("Auto-advance"); onToggled: Engine.setAutoAdvance(!Engine.autoAdvance) }
        ListView {
            id: q
            anchors.fill: parent
            anchors.bottomMargin: 50
            clip: true
            spacing: 2
            model: Engine.queue
            delegate: Rectangle {
                required property var modelData
                required property int index
                readonly property bool playing: !!Engine.now && Engine.now.kind === "queue" && Engine.now.i === index
                readonly property bool played: modelData.st === "x" && !playing
                objectName: "queue-" + index
                property string text: modelData.t
                width: q.width; height: 46
                radius: Rink.radius / 2
                color: playing ? Rink.mix(Rink.acc, Rink.panel, 0.3) : "transparent"
                Row {
                    anchors.verticalCenter: parent.verticalCenter; x: 4; spacing: 10
                    Txt { width: 14; text: parent.parent.played ? "✓" : parent.parent.playing ? "▶" : "·"; color: Rink.acc }
                    Cover { title: modelData.t; played: parent.parent.played; size: 34; anchors.verticalCenter: parent.verticalCenter }
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        Txt { width: q.width - 130; text: modelData.t; px: 14; color: parent.parent.parent.played ? Rink.mute : Rink.strong }
                        Txt { width: q.width - 130; text: modelData.a + " · " + qsTr("start %1").arg(Util.fmt(modelData.start)); px: 12; color: Rink.mute }
                    }
                }
                Txt { anchors.right: parent.right; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; text: Util.fmt(modelData.dur); num: true; px: 12; color: Rink.mute }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Engine.queueRow(index) }
            }
        }
        Txt { anchors.bottom: parent.bottom; width: parent.width; wrapMode: Text.WordWrap; px: 12; color: Rink.mute; elide: Text.ElideNone
              text: qsTr("Click a waiting track to play it now. Played tracks stay grayed until New game. A goal interrupts and then resumes what played.") }
    }
}
