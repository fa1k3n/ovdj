import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// The song list (#134), Media's and the Set list's: the songs of the music folder and the Spotify tracks known, found by
// every word typed or by a link; as a plain list, with covers, or as a grid of covers; filtered and sorted. Each song has
// a mark for where it comes from. What a press on a song does is its owner's: `hand`, an item laid over each one, whose
// parent has `song` and `index`.
Item {
    id: v
    property string name
    property string picked: ""
    property var sounding: [] // the clips that play for the arena
    property bool moving: true // … and are not paused
    property Component hand
    property Component handAll: null // the same, laid over all songs of a link, which are then first (#922); its parent has `songs` and `text`
    property string hint: "" // after the number of songs
    signal touched() // the user searched, filtered or scrolled
    readonly property var songs: (OvcpViews.songsRev, OvcpViews.library(search.text, AppSettings.songSort, AppSettings.songDown))
    readonly property string view: AppSettings.songView === "grid" && !AppSettings.covers ? "covers" : AppSettings.songView
    readonly property bool tight: width < 264
    /// Scrolls to a song: to the middle, or no further than it must.
    readonly property alias grid: grid
    function show(i, middle) { if (i >= 0) grid.positionViewAtIndex(i, middle ? GridView.Center : GridView.Contain) }

    // The songs may come again while the list is looked at (a tempo was measured): it stays where it is, unless something
    // else was asked for.
    property string was: ""
    property string asked: ""
    function fill() {
        const all = JSON.stringify(songs), ask = JSON.stringify([search.text, OvcpViews.songFilter, AppSettings.songSort, AppSettings.songDown])
        if (all === was) return
        const y = grid.contentY, same = ask === asked
        was = all; asked = ask
        grid.model = songs
        grid.forceLayout()
        if (same) grid.contentY = Math.max(0, Math.min(y, grid.contentHeight - grid.height))
    }
    onSongsChanged: fill()
    /// Its page is left (#416): nothing is searched for, and it is at its top, when it is opened again.
    function rest() { search.text = ""; open.shown = false; menu.close(); grid.positionViewAtBeginning() }
    Component.onCompleted: fill()

    Field {
        id: search
        objectName: v.name + "-search"
        width: parent.width
        placeholderText: qsTr("Search, or paste a link")
        readonly property bool isLink: /^(http|spotify:)/i.test(text.trim())
        onTextEdited: v.touched()
        onTextChanged: if (/^(http|spotify:)/i.test(text.trim())) OvcpViews.lookUp(text) // not isLink: it may not have followed yet
    }

    component Tool: Rectangle {
        id: tool
        property bool on: false
        property string icon
        property string text
        property string count: ""
        signal clicked()
        width: inside.width + 18; height: 32; radius: 9
        color: on ? Rink.mix(Rink.acc, Rink.panel, .3) : over.containsMouse ? Rink.line : "transparent"
        border.width: 1; border.color: on ? Rink.acc : Rink.line
        Row {
            id: inside
            anchors.centerIn: parent; spacing: 6
            OvcpIcon { size: 16; stroke: 2; name: tool.icon; color: tool.on ? Rink.strong : Rink.ink; anchors.verticalCenter: parent.verticalCenter }
            Txt { visible: !v.tight; text: tool.text; px: 13; font.weight: Font.DemiBold; color: tool.on ? Rink.strong : Rink.ink; anchors.verticalCenter: parent.verticalCenter }
            Rectangle { visible: !!tool.count; width: Math.max(16, n.implicitWidth + 10); height: 16; radius: 8; color: Rink.acc; anchors.verticalCenter: parent.verticalCenter
                        Txt { id: n; anchors.centerIn: parent; text: tool.count; px: 11; font.weight: Font.Bold; color: Rink.accInk } }
        }
        Hit { id: over; onClicked: tool.clicked() }
    }
    readonly property var sorts: [
        { is: "name", text: qsTr("Name"), up: qsTr("A to Z"), down: qsTr("Z to A") },
        { is: "artist", text: qsTr("Artist"), up: qsTr("A to Z"), down: qsTr("Z to A") },
        { is: "length", text: qsTr("Length"), up: qsTr("short first"), down: qsTr("long first") },
        { is: "tempo", text: qsTr("Tempo"), up: qsTr("slow first"), down: qsTr("fast first") },
        { is: "added", text: qsTr("Recently added"), brief: qsTr("Added"), up: qsTr("old first"), down: qsTr("new first") }]
    Item {
        id: bar
        anchors.top: search.bottom; anchors.topMargin: 8; width: parent.width; height: 32
        Row {
            spacing: 6
            Tool { id: open; objectName: v.name + "-filter"; icon: "M4 6h16M7 12h10M10 18h4"; text: qsTr("Filter"); count: filter.said.length || ""
                   property bool shown: false
                   on: shown || filter.said.length > 0; onClicked: shown = !shown }
            Tool { objectName: v.name + "-sort"; icon: "M8 5v14M4.500 15.500 8 19l3.500-3.500M14 7h6M14 12h4M14 17h2"; text: { const s = v.sorts.find(s => s.is === AppSettings.songSort); return s.brief || s.text }
                   on: menu.visible; onClicked: menu.visible ? menu.close() : menu.open()
                   Popup {
                       id: menu
                       y: 36; width: 206; padding: 6
                       closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
                       background: Rectangle { radius: 10; color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line }
                       contentItem: Column {
                           Repeater {
                               model: v.sorts
                               Rectangle {
                                   id: way
                                   required property var modelData
                                   readonly property bool on: AppSettings.songSort === modelData.is
                                   objectName: v.name + "-sort-" + modelData.is
                                   property string text: on ? AppSettings.songDown ? modelData.down : modelData.up : ""
                                   width: parent.width; height: 32; radius: 7
                                   color: on ? Rink.mix(Rink.acc, Rink.panel, .3) : pick.containsMouse ? Rink.line : "transparent"
                                   Txt { x: 10; height: parent.height; text: way.modelData.text; px: 14; color: Rink.strong }
                                   Txt { anchors.right: parent.right; anchors.rightMargin: 10; height: parent.height; text: way.text; px: 12; color: Rink.mute }
                                   // the same again: the other way
                                   Hit { id: pick
                                               onClicked: { if (way.on) AppSettings.songDown = !AppSettings.songDown; else { AppSettings.songDown = way.modelData.is === "added"; AppSettings.songSort = way.modelData.is } menu.close(); v.touched() } }
                               }
                           }
                       }
                   } }
        }
        Row {
            anchors.right: parent.right
            Repeater {
                model: [{ is: "list", icon: "M4 6h16M4 12h16M4 18h16" }, { is: "covers", icon: "M4 5h5v5H4zM4 14h5v5H4zM13 7.5h7M13 16.5h7" }, { is: "grid", icon: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z" }]
                Rectangle {
                    id: kind
                    required property var modelData
                    readonly property bool on: v.view === modelData.is
                    objectName: v.name + "-view-" + modelData.is
                    visible: modelData.is !== "grid" || AppSettings.covers
                    width: 31; height: 32; radius: 8
                    color: on ? Rink.mix(Rink.acc, Rink.panel, .3) : look.containsMouse ? Rink.line : "transparent"
                    border.width: 1; border.color: on ? Rink.acc : Rink.line
                    OvcpIcon { anchors.centerIn: parent; size: 17; name: kind.modelData.icon; color: kind.on ? Rink.strong : Rink.mute }
                    Hit { id: look
                                onClicked: { const at = v.songs.findIndex(s => s.clip === v.picked); AppSettings.songView = kind.modelData.is; Qt.callLater(v.show, at, true) } }
                }
            }
        }
    }

    SongFilter {
        id: filter
        name: v.name + "-filter"
        visible: open.shown
        anchors.top: bar.bottom; anchors.topMargin: 8; width: parent.width
        height: visible ? Math.min(implicitHeight, Math.max(120, v.height - 230)) : 0
        onSetChanged: v.touched()
    }
    // closed: what it is set to, each to be taken away
    Flow {
        id: chips
        visible: !open.shown && filter.said.length > 0
        anchors.top: bar.bottom; anchors.topMargin: 8; width: parent.width; height: visible ? implicitHeight : 0
        spacing: 5
        Repeater {
            model: filter.said
            Rectangle {
                id: chip
                required property var modelData
                objectName: v.name + "-chip-" + modelData.key
                property string text: modelData.text
                width: Math.min(chips.width, words.implicitWidth + 32); height: 28; radius: 14
                color: Rink.mix(Rink.acc, Rink.panel, .3); border.width: 1; border.color: Rink.acc
                Txt { id: words; x: 10; width: parent.width - 32; height: parent.height; text: chip.modelData.text; px: 13; num: true; font.weight: Font.Medium; color: Rink.strong }
                Txt { anchors.right: parent.right; anchors.rightMargin: 9; height: parent.height; text: "×"; px: 15; color: off.containsMouse ? Rink.strong : Rink.mute }
                Hit { id: off; onClicked: chip.modelData.keys.forEach(k => OvcpViews.setSongFilter(k, "")) }
            }
        }
    }

    // the plain list's columns
    Item {
        id: head
        anchors.top: open.shown ? filter.bottom : chips.visible ? chips.bottom : bar.bottom; anchors.topMargin: 6
        width: parent.width; height: v.view === "list" ? 20 : 0; visible: height > 0
        component Name: Txt { height: 20; px: 11; font.weight: Font.DemiBold; color: Rink.mute }
        Name { x: 29; text: qsTr("Name, artist") }
        Name { anchors.right: parent.right; anchors.rightMargin: 48; text: qsTr("BPM") }
        Name { anchors.right: parent.right; anchors.rightMargin: 8; text: qsTr("Time") }
    }
    // all songs of a link, to take in one go (#922)
    Rectangle {
        id: every
        objectName: v.name + "-all"
        readonly property var songs: search.isLink && v.handAll ? OvcpViews.linked : []
        readonly property int most: 200 // as many as Engine gives
        property string text: songs.length < most ? qsTr("All %1 songs").arg(songs.length) : qsTr("The first %1 songs").arg(songs.length)
        visible: songs.length > 1
        anchors.top: head.bottom; anchors.topMargin: visible ? 2 : 0
        width: parent.width; height: visible ? 72 : 0; radius: Rink.radius / 2
        color: Rink.panel2; border.width: 1; border.color: Rink.line
        Grid {
            id: four
            visible: AppSettings.covers; x: 6; anchors.verticalCenter: parent.verticalCenter; columns: 2; spacing: 2
            Repeater { model: every.visible ? every.songs.slice(0, 4) : []; OvcpCover { required property var modelData; song: modelData; side: 28; radius: 4 } }
        }
        Column {
            anchors.left: four.visible ? four.right : parent.left; anchors.leftMargin: 10; anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; spacing: 1
            Txt { width: parent.width; text: every.text; px: 14; font.weight: Font.DemiBold; color: Rink.strong }
            Txt { width: parent.width; text: every.songs.length < every.most ? qsTr("of the link, in its order") : qsTr("of the link: no more are taken"); px: 12; color: Rink.mute }
        }
        Loader { anchors.fill: parent; active: every.visible; sourceComponent: v.handAll; property var songs: every.songs; property string text: every.text }
    }
    GridView {
        id: grid
        objectName: v.name + "-songs"
        anchors.top: every.bottom; anchors.topMargin: every.visible ? 6 : 2; anchors.bottom: tip.top; anchors.bottomMargin: 8
        width: parent.width
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { }
        readonly property int across: v.view === "grid" ? Math.max(2, Math.floor(width / 95)) : 1
        cellWidth: Math.floor(width / across)
        cellHeight: v.view === "list" ? 28 : v.view === "covers" ? 52 : cellWidth + 36
        onMovementStarted: v.touched()
        delegate: Rectangle {
            id: cell
            required property var modelData
            required property int index
            readonly property var s: modelData
            readonly property bool on: s.clip === v.picked
            readonly property bool plays: v.sounding.includes(s.clip)
            readonly property var p: OvcpViews.points[s.clip]
            readonly property string part: p ? Util.fmt1(p.in) + " – " + (p.out > 0 ? Util.fmt1(p.out) : qsTr("end")) : ""
            readonly property string facts: [s.check ? qsTr("check the points") : "", s.away ? qsTr("not at %1").arg(Venues.planned.venue || qsTr("the venue")) : "", s.spotify ? OvcpViews.spotifyAccount : "", s.more, s.style, s.tempo ? s.tempo + " BPM" : ""].filter(x => x).join(" · ") || "–"
            objectName: v.name + "-song-" + index
            property string text: s.title
            width: grid.cellWidth; height: grid.cellHeight; radius: Rink.radius / 2
            color: on ? Rink.panel2 : hand.item && hand.item.containsMouse ? Qt.alpha(Rink.line, .5) : "transparent"
            border.width: on ? 1 : 0; border.color: Rink.acc
            Loader { id: hand; anchors.fill: parent; sourceComponent: v.hand; property var song: cell.s; property int index: cell.index }
            Loader { anchors.fill: parent; sourceComponent: v.view === "list" ? line : v.view === "covers" ? row : tile }
            // in the headphones (#90): under the mouse, on the one picked and on the one heard
            HoverHandler { id: near }
            OvcpEar {
                objectName: cell.objectName + "-ear"
                height: v.view === "list" ? 24 : 30; width: height
                anchors.right: parent.right; anchors.rightMargin: 6
                y: v.view === "grid" ? 8 : (parent.height - height) / 2
                on: OvcpGame.headphones.clip === cell.s.clip
                shown: on || cell.on || near.hovered
                onClicked: on ? OvcpGame.stopHearing() : OvcpGame.hearSong(cell.s.clip, Math.round((cell.p ? cell.p.in : 0) * 1000))
            }

            component Plays: PlayingMark { objectName: cell.objectName + "-playing"; visible: cell.plays; tint: Rink.acc; px: 11; moving: v.moving }
            component Length: Txt { height: parent.height; text: cell.s.length ? Util.fmt(cell.s.length) : "–"; num: true; px: 12; color: Rink.mute }
            component From: SourceMark {
                spotify: cell.s.spotify; venue: cell.s.venue; away: cell.s.away
                onOverChanged: { if (over) { const q = mapToItem(v, 0, height); said.x = Math.min(q.x, v.width - said.width); said.y = q.y + 4; said.of = this } else if (said.of === this) said.of = null }
            }
            Component {
                id: line
                Item {
                    From { x: 8; anchors.verticalCenter: parent.verticalCenter }
                    Txt { id: nm; x: 29; height: parent.height; width: Math.min(implicitWidth, (tempo.x - 35) * (cell.s.artist ? .68 : 1)); text: cell.s.name; px: 13; font.weight: Font.Medium; color: Rink.strong }
                    Txt { anchors.left: nm.right; anchors.leftMargin: 7; anchors.right: bars.visible ? bars.left : tempo.left; anchors.rightMargin: 6; height: parent.height; text: [cell.s.artist, cell.s.spotify ? OvcpViews.spotifyAccount : ""].filter(x => x).join(" · "); px: 12; color: Rink.mute }
                    Plays { id: bars; anchors.right: tempo.left; anchors.rightMargin: 2; anchors.verticalCenter: parent.verticalCenter }
                    Txt { id: tempo; anchors.right: parent.right; anchors.rightMargin: 48; width: 26; height: parent.height; horizontalAlignment: Text.AlignRight; text: cell.s.tempo || "–"; num: true; px: 12; color: Rink.mute }
                    Length { anchors.right: parent.right; anchors.rightMargin: 8 }
                }
            }
            Component {
                id: row
                Item {
                    OvcpCover { id: pic; x: 6; visible: AppSettings.covers; song: cell.s.clip; side: 38; radius: 6; anchors.verticalCenter: parent.verticalCenter }
                    Column {
                        anchors.left: pic.visible ? pic.right : parent.left; anchors.leftMargin: 10; anchors.right: len.left; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                        spacing: 1
                        Txt { width: parent.width; text: cell.s.title; px: 14; font.weight: Font.Medium; color: Rink.strong }
                        Item {
                            width: parent.width; height: 15
                            From { id: from; size: 13; anchors.verticalCenter: parent.verticalCenter }
                            Plays { id: bars; anchors.left: from.right; anchors.leftMargin: 6; anchors.verticalCenter: parent.verticalCenter; text: qsTr("playing") }
                            Txt { id: part; objectName: cell.objectName + "-points"; visible: !!cell.part; anchors.left: bars.visible ? bars.right : from.right; anchors.leftMargin: 6; width: Math.min(implicitWidth, parent.width - x); height: parent.height; px: 12; num: true; color: Rink.ink; text: cell.part }
                            Txt { objectName: cell.objectName + "-facts"; anchors.left: part.visible ? part.right : bars.visible ? bars.right : from.right; anchors.leftMargin: 6; anchors.right: parent.right; height: parent.height; px: 12; color: Rink.mute; text: cell.facts }
                        }
                    }
                    Length { id: len; anchors.right: parent.right; anchors.rightMargin: 10 }
                }
            }
            Component {
                id: tile
                Item {
                    OvcpCover { id: art; x: 4; y: 4; song: cell.s.clip; side: grid.cellWidth - 8; radius: 7 }
                    From { badge: true; size: 14; anchors.right: art.right; anchors.bottom: art.bottom; anchors.margins: 4 }
                    Rectangle { visible: cell.plays; x: 8; y: 8; width: 26; height: 21; radius: 7; color: "#e80b1a20"
                                Plays { x: 6; anchors.verticalCenter: parent.verticalCenter } }
                    Txt { x: 4; y: art.side + 6; width: art.side; height: 16; text: cell.s.name; px: 13; font.weight: Font.Medium; color: Rink.strong }
                    Txt { x: 4; y: art.side + 21; width: art.side; height: 14; text: cell.s.artist || cell.facts; px: 11; color: Rink.mute }
                }
            }
        }
    }
    Rectangle {
        id: said
        property var of: null
        visible: !!of; z: 10; width: saidText.implicitWidth + 18; height: 26; radius: 7; color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line
        Txt { id: saidText; x: 9; height: parent.height; px: 12; color: Rink.strong; text: said.of ? said.of.text : "" }
    }
    Txt { id: tip; objectName: v.name + "-tip"; anchors.bottom: parent.bottom; width: parent.width; px: 13; color: Rink.mute; wrapMode: Text.Wrap
          readonly property int of: (OvcpViews.songsRev, OvcpViews.librarySize())
          readonly property int n: v.songs.length
          text: n ? (n < of && !search.isLink ? qsTr("%1 of %2 songs").arg(n).arg(of) : n === 1 ? qsTr("1 song") : qsTr("%1 songs").arg(n)) + (v.hint ? " · " + v.hint : "")
                : search.isLink ? OvcpViews.linkSays || qsTr("Looking up the link …") : search.text || (filter.said.length && of) ? qsTr("Nothing found.") : qsTr("The music folder is empty.") }
}
