import QtQuick
import QtQuick.Controls.Basic
import RinkDJ.Core

// A slot's tracks and where each starts (DC-08).
Item {
    id: v
    objectName: "view-tracks"
    property string slotId: Engine.slotList.length ? Engine.slotList[0].id : ""
    property int sel: 0
    // reads slotList so that it follows every new state, not only a new slotId
    readonly property var s: Engine.slotList.find(x => x.id === slotId) || ({})
    readonly property var tracks: s.tracks || []
    readonly property var t: tracks.length ? tracks[Math.min(sel, tracks.length - 1)] : null
    readonly property bool nowThis: !!Engine.now && Engine.now.kind === "slot" && Engine.now.id === slotId && Engine.now.i === sel

    Flow {
        id: tabs
        width: parent.width
        spacing: 8
        Repeater {
            model: Engine.slotList
            Btn {
                required property var modelData
                objectName: "tab-" + modelData.id
                text: modelData.name
                icon: modelData.ic
                kind: modelData.id === v.slotId ? "acc" : ""
                size: 13
                onClicked: { v.slotId = modelData.id; v.sel = 0 }
            }
        }
    }

    // add a Spotify track, album or playlist to this slot (SP-06, SP-07)
    Row {
        id: add
        anchors.top: tabs.bottom; anchors.topMargin: 12
        width: parent.width; spacing: 8
        Field { id: link; objectName: "add-link"; width: parent.width - addBtn.width - 8
                placeholderText: qsTr("Paste a Spotify link to add it to %1").arg(v.s.name || "")
                onAccepted: addBtn.clicked() }
        Btn { id: addBtn; objectName: "btn-add-link"; height: 40; kind: "acc"; text: qsTr("Add"); enabled: link.text.trim() !== ""
              onClicked: { if (Engine.addLink(v.slotId, link.text)) link.text = "" } }
    }

    Panel {
        id: list
        anchors.top: add.bottom; anchors.topMargin: 14; anchors.bottom: parent.bottom
        width: parent.width * 0.55
        title: (v.s.name || "") + " · " + qsTr("play order: %1").arg(v.s.mode || "")
        accent: Rink.tok(v.s.c)
        ListView {
            id: lv
            anchors.fill: parent
            clip: true
            model: v.tracks
            delegate: Rectangle {
                required property var modelData
                required property int index
                objectName: "track-" + index
                property string text: modelData.t
                width: lv.width; height: 50
                radius: Rink.radius / 2
                color: index === v.sel ? Rink.panel2 : "transparent"
                border.width: index === v.sel ? 1 : 0
                border.color: list.accent
                Row {
                    x: 6; spacing: 10; anchors.verticalCenter: parent.verticalCenter
                    Cover { title: modelData.t; played: modelData.st === "x"; size: 34; anchors.verticalCenter: parent.verticalCenter }
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        Txt { width: lv.width - 240; text: modelData.t; color: Rink.strong; px: 14; font.weight: Font.DemiBold }
                        Txt { width: lv.width - 240; text: modelData.a; color: Rink.mute; px: 12 }
                    }
                }
                Row {
                    anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; spacing: 16
                    Txt { text: modelData.src; u: true; px: 11; color: Rink.mute }
                    Txt { objectName: "track-" + index + "-start"; text: Util.fmt1(modelData.start); num: true; px: 13 }
                    Txt { text: modelData.st === "x" ? "✓" : " "; width: 12; color: Rink.ok }
                }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: v.sel = index }
            }
        }
    }

    Panel {
        anchors.top: list.top; anchors.bottom: list.bottom
        anchors.left: list.right; anchors.leftMargin: 14; anchors.right: parent.right
        title: qsTr("Start point")
        accent: list.accent
        Column {
            width: parent.width
            spacing: 14
            visible: !!v.t
            Row { spacing: 12
                Cover { title: v.t ? v.t.t : ""; size: 56 }
                Column { anchors.verticalCenter: parent.verticalCenter
                    Txt { objectName: "edit-title"; text: v.t ? v.t.t : ""; color: Rink.strong; px: 20; font.weight: Font.Bold }
                    Txt { text: v.t ? v.t.a + " · " + v.t.src : ""; color: Rink.mute; px: 13 } } }
            // the track as a line: the part that plays, and where it starts
            Rectangle {
                width: parent.width; height: 34; radius: Rink.radius; color: Rink.panel2
                Rectangle { visible: !!v.t; x: v.t ? parent.width * v.t.start / v.t.dur : 0; width: v.t ? parent.width * (Util.trackEnd(v.t) - v.t.start) / v.t.dur : 0; height: parent.height; color: Rink.mix(list.accent, Rink.panel2, 0.35); radius: Rink.radius }
                Rectangle { visible: v.nowThis; x: v.t ? parent.width * Math.min(1, Engine.pos / v.t.dur) : 0; width: 2; height: parent.height; color: Rink.strong }
                Rectangle { visible: !!v.t; x: v.t ? parent.width * v.t.start / v.t.dur - 2 : 0; width: 4; height: parent.height; color: list.accent }
            }
            Row { spacing: 30
                Column { Txt { text: qsTr("Start"); u: true; px: 11; color: Rink.mute }
                         Txt { objectName: "start-value"; text: v.t ? Util.fmt1(v.t.start) : ""; num: true; px: 26; font.weight: Font.Bold; color: Rink.strong } }
                Column { Txt { text: qsTr("Plays"); u: true; px: 11; color: Rink.mute }
                         Txt { text: v.t ? (v.t.len ? v.t.len.toFixed(1) + " s" : qsTr("to the end")) : ""; num: true; px: 26; font.weight: Font.Bold; color: Rink.strong } }
                Column { Txt { text: qsTr("Length"); u: true; px: 11; color: Rink.mute }
                         Txt { text: v.t ? Util.fmt(v.t.dur) : ""; num: true; px: 26; font.weight: Font.Bold; color: Rink.strong } }
            }
            Flow { width: parent.width; spacing: 8
                Btn { objectName: "btn-preview"; kind: "acc"; icon: "play"; text: qsTr("Preview from start"); onClicked: Engine.preview(v.slotId, v.sel) }
                Btn { objectName: "btn-setstart"; text: qsTr("Start = playhead"); enabled: v.nowThis; onClicked: Engine.setStart(v.slotId, v.sel, Engine.pos) }
                Btn { objectName: "btn-nudge-back"; text: "−0.5 s"; onClicked: Engine.nudgeStart(v.slotId, v.sel, -0.5) }
                Btn { objectName: "btn-nudge-fwd"; text: "+0.5 s"; onClicked: Engine.nudgeStart(v.slotId, v.sel, 0.5) }
            }
            Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                  text: v.t && v.t.src === "spotify" ? qsTr("Spotify gives no audio to draw: the line shows position only, and the start is sent as position_ms.")
                                                     : qsTr("Preview doesn't mark the track as played. Start = playhead works while this track plays.") }
        }
    }
}
