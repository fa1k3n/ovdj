import QtQuick
import QtQuick.Controls.Basic
import RinkDJ.Core

// Tracks on RCP (#23) (DC-39): a pad's songs and where each starts and ends, from the server. Add
// a Spotify link or a song of the music folder; move the start or the end by half a second, or to where the song plays
// now; preview it from its start, as it will play, without marking it played, and stop the preview (#77, #82).
// The cue and the waiting songs are dragged to another place or taken off with ✕ (#82).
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
    // the selected song is being previewed on its pad now
    readonly property bool previewing: !!t && !!s.preview && s.preview === t.clip
    // while a song is dragged: the row it would land on, else -1
    property int dropIndex: -1

    // the row a dragged row's middle is over; a played or playing row means the top of what can move (the cue)
    function dropTarget(row) {
        let i = lv.indexAt(10, row.y + row.height / 2 + row.dy)
        if (i < 0)
            i = row.y + row.dy < 0 ? 0 : tracks.length - 1
        while (i < tracks.length - 1 && tracks[i].entry <= 0)
            ++i
        return i
    }
    function drop(row) {
        const i = dropTarget(row)
        dropIndex = -1
        if (i >= 0 && tracks[i].entry > 0 && tracks[i].entry !== row.modelData.entry) {
            RcpViews.moveSong(s.addr, row.modelData.entry, tracks[i].entry)
            sel = i
        }
    }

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
                id: row
                required property var modelData
                required property int index
                objectName: "track-" + index
                property string text: modelData.title
                // the cue and the waiting songs: dragged to another place, or taken off
                readonly property bool movable: modelData.entry > 0
                property real dy: 0
                width: lv.width; height: 50
                radius: Rink.radius / 2
                z: hand.dragging ? 10 : 0
                color: hand.dragging ? Rink.panel2 : index === v.sel ? Rink.panel2 : "transparent"
                border.width: index === v.sel || index === v.dropIndex ? 1 : 0
                border.color: index === v.dropIndex ? Rink.strong : list.accent
                opacity: hand.dragging ? 0.85 : 1
                transform: Translate { y: hand.dragging ? row.dy : 0 }
                // a click selects; a movable row is dragged up or down (the list does not take the drag from it:
                // it scrolls with the wheel). Under the ✕, so that it gets its own clicks.
                MouseArea {
                    id: hand
                    anchors.fill: parent
                    preventStealing: row.movable
                    cursorShape: row.movable ? (dragging ? Qt.ClosedHandCursor : Qt.OpenHandCursor) : Qt.PointingHandCursor
                    property bool dragging: false
                    property real startY: 0
                    // where the pointer is in the list: it stays put while the row moves under it
                    function listY(m) { return mapToItem(lv, m.x, m.y).y }
                    onPressed: m => { startY = listY(m); dragging = false }
                    onPositionChanged: m => {
                        if (!row.movable)
                            return
                        const dy = listY(m) - startY
                        if (!dragging && Math.abs(dy) > 8) {
                            dragging = true
                            v.sel = row.index
                        }
                        if (dragging) {
                            row.dy = dy
                            v.dropIndex = v.dropTarget(row)
                        }
                    }
                    onReleased: {
                        if (dragging)
                            v.drop(row)
                        else
                            v.sel = row.index
                        dragging = false
                        row.dy = 0
                    }
                    onCanceled: { dragging = false; row.dy = 0; v.dropIndex = -1 }
                }
                Row {
                    x: 6; spacing: 10; anchors.verticalCenter: parent.verticalCenter
                    Txt { objectName: "track-" + row.index + "-grip"; width: 10; text: row.movable ? "⋮⋮" : ""; px: 13; color: Rink.mute; anchors.verticalCenter: parent.verticalCenter }
                    RcpCover { song: row.modelData.clip; gray: row.modelData.st === "x"; side: 34; radius: 6; visible: AppSettings.covers; anchors.verticalCenter: parent.verticalCenter }
                    Column {
                        anchors.verticalCenter: parent.verticalCenter
                        Txt { width: lv.width - 300; text: row.modelData.title; color: row.modelData.missing ? Rink.mute : Rink.strong; px: 14; font.weight: Font.DemiBold }
                        Txt { width: lv.width - 300; text: row.modelData.missing ? qsTr("not in the music folder") : row.modelData.artist; color: row.modelData.missing ? Rink.warn : Rink.mute; px: 12 }
                    }
                }
                Row {
                    anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; spacing: 14
                    Txt { text: row.modelData.src; u: true; px: 11; color: Rink.mute; anchors.verticalCenter: parent.verticalCenter }
                    Txt { objectName: "track-" + row.index + "-start"; text: Util.fmt1(row.modelData.start) + (row.modelData.end > 0 ? " – " + Util.fmt1(row.modelData.end) : ""); num: true; px: 13; anchors.verticalCenter: parent.verticalCenter }
                    Txt { objectName: "track-" + row.index + "-mark"; anchors.verticalCenter: parent.verticalCenter; width: 12; color: Rink.ok
                          text: row.modelData.st === "x" ? "✓" : row.modelData.st === "p" ? "▶" : row.modelData.clip === v.s.preview ? "▷" : " " }
                    Item {
                        width: 30; height: 30; anchors.verticalCenter: parent.verticalCenter
                        Btn { objectName: "track-" + row.index + "-remove"; visible: row.movable; text: "✕"; height: 30; size: 13
                              onClicked: RcpViews.removeSong(v.s.addr, row.modelData.entry) }
                    }
                }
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
                RcpCover { objectName: "edit-cover"; song: v.t ? v.t.clip : ""; gray: !!v.t && v.t.st === "x"; side: 56; radius: 8; visible: AppSettings.covers && !!v.t }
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
                Column { Txt { text: qsTr("Now"); u: true; px: 11; color: Rink.mute }
                         Txt { objectName: "now-value"; text: v.head >= 0 ? Util.fmt1(v.head) : "–"; num: true; px: 26; font.weight: Font.Bold; color: v.head >= 0 ? Rink.acc : Rink.mute } }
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
                Btn { objectName: "btn-preview"; kind: v.previewing ? "red" : "acc"; icon: v.previewing ? "" : "play"
                      text: v.previewing ? qsTr("Stop preview") : qsTr("Preview from start"); enabled: !!v.t && (v.previewing || !v.t.missing)
                      onClicked: v.previewing ? RcpViews.stopPreview(v.s.addr) : RcpViews.preview(v.s.addr, v.t.clip) }
                Btn { objectName: "btn-remove"; text: qsTr("Remove"); enabled: !!v.t && v.t.entry > 0; onClicked: RcpViews.removeSong(v.s.addr, v.t.entry) }
            }
            Txt { objectName: "remove-hint"; visible: !!v.t && v.t.entry <= 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                  text: v.t && v.t.st === "p" ? qsTr("It plays now: stop it before removing it.")
                                              : qsTr("A played song stays on the pad, grayed, until New game: it cannot be removed. In Planning a click plays it again.") }
            Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                  text: (v.t && v.t.src === "spotify" ? qsTr("Spotify gives no audio to draw: the line shows position only.") + " " : "")
                        + qsTr("Start and end are this song's on this pad; it fades out just before its end. Preview plays it as it will play, without marking it played. The playhead buttons work while the song plays here.") }
        }
    }
}
