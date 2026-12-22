import QtQuick
import QtQuick.Controls.Basic
import Puckspin.Core

// Media (#122): the music library, not one pad. The songs of the music folder and the Spotify tracks known, found by
// every word typed or by a link; the one picked is a line as wide as the view (TrackLine) with its own in and out
// points as handles, which belong to the song on the server and go with it to every lane it is added to (POINTS). It is
// heard on the first lane that plays nothing for the arena, from its in point, and changes nothing there. Added to a
// lane by a press of the lane's name; in the set list it is dragged in from the drawer.
Item {
    id: v
    objectName: "view-tracks"
    property string clip: ""
    readonly property var found: (Rcp.tracksRev, Rcp.clips, RcpViews.linked, RcpViews.library(search.text))
    readonly property var song: found.find(s => s.clip === clip) || found[0] || null
    readonly property string picked: song ? song.clip : ""
    readonly property bool spotify: picked.startsWith("spotify:")
    readonly property real length: song && song.length > 0 ? song.length : 0
    // the song's own points, s; 0: none
    readonly property var own: RcpViews.points[picked] || ({ in: 0, out: 0 })
    readonly property var lanes: RcpViews.lanes.filter(l => !l.pad)
    // where it is heard: the lane it is heard on now, else the first that plays nothing for the arena
    property string heard: ""
    readonly property var ear: lanes.find(l => l.addr === heard && l.preview) || lanes.find(l => !l.mixes.some(m => m.st === "p")) || lanes[0] || null
    readonly property bool previewing: !!ear && !!ear.preview && ear.preview === picked
    readonly property real head: (RcpGame.tick, previewing ? RcpViews.playhead(ear.addr, picked) : -1)
    // what plays for the arena (#138): the songs, and first the one chosen when Media opens, else the song they had last.
    // From then on Media follows the user: a song that starts moves the mark alone.
    readonly property var sounding: {
        const on = lanes.filter(l => l.sounds), out = []
        for (const l of on.filter(l => !l.paused).concat(on.filter(l => l.paused)))
            for (const m of l.mixes)
                for (const s of m.songs)
                    if (s.st === "p") out.push(s.clip)
        return out
    }
    property bool opened: false
    property bool touched: false // the list stays where the user has it
    function inSight() { const i = found.findIndex(s => s.clip === picked); if (!touched && i >= 0) list.positionViewAtIndex(i, ListView.Center) }
    onFoundChanged: if (!touched) Qt.callLater(inSight)
    Component.onCompleted: { clip = sounding[0] || RcpViews.mediaSong; opened = true; if (picked) RcpViews.mediaSong = picked; Qt.callLater(inSight) }
    property int waves: 0
    Connections { target: RcpViews; function onWaveformsChanged() { v.waves++ } }

    function listen(from) {
        if (!ear || !picked) return
        heard = ear.addr
        RcpViews.playFrom(ear.addr, picked, from)
    }
    function stop() { if (previewing) RcpViews.stopPreview(ear.addr) }
    /// Space: heard from its in point, or stopped.
    function space() { previewing ? stop() : listen(own.in) }
    onPickedChanged: { if (opened && picked) RcpViews.mediaSong = picked; if (ear && ear.preview && heard) RcpViews.stopPreview(heard) }
    Component.onDestruction: if (previewing) RcpViews.stopPreview(ear.addr)

    // ---- the library
    Panel {
        id: shelf
        width: Math.max(300, Math.min(420, parent.width * .32)); height: parent.height
        Field {
            id: search
            objectName: "media-search"
            width: parent.width
            placeholderText: qsTr("Search, or paste a link")
            readonly property bool isLink: /^(http|spotify:)/i.test(text.trim())
            onTextEdited: v.touched = true
            onTextChanged: if (/^(http|spotify:)/i.test(text.trim())) RcpViews.lookUp(text) // not isLink: it may not have followed yet
        }
        ListView {
            id: list
            anchors.top: search.bottom; anchors.topMargin: 8; anchors.bottom: tip.top; anchors.bottomMargin: 8
            width: parent.width
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { }
            model: v.found
            onMovementStarted: v.touched = true
            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index
                readonly property var p: RcpViews.points[modelData.clip]
                readonly property bool on: modelData.clip === v.picked
                objectName: "media-song-" + index
                property string text: modelData.title
                width: list.width; height: 52; radius: Rink.radius / 2
                color: on ? Rink.panel2 : over.containsMouse ? Qt.alpha(Rink.line, .5) : "transparent"
                border.width: on ? 1 : 0; border.color: Rink.acc
                RcpCover { id: pic; x: 6; visible: AppSettings.covers; song: row.modelData.clip; side: 38; radius: 6; anchors.verticalCenter: parent.verticalCenter }
                Column {
                    anchors.left: pic.visible ? pic.right : parent.left; anchors.leftMargin: 10; anchors.right: len.left; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                    Txt { width: parent.width; text: row.modelData.title; px: 14; font.weight: Font.Medium; color: Rink.strong }
                    PlayingMark { objectName: row.objectName + "-playing"; visible: v.sounding.includes(row.modelData.clip); px: 11; tint: Rink.acc; text: qsTr("playing")
                                  moving: RcpViews.lanes.some(l => l.sounds && !l.paused) }
                    Txt { objectName: row.objectName + "-points"; visible: !!row.p; width: parent.width; px: 11; num: true; color: Rink.mute
                          text: row.p ? Util.fmt1(row.p.in) + " – " + (row.p.out > 0 ? Util.fmt1(row.p.out) : qsTr("end")) : "" }
                }
                Txt { id: len; anchors.right: parent.right; anchors.rightMargin: 10; height: parent.height; text: row.modelData.length ? Util.fmt(row.modelData.length) : ""; num: true; px: 12; color: Rink.mute }
                MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { v.touched = true; v.clip = row.modelData.clip; v.forceActiveFocus() } }
            }
        }
        Txt { id: tip; objectName: "media-tip"; anchors.bottom: parent.bottom; width: parent.width; px: 13; color: Rink.mute; wrapMode: Text.Wrap
              text: list.count ? (list.count === 1 ? qsTr("1 song") : qsTr("%1 songs").arg(list.count)) : search.isLink ? qsTr("Looking up the link …") : search.text ? qsTr("Nothing found.") : qsTr("The music folder is empty.") }
    }

    // ---- the song picked: its own in and out points
    Panel {
        id: edit
        anchors.left: shelf.right; anchors.leftMargin: 12; anchors.right: parent.right
        height: parent.height - lanesBox.height - 12
        Txt { visible: !v.song; text: qsTr("Pick a song at the left."); color: Rink.mute }
        Item {
            anchors.fill: parent
            visible: !!v.song
            Row { id: head; spacing: 12
                RcpCover { objectName: "edit-cover"; song: v.picked; side: 46; radius: 8; visible: AppSettings.covers && !!v.song }
                Column { anchors.verticalCenter: parent.verticalCenter
                    Txt { objectName: "edit-title"; width: edit.width - 560; text: v.song ? v.song.title : ""; color: Rink.strong; px: 20; font.weight: Font.Bold }
                    Txt { text: v.spotify ? "Spotify" : qsTr("music folder"); color: Rink.mute; px: 13 } } }
            SongLevel { id: level; clip: v.song ? v.song.clip : ""; anchors.right: parent.right; anchors.verticalCenter: head.verticalCenter }
            Txt { objectName: "plays-value"; anchors.right: level.left; anchors.rightMargin: 20; anchors.verticalCenter: head.verticalCenter; px: 13; num: true; color: Rink.mute
                  text: !v.length ? "" : qsTr("Plays %1 of %2").arg(Util.fmt1((v.own.out > 0 ? v.own.out : v.length) - v.own.in)).arg(Util.fmt1(v.length)) }
            TrackLine {
                id: line
                anchors.top: head.bottom; anchors.topMargin: 6; anchors.bottom: keys.top; anchors.bottomMargin: 6
                width: parent.width
                length: v.length
                start: v.own.in
                end: v.own.out
                head: v.head
                tint: Rink.acc
                peaks: v.picked ? (v.waves, RcpViews.waveform(v.picked)) : []
                onSeek: at => { v.forceActiveFocus(); v.listen(at) }
                onMoveStart: at => RcpViews.setIn(v.picked, at)
                onMoveEnd: at => RcpViews.setOut(v.picked, at)
                onStepStart: by => RcpViews.nudgeIn(v.picked, by)
                onStepEnd: by => RcpViews.nudgeOut(v.picked, by)
            }
            Row {
                id: keys
                anchors.bottom: parent.bottom
                spacing: 10
                // a song that plays for the arena is not stopped from here
                Btn { objectName: "btn-preview"; width: 140; height: 58; size: 17; kind: v.previewing ? "red" : "acc"; icon: v.previewing ? "" : "play"
                      text: v.previewing ? qsTr("Stop") : qsTr("Play"); enabled: !!v.ear && !!v.song
                      onClicked: { v.forceActiveFocus(); v.space() } }
                Btn { objectName: "btn-setin"; height: 58; text: qsTr("In here"); enabled: v.head >= 0; onClicked: RcpViews.setIn(v.picked, v.head) }
                Btn { objectName: "btn-setout"; height: 58; text: qsTr("Out here"); enabled: v.head > v.own.in; onClicked: RcpViews.setOut(v.picked, v.head) }
                Btn { objectName: "btn-in-none"; height: 58; text: qsTr("From the start"); enabled: v.own.in > 0; onClicked: RcpViews.setIn(v.picked, 0) }
                Btn { objectName: "btn-out-none"; height: 58; text: qsTr("To the end"); enabled: v.own.out > 0; onClicked: RcpViews.setOut(v.picked, v.length) }
            }
            Txt { anchors.left: keys.right; anchors.leftMargin: 14; anchors.right: parent.right; anchors.verticalCenter: keys.verticalCenter
                  wrapMode: Text.WordWrap; maximumLineCount: 3; elide: Text.ElideRight; px: 12; color: Rink.mute
                  text: qsTr("In and out belong to the song: it has them in every lane it is added to. In a lane they are changed for that place alone.") }
        }
    }

    // ---- added to a lane, last
    Panel {
        id: lanesBox
        anchors.left: edit.left; anchors.right: parent.right; anchors.bottom: parent.bottom
        height: Math.min(170, put.height + 64)
        Txt { id: say; text: qsTr("Add to a lane"); px: 13; font.weight: Font.DemiBold; color: Rink.mute }
        Flow {
            id: put
            anchors.top: say.bottom; anchors.topMargin: 10; width: parent.width; spacing: 8
            Repeater {
                model: v.lanes
                Btn {
                    required property var modelData
                    objectName: "media-add-" + modelData.addr
                    text: modelData.name; size: 13; enabled: !!v.song; width: implicitWidth + 14
                    Rectangle { x: 9; width: 4; height: parent.height - 16; anchors.verticalCenter: parent.verticalCenter; radius: 2; color: Rink.lane(parent.modelData.color) }
                    onClicked: RcpViews.add(modelData.addr, v.picked)
                }
            }
        }
    }
}
