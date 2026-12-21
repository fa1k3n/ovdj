import QtQuick
import QtQuick.Controls.Basic
import RinkDJ.Core

// Tracks on RCP (#23) (DC-39): a pad's songs and where each starts and ends, from the server. The song picked is a line
// as wide as the view (TrackLine), with its start and end as handles; CUE starts it where it plays now (#94). It is
// played from its start, as it will play, without marking it played (#77, #82). Under it the pad's songs; add a Spotify
// link or a song of the music folder.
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
    // counts the waveforms the server has sent, so that the line asks again
    property int waves: 0
    Connections { target: RcpViews; function onWaveformsChanged() { v.waves++ } }
    // while a song is dragged: the row it would land on, else -1
    property int dropIndex: -1

    /// The song starts where it is now, next time: the CUE button, and Space.
    function cue() { if (v.head >= 0) RcpViews.startAtPlayhead(v.s.addr, v.t.clip) }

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
            RcpViews.moveSong(s.addr, row.modelData.place, tracks[i].place)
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

    // the song picked: where it starts and ends, on the song itself (#94)
    Panel {
        id: edit
        anchors.top: tabs.bottom; anchors.topMargin: 12
        width: parent.width
        height: Math.max(264, Math.min(340, parent.height * 0.5))
        accent: Rink.lane(v.s.color)
        Txt { visible: !v.t; text: RcpViews.lanes.length ? qsTr("No songs on %1 yet: add one below.").arg(v.s.name || "") : qsTr("No pads yet: load one in Game type."); color: Rink.mute }
        Item {
            anchors.fill: parent
            visible: !!v.t
            Row { id: head; spacing: 12
                RcpCover { objectName: "edit-cover"; song: v.t ? v.t.clip : ""; gray: !!v.t && v.t.st === "x"; side: 46; radius: 8; visible: AppSettings.covers && !!v.t }
                Column { anchors.verticalCenter: parent.verticalCenter
                    Txt { objectName: "edit-title"; width: edit.width - 580; text: v.t ? v.t.title : ""; color: Rink.strong; px: 20; font.weight: Font.Bold }
                    Txt { text: v.t ? (v.t.artist ? v.t.artist + " · " : "") + (v.t.src === "spotify" ? "Spotify" : qsTr("music folder")) : ""; color: Rink.mute; px: 13 } } }
            SongLevel { id: level; clip: v.t ? v.t.clip : ""; anchors.right: parent.right; anchors.verticalCenter: head.verticalCenter }
            Txt { objectName: "plays-value"; anchors.right: level.left; anchors.rightMargin: 20; anchors.verticalCenter: head.verticalCenter; px: 13; num: true; color: Rink.mute
                  text: !v.t || !v.t.length ? "" : qsTr("Plays %1 of %2").arg(Util.fmt1((v.t.end > 0 ? v.t.end : v.t.length) - v.t.start)).arg(Util.fmt1(v.t.length)) }
            TrackLine {
                id: line
                anchors.top: head.bottom; anchors.topMargin: 6; anchors.bottom: keys.top; anchors.bottomMargin: 6
                width: parent.width
                length: v.t && v.t.length > 0 ? v.t.length : 0
                start: v.t ? v.t.start : 0
                end: v.t ? v.t.end : 0
                head: v.head
                tint: edit.accent
                peaks: v.t ? (v.waves, RcpViews.waveform(v.t.clip)) : []
                // Space is CUE from here on, not a space in the search
                onSeek: at => { v.forceActiveFocus(); RcpViews.playFrom(v.s.addr, v.t.clip, at) }
                onMoveStart: at => RcpViews.setStart(v.s.addr, v.t.clip, at)
                onMoveEnd: at => RcpViews.setEnd(v.s.addr, v.t.clip, at)
                onStepStart: by => RcpViews.nudgeStart(v.s.addr, v.t.clip, by)
                onStepEnd: by => RcpViews.nudgeEnd(v.s.addr, v.t.clip, by)
            }
            Row {
                id: keys
                anchors.bottom: parent.bottom
                spacing: 10
                // as on a DJ's player: the song starts where it is now
                Rectangle {
                    objectName: "btn-setstart"
                    width: 190; height: 66; radius: Math.min(12, Rink.pillRadius(height))
                    enabled: v.head >= 0
                    color: Rink.warn
                    opacity: enabled ? 1 : 0.45
                    Column { anchors.centerIn: parent
                        Txt { text: qsTr("CUE"); px: 25; font.weight: Font.Bold; color: Rink.bg; anchors.horizontalCenter: parent.horizontalCenter }
                        Txt { objectName: "cue-text"; text: v.head >= 0 ? qsTr("Space: start here, %1").arg(Util.fmt1(v.head)) : qsTr("while the song plays"); px: 12; font.weight: Font.DemiBold; color: Rink.bg; anchors.horizontalCenter: parent.horizontalCenter } }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { v.forceActiveFocus(); v.cue() } }
                }
                // a song that plays for the arena is not stopped from here
                Btn { objectName: "btn-preview"; width: 140; height: 66; size: 17; kind: v.previewing ? "red" : "acc"; icon: v.previewing ? "" : "play"
                      text: v.previewing ? qsTr("Stop") : qsTr("Play"); enabled: !!v.t && (v.previewing || (!v.t.missing && v.head < 0))
                      onClicked: { v.forceActiveFocus(); v.previewing ? RcpViews.stopPreview(v.s.addr) : RcpViews.preview(v.s.addr, v.t.clip) } }
                Btn { objectName: "btn-restart"; height: 66; text: qsTr("Restart"); enabled: v.head >= 0
                      onClicked: { v.forceActiveFocus(); RcpViews.playFrom(v.s.addr, v.t.clip, v.t.start) } }
                Btn { objectName: "btn-setend"; height: 66; text: qsTr("End here"); enabled: v.head >= 0; onClicked: RcpViews.endAtPlayhead(v.s.addr, v.t.clip) }
                Btn { objectName: "btn-end-none"; height: 66; text: qsTr("Play to the end"); enabled: !!v.t && v.t.end > 0; onClicked: RcpViews.clearEnd(v.s.addr, v.t.clip) }
            }
            Btn { objectName: "btn-remove"; anchors.right: parent.right; anchors.bottom: parent.bottom; height: 66; text: qsTr("Remove"); enabled: !!v.t && v.t.entry > 0; onClicked: RcpViews.removeSong(v.s.addr, v.t.entry) }
            Txt { objectName: "remove-hint"; visible: !!v.t; anchors.left: keys.right; anchors.leftMargin: 14; anchors.right: parent.right; anchors.rightMargin: 120; anchors.verticalCenter: keys.verticalCenter
                  wrapMode: Text.WordWrap; elide: Text.ElideRight; maximumLineCount: 4; px: 12; color: Rink.mute
                  text: v.t && v.t.st === "p" ? qsTr("It plays now: stop it before removing it.")
                      : v.t && v.t.st === "x" ? qsTr("Played: it stays on the pad, and cannot be removed until New game.")
                                              : qsTr("Drag the yellow handles, or click one and use the arrow keys. Click in the song to play from there.") }
        }
    }

    Panel {
        id: list
        anchors.top: edit.bottom; anchors.topMargin: 12; anchors.bottom: parent.bottom
        width: parent.width
        accent: edit.accent
        Item {
            id: add
            width: parent.width; height: 40
            z: 5
            Txt { anchors.verticalCenter: parent.verticalCenter; px: 13; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("Songs on %1").arg(v.s.name || "") + (v.s.auto ? " · " + qsTr("back to back") : "") }
            // add a Spotify track, album or playlist, or a song of the music folder, to this pad (SP-06, SP-07)
            Row {
                anchors.right: parent.right; spacing: 8
                Field { id: link; objectName: "add-link"; width: Math.min(520, add.width * 0.5)
                        placeholderText: qsTr("Search the music folder, or paste a Spotify link")
                        readonly property bool isLink: /^(http|spotify:)/i.test(text.trim())
                        readonly property var hits: isLink || text.trim().length < 2 ? [] : RcpViews.findSongs(text, 6)
                        property int pick: 0       // the song Enter and Add take
                        onTextChanged: pick = 0
                        Keys.onDownPressed: pick = Math.min(hits.length - 1, pick + 1)
                        Keys.onUpPressed: pick = Math.max(0, pick - 1)
                        onAccepted: add.take(pick) }
                Btn { id: addBtn; objectName: "btn-add-link"; height: 40; kind: "acc"; text: qsTr("Add"); enabled: link.text.trim() !== "" && !!v.s.addr
                      onClicked: add.take(link.pick) }
            }
            /// Adds a song found, or else what is written: a link, or a clip's whole name.
            function take(i) { if (v.s.addr && RcpViews.add(v.s.addr, link.hits[i] ? link.hits[i].clip : link.text)) link.text = "" }
            // what is found, under the field: beside it, not in it, or the field takes the clicks
            Rectangle {
                x: link.parent.x + link.x; y: link.height + 4; width: link.width; height: hits.height + 8
                radius: Rink.radius; color: Rink.panel2; border.width: 1; border.color: Rink.line
                visible: link.hits.length > 0
                Column { id: hits; x: 4; y: 4; width: parent.width - 8
                    Repeater { model: link.hits
                        Rectangle { required property var modelData; required property int index
                            objectName: "add-found-" + index
                            property string text: modelData.title
                            width: hits.width; height: 32; radius: Rink.radius / 2; color: index === link.pick ? Rink.line : "transparent"
                            Txt { x: 10; width: parent.width - 80; anchors.verticalCenter: parent.verticalCenter; text: modelData.title; px: 13; color: Rink.strong }
                            Txt { anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; text: modelData.length ? Util.fmt(modelData.length) : ""; num: true; px: 12; color: Rink.mute }
                            MouseArea { anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onEntered: link.pick = index; onClicked: add.take(index) } } } }
            }
        }
        ListView {
            id: lv
            anchors.top: add.bottom; anchors.topMargin: 8; anchors.bottom: parent.bottom
            width: parent.width
            clip: true
            // by place: a change on the pad never rebuilds the rows, so the list stays where it is and a drag goes on
            model: v.tracks.length
            delegate: Rectangle {
                id: row
                readonly property var modelData: v.tracks[index] || ({ title: "", artist: "", clip: "", src: "", st: "", entry: 0, start: 0, end: 0 })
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
}
