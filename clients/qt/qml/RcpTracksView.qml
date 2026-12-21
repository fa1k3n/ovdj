import QtQuick
import QtQuick.Controls.Basic
import RinkDJ.Core

// Tracks on RCP (#23), in the engine's look (DC-08): a pad's songs and where each starts and ends, from the server. Add
// a Spotify link or a song of the music folder; move the start or the end by half a second, or to where the song plays
// now; preview it from its start, as it will play, without marking it played (#77).
Item {
    id: v
    objectName: "view-tracks"
    property string addr: ""
    property int sel: 0
    // reads lanes so that it follows every change
    readonly property var s: RcpViews.lanes.find(x => x.addr === addr) || RcpViews.lanes[0] || ({ songs: [] })
    readonly property var tracks: s.songs || []
    readonly property var t: tracks.length ? tracks[Math.min(sel, tracks.length - 1)] : null
    // where the selected song plays now (s), or -1; again every quarter second
    readonly property real head: (RcpGame.tick, t ? RcpViews.playhead(s.addr, t.clip) : -1)

    Flow {
        id: tabs
        width: parent.width
        spacing: 8
        Repeater {
            model: RcpViews.lanes
            Btn {
                required property var modelData
                required property int index
                objectName: "tab-" + index
                text: modelData.name
                kind: modelData.addr === v.s.addr ? "acc" : ""
                size: 13
                onClicked: { v.addr = modelData.addr; v.sel = 0 }
            }
        }
    }

    // add a Spotify track, album or playlist, or a song of the music folder, to this pad (SP-06, SP-07)
    Row {
        id: add
        anchors.top: tabs.bottom; anchors.topMargin: 12
        width: parent.width; spacing: 8
        Field { id: link; objectName: "add-link"; width: parent.width - addBtn.width - 8
                placeholderText: qsTr("Paste a Spotify link, or a song of the music folder, to add it to %1").arg(v.s.name || "")
                onAccepted: addBtn.clicked() }
        Btn { id: addBtn; objectName: "btn-add-link"; height: 40; kind: "acc"; text: qsTr("Add"); enabled: link.text.trim() !== "" && !!v.s.addr
              onClicked: { if (RcpViews.add(v.s.addr, link.text)) link.text = "" } }
    }

    Panel {
        id: list
        anchors.top: add.bottom; anchors.topMargin: 14; anchors.bottom: parent.bottom
        width: parent.width * 0.55
        title: (v.s.name || "") + (v.s.auto ? " · " + qsTr("back to back") : "")
        accent: Rink.lane(v.s.color)
        Txt { visible: v.tracks.length === 0; text: RcpViews.lanes.length ? qsTr("No songs yet: add one above.") : qsTr("No pads yet: load a game type in Settings."); color: Rink.mute }
        ListView {
            id: lv
            anchors.fill: parent
            clip: true
            model: v.tracks
            delegate: Rectangle {
                required property var modelData
                required property int index
                objectName: "track-" + index
                property string text: modelData.title
                width: lv.width; height: 50
                radius: Rink.radius / 2
                color: index === v.sel ? Rink.panel2 : "transparent"
                border.width: index === v.sel ? 1 : 0
                border.color: list.accent
                Row {
                    x: 6; spacing: 10; anchors.verticalCenter: parent.verticalCenter
                    Cover { title: modelData.title; played: modelData.st === "x"; size: 34; anchors.verticalCenter: parent.verticalCenter }
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        Txt { width: lv.width - 240; text: modelData.title; color: modelData.missing ? Rink.mute : Rink.strong; px: 14; font.weight: Font.DemiBold }
                        Txt { width: lv.width - 240; text: modelData.missing ? qsTr("not in the music folder") : modelData.artist; color: modelData.missing ? Rink.warn : Rink.mute; px: 12 }
                    }
                }
                Row {
                    anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; spacing: 16
                    Txt { text: modelData.src; u: true; px: 11; color: Rink.mute }
                    Txt { objectName: "track-" + index + "-start"; text: Util.fmt1(modelData.start) + (modelData.end > 0 ? " – " + Util.fmt1(modelData.end) : ""); num: true; px: 13 }
                    Txt { text: modelData.st === "x" ? "✓" : modelData.st === "p" ? "▶" : " "; width: 12; color: Rink.ok }
                }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: v.sel = index }
            }
        }
    }

    Panel {
        anchors.top: list.top; anchors.bottom: list.bottom
        anchors.left: list.right; anchors.leftMargin: 14; anchors.right: parent.right
        title: qsTr("Start and end")
        accent: list.accent
        Column {
            width: parent.width
            spacing: 14
            visible: !!v.t
            Row { spacing: 12
                Cover { title: v.t ? v.t.title : ""; size: 56 }
                Column { anchors.verticalCenter: parent.verticalCenter
                    Txt { objectName: "edit-title"; text: v.t ? v.t.title : ""; color: Rink.strong; px: 20; font.weight: Font.Bold }
                    Txt { text: v.t ? (v.t.artist ? v.t.artist + " · " : "") + v.t.src : ""; color: Rink.mute; px: 13 } } }
            // the song as a line: the part that plays (start to end), and where it plays now
            Rectangle {
                width: parent.width; height: 34; radius: Rink.radius; color: Rink.panel2
                readonly property real dur: v.t && v.t.length > 0 ? v.t.length : 0
                readonly property real end: v.t && v.t.end > 0 ? v.t.end : dur
                Rectangle { visible: parent.dur > 0; x: parent.dur ? parent.width * v.t.start / parent.dur : 0; width: parent.dur ? parent.width * (parent.end - v.t.start) / parent.dur : 0; height: parent.height; color: Rink.mix(list.accent, Rink.panel2, 0.35); radius: Rink.radius }
                Rectangle { objectName: "playhead"; visible: v.head >= 0 && parent.dur > 0; x: parent.dur ? parent.width * Math.min(1, v.head / parent.dur) : 0; width: 2; height: parent.height; color: Rink.strong }
                Rectangle { visible: parent.dur > 0; x: parent.dur ? parent.width * v.t.start / parent.dur - 2 : 0; width: 4; height: parent.height; color: list.accent }
                Rectangle { objectName: "end-mark"; visible: parent.dur > 0 && !!v.t && v.t.end > 0; x: parent.dur ? parent.width * parent.end / parent.dur - 2 : 0; width: 4; height: parent.height; color: list.accent }
            }
            Row { spacing: 30
                Column { Txt { text: qsTr("Start"); u: true; px: 11; color: Rink.mute }
                         Txt { objectName: "start-value"; text: v.t ? Util.fmt1(v.t.start) : ""; num: true; px: 26; font.weight: Font.Bold; color: Rink.strong } }
                Column { Txt { text: qsTr("End"); u: true; px: 11; color: Rink.mute }
                         Txt { objectName: "end-value"; text: v.t && v.t.end > 0 ? Util.fmt1(v.t.end) : qsTr("the end"); num: true; px: 26; font.weight: Font.Bold; color: Rink.strong } }
                Column { Txt { text: qsTr("Plays"); u: true; px: 11; color: Rink.mute }
                         Txt { objectName: "plays-value"; num: true; px: 26; font.weight: Font.Bold; color: Rink.strong
                               text: !v.t || !v.t.length ? "–" : Util.fmt((v.t.end > 0 ? v.t.end : v.t.length) - v.t.start) } }
                Column { Txt { text: qsTr("Length"); u: true; px: 11; color: Rink.mute }
                         Txt { text: v.t && v.t.length ? Util.fmt(v.t.length) : "–"; num: true; px: 26; font.weight: Font.Bold; color: Rink.strong } }
            }
            Flow { width: parent.width; spacing: 8
                Txt { text: qsTr("Start"); u: true; px: 11; color: Rink.mute; width: 40; height: 40; verticalAlignment: Text.AlignVCenter }
                Btn { objectName: "btn-setstart"; text: qsTr("Start = playhead"); enabled: v.head >= 0; onClicked: RcpViews.startAtPlayhead(v.s.addr, v.t.clip) }
                Btn { objectName: "btn-nudge-back"; text: "−0.5 s"; onClicked: RcpViews.nudgeStart(v.s.addr, v.t.clip, -0.5) }
                Btn { objectName: "btn-nudge-fwd"; text: "+0.5 s"; onClicked: RcpViews.nudgeStart(v.s.addr, v.t.clip, 0.5) }
            }
            Flow { width: parent.width; spacing: 8
                Txt { text: qsTr("End"); u: true; px: 11; color: Rink.mute; width: 40; height: 40; verticalAlignment: Text.AlignVCenter }
                Btn { objectName: "btn-setend"; text: qsTr("End = playhead"); enabled: v.head >= 0; onClicked: RcpViews.endAtPlayhead(v.s.addr, v.t.clip) }
                Btn { objectName: "btn-end-back"; text: "−0.5 s"; onClicked: RcpViews.nudgeEnd(v.s.addr, v.t.clip, -0.5) }
                Btn { objectName: "btn-end-fwd"; text: "+0.5 s"; enabled: !!v.t && v.t.end > 0; onClicked: RcpViews.nudgeEnd(v.s.addr, v.t.clip, 0.5) }
                Btn { objectName: "btn-end-none"; text: qsTr("To the end"); enabled: !!v.t && v.t.end > 0; onClicked: RcpViews.clearEnd(v.s.addr, v.t.clip) }
            }
            Flow { width: parent.width; spacing: 8
                Btn { objectName: "btn-preview"; kind: "acc"; icon: "play"; text: qsTr("Preview from start"); enabled: !!v.t && !v.t.missing; onClicked: RcpViews.preview(v.s.addr, v.t.clip) }
                Btn { objectName: "btn-remove"; text: qsTr("Remove"); enabled: !!v.t && v.t.entry > 0; onClicked: RcpViews.removeSong(v.s.addr, v.t.entry) }
            }
            Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                  text: (v.t && v.t.src === "spotify" ? qsTr("Spotify gives no audio to draw: the line shows position only.") + " " : "")
                        + qsTr("Start and end are this song's on this pad; it fades out just before its end. Preview plays it as it will play, without marking it played. The playhead buttons work while the song plays here.") }
        }
    }
}
