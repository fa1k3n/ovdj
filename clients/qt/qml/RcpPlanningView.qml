import QtQuick
import QtQuick.Controls.Basic
import RinkDJ.Core

// Planning on RCP (#23), in the app's look (DC-38): every pad's songs in play order, and the songs coming up on
// one pad, to move up or down, take off, and play back to back (Auto-advance). Pads are named, never numbered.
Item {
    id: v
    objectName: "view-planning"
    property bool armNewGame: false
    Timer { id: disarm; interval: 4000; onTriggered: v.armNewGame = false }
    readonly property var mark: ({ x: "✓", p: "▶", n: "›", w: "·" })
    readonly property var slots: RcpViews.lanes.filter(l => !l.pad)
    // the pad whose songs coming up show on the right
    property string sel: ""
    readonly property var lane: slots.find(l => l.addr === sel) || slots[0] || null
    readonly property var coming: lane ? lane.songs.filter(s => s.st !== "x") : []

    Row {
        id: bar
        width: parent.width; height: 40
        spacing: 12
        Txt { text: qsTr("Pads in play order"); u: true; px: 13; font.weight: Font.DemiBold; color: Rink.strong; anchors.verticalCenter: parent.verticalCenter }
        Txt { width: bar.width - 520; text: qsTr("✓ played · ▶ playing · › next · click a song to make it next, or a played one to play it again"); px: 12; color: Rink.mute; anchors.verticalCenter: parent.verticalCenter }
        Btn { objectName: "btn-reshuffle"; icon: "shuffle"; text: qsTr("Reshuffle waiting"); onClicked: RcpViews.reshuffle() }
        Btn {
            objectName: "btn-newgame"
            kind: v.armNewGame ? "red" : "acc"
            text: v.armNewGame ? qsTr("Click again: new game") : qsTr("New game")
            onClicked: {
                if (!v.armNewGame) { v.armNewGame = true; disarm.restart(); return }
                v.armNewGame = false
                RcpViews.newGame()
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
                model: v.slots
                Panel {
                    id: card
                    required property var modelData
                    readonly property var s: modelData
                    objectName: "plan-" + s.addr
                    width: (slotsArea.availableWidth - 12) / 2
                    height: 74 + Math.max(1, s.songs.length) * 30
                    title: s.name
                    accent: Rink.lane(s.color)
                    border.width: v.lane && v.lane.addr === s.addr ? 2 : (Rink.lcars ? 0 : 1)
                    border.color: v.lane && v.lane.addr === s.addr ? card.accent : Rink.line
                    Txt { y: -14; anchors.right: parent.right; text: (s.auto ? qsTr("back to back") + " · " : "") + qsTr("%1/%2 played").arg(s.played).arg(s.total); u: true; px: 11; color: Rink.mute }
                    // a click on the card (not on a song) shows its songs coming up on the right
                    MouseArea { y: -38; width: parent.width; height: 38; cursorShape: Qt.PointingHandCursor; onClicked: v.sel = card.s.addr }
                    Txt { visible: card.s.songs.length === 0; y: 8; text: qsTr("No songs yet: add them in Tracks"); px: 13; color: Rink.mute }
                    Column {
                        y: 4; width: parent.width
                        Repeater {
                            model: card.s.songs
                            Rectangle {
                                required property var modelData
                                required property int index
                                readonly property string st: modelData.st
                                objectName: "plan-" + card.s.addr + "-" + index
                                property string text: v.mark[st] + " " + modelData.title
                                width: parent.width; height: 30
                                radius: Rink.radius / 2
                                color: st === "p" ? Rink.mix(card.accent, Rink.panel, 0.3) : st === "n" ? Rink.panel2 : "transparent"
                                Row {
                                    anchors.verticalCenter: parent.verticalCenter; x: 6; spacing: 8
                                    Txt { width: 14; text: v.mark[parent.parent.st]; color: card.accent; font.weight: Font.Bold }
                                    RcpCover { song: modelData.clip; gray: parent.parent.st === "x"; side: 20; radius: 4; visible: AppSettings.covers; anchors.verticalCenter: parent.verticalCenter }
                                    Txt { width: card.width - 90; text: modelData.title + (modelData.missing ? " · " + qsTr("missing") : ""); px: 14
                                          color: parent.parent.st === "x" || modelData.missing ? Rink.mute : Rink.strong }
                                }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                            onClicked: { v.sel = card.s.addr; RcpViews.makeNext(card.s.addr, modelData.st, modelData.entry, modelData.clip) } }
                            }
                        }
                    }
                }
            }
        }
        Txt { visible: v.slots.length === 0 && Rcp.connected; text: qsTr("No pads yet: load a game type in Settings."); color: Rink.mute }
    }

    Panel {
        anchors.top: slotsArea.top; anchors.bottom: parent.bottom
        anchors.left: slotsArea.right; anchors.leftMargin: 14; anchors.right: parent.right
        title: v.lane ? qsTr("Coming up · %1").arg(v.lane.name) : qsTr("Coming up")
        accent: v.lane ? Rink.lane(v.lane.color) : Rink.acc
        Toggle { objectName: "toggle-auto-plan"; y: -30; anchors.right: parent.right; visible: !!v.lane
                 on: !!v.lane && v.lane.auto; text: qsTr("Auto-advance"); onToggled: RcpViews.setAuto(v.lane.addr, !v.lane.auto) }
        ListView {
            id: q
            anchors.fill: parent
            anchors.bottomMargin: 50
            clip: true
            spacing: 2
            model: v.coming
            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index
                readonly property bool playing: modelData.st === "p"
                objectName: "queue-" + index
                property string text: modelData.title
                width: q.width; height: 46
                radius: Rink.radius / 2
                color: playing ? Rink.mix(Rink.acc, Rink.panel, 0.3) : "transparent"
                Row {
                    anchors.verticalCenter: parent.verticalCenter; x: 4; spacing: 10
                    Txt { width: 14; text: row.playing ? "▶" : row.modelData.st === "n" ? "›" : "·"; color: Rink.acc }
                    RcpCover { song: row.modelData.clip; side: 34; radius: 6; visible: AppSettings.covers; anchors.verticalCenter: parent.verticalCenter }
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        Txt { width: q.width - 230; text: row.modelData.title; px: 14; color: Rink.strong }
                        Txt { width: q.width - 230; text: (row.modelData.artist ? row.modelData.artist + " · " : "") + qsTr("start %1").arg(Util.fmt(row.modelData.start)); px: 12; color: Rink.mute }
                    }
                }
                Row {
                    anchors.right: parent.right; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; spacing: 4
                    visible: !row.playing
                    Txt { text: row.modelData.length ? Util.fmt(row.modelData.length) : ""; num: true; px: 12; color: Rink.mute; width: 44; anchors.verticalCenter: parent.verticalCenter }
                    Btn { objectName: "queue-" + row.index + "-up"; text: "↑"; height: 30; size: 13; enabled: row.modelData.entry > 1
                          onClicked: RcpViews.moveSong(v.lane.addr, row.modelData.entry, row.modelData.entry - 1) }
                    Btn { objectName: "queue-" + row.index + "-down"; text: "↓"; height: 30; size: 13; enabled: row.index < v.coming.length - 1
                          onClicked: RcpViews.moveSong(v.lane.addr, row.modelData.entry, row.modelData.entry + 1) }
                    Btn { objectName: "queue-" + row.index + "-remove"; text: "✕"; height: 30; size: 13
                          onClicked: RcpViews.removeSong(v.lane.addr, row.modelData.entry) }
                }
            }
        }
        Txt { anchors.bottom: parent.bottom; width: parent.width; wrapMode: Text.WordWrap; px: 12; color: Rink.mute; elide: Text.ElideNone
              text: qsTr("The pad plays these in order. Played songs stay grayed until New game. A goal song covers the break music, which then comes back.") }
    }
}
