import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Shapes
import Ovdj.Core

// Media (#122, #132): the music library, and one song of it as an editor. The songs of the music folder and the Spotify
// tracks known, found by every word typed or by a link; the one picked has its own in and out points and its own level,
// which belong to the song on the server and go with it to every lane it is added to (POINTS, GAIN). It is heard on the
// first lane that plays nothing for the arena, from the line, and changes nothing there. The part chosen is dragged from
// the editor onto a lane in the column between them, or E adds it to the lane chosen, whose edge glows.
Item {
    id: v
    objectName: "view-tracks"
    property string clip: ""
    readonly property var found: list.songs
    readonly property var song: found.find(s => s.clip === clip) || found[0] || null
    readonly property string picked: song ? song.clip : ""
    readonly property bool spotify: picked.startsWith("spotify:")
    readonly property real length: song && song.length > 0 ? song.length : 0
    // the song's own points, s; 0: none
    readonly property var own: OvcpViews.points[picked] || ({ in: 0, out: 0 })
    readonly property real db: Number(OvcpViews.gains[picked] || 0)
    readonly property var lanes: OvcpViews.lanes
    // where it is heard: the lane it is heard on now, else the first that plays nothing for the arena
    property string heard: ""
    // the headphones, when there are any (#90): then never on a lane
    readonly property var phones: OvcpGame.headphones
    readonly property var ear: phones.lane ? ({ addr: phones.lane, preview: phones.clip, mixes: [] }) : lanes.find(l => l.addr === heard && l.preview) || lanes.find(l => !l.mixes.some(m => m.st === "p")) || lanes[0] || null
    readonly property bool previewing: !!ear && !!ear.preview && ear.preview === picked && !wheeled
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
    function inSight() { const i = found.findIndex(s => s.clip === picked); if (!touched) list.show(i, true) }
    onFoundChanged: if (!touched) Qt.callLater(inSight)
    // the page is built once and kept (#416): it rests while another is shown, and is as new when it is opened
    // Not shown until the window says so: to be built is not to be left, which ends what is heard.
    property bool here: false
    onHereChanged: here ? enter() : leave()
    // a control that opened the page did only that: what it does here begins with the next (#273)
    property bool settled: false
    function enter() {
        touched = false
        clip = sounding[0] || OvcpViews.mediaSong; opened = true
        if (picked) OvcpViews.mediaSong = picked
        Qt.callLater(inSight)
        Qt.callLater(() => { if (!v.here) return; v.forceActiveFocus(); v.settled = true })
    }
    function silence() {
        if (previewing) OvcpViews.stopPreview(ear.addr)
        OvcpViews.abClear()
    }
    function leave() {
        settled = false; opened = false
        silence()
        heard = ""; watch = ""; line = -1; wheeled = false; comparing = false
        list.rest()
    }
    onPickedChanged: { if (opened && picked) OvcpViews.mediaSong = picked; line = -1; wheeled = false; if (ear && ear.preview && ear.preview !== picked && heard) OvcpViews.stopPreview(heard) }
    // The app is closed here: what is heard ends, and no more. The list's menu may be gone already.
    Component.onDestruction: if (here) silence()

    // ---- the line: where Space plays from; −1: at the in point
    property real line: -1
    // a ShuttlePRO has the line (#384): what is heard are pieces from where it is, and not a song that plays
    property bool wheeled: false
    property int beat: 0
    Timer { interval: 40; repeat: true; running: v.previewing; onTriggered: v.beat++ }
    readonly property real head: (beat, OvcpGame.tick, previewing ? OvcpViews.playhead(ear.addr, picked) : -1)
    readonly property real at: !song ? -1 : head >= 0 ? head : line >= 0 ? line : own.in
    // Heard from inside the part, it stops where the part ends; from after it, or with Out set where it is, it goes on.
    // `watch`: "" no, "wait" until it is heard inside, "on"
    property string watch: ""
    readonly property real out: own.out > 0 ? own.out : 0
    onHeadChanged: {
        if (head < 0 || !watch || !out) return
        if (watch === "wait") { if (head < out - .02) watch = "on" }
        else if (head >= out) { watch = ""; OvcpViews.stopPreview(ear.addr) }
    }
    onOutChanged: if (watch) watch = head >= 0 && head >= out ? "" : "wait"
    function listen(from) {
        if (!ear || !picked) return
        if (length > 0 && from >= length - .1) from = own.in
        heard = ear.addr
        wheeled = false
        watch = !out || from < out - .05 ? "wait" : ""
        OvcpViews.playFrom(ear.addr, picked, from)
    }
    function wind(sec, rolls) {
        if (!song || length <= 0) return
        const to = Math.max(0, Math.min(length - .1, at + sec))
        if (previewing && !rolls) return put(to) // it plays on from there
        if (previewing && !phones.lane) OvcpViews.stopPreview(ear.addr) // on a lane: the ring winds in the headphones alone
        watch = ""; line = to; wheeled = true
        wave.show(to)
        Controls.hear(picked, to)
    }
    Connections {
        target: Controls; enabled: v.settled
        function onJogged(steps) { v.wind(steps * .1, false) }
        function onRolled(sec) { if (!overList.hovered) v.wind(sec, true) }
    }
    ShuttleScroll { list: list.grid; on: overList.hovered; onMoved: v.touched = true }
    function shuttleKey(fn) {
        if (!song) return true
        if (fn === "in") setIn(at); else if (fn === "out") setOut(at); else player.jump(fn === "next" ? 1 : -1)
        return true
    }
    function put(sec) { line = sec; if (previewing) listen(sec); wave.show(sec) }
    QtObject {
        id: player
        readonly property var lane: v.ear
        readonly property bool live: false // what plays for the arena is not played from here
        readonly property bool going: v.previewing
        readonly property var at: v.song && v.ear ? { sec: v.at } : null
        readonly property var clock: ({ at: Math.max(0, v.at), of: v.length })
        function playPause() { if (!going) return v.listen(v.at); v.line = v.at; OvcpViews.stopPreview(v.ear.addr) }
        function toStart() { v.put(v.own.in) }
        function stop() { if (going) OvcpViews.stopPreview(v.ear.addr); v.line = -1; wave.show(v.own.in) }
        // the song above or below in the list, and it is heard when this one was; first back to this one's in point
        function jump(by) {
            if (by < 0 && v.at > v.own.in + (going ? 1 : .05)) return v.put(v.own.in)
            const s = v.found[v.found.findIndex(x => x.clip === v.picked) + by], on = going
            if (!s) return
            v.clip = s.clip
            list.show(v.found.findIndex(x => x.clip === s.clip), false)
            if (on) v.listen(v.own.in)
        }
    }
    function space() { if (player.at) player.playPause() }
    property bool comparing: false
    function abSwitch() { watch = ""; wheeled = false; OvcpViews.abSwitch() }

    // ---- the points: In after Out takes Out away, and Out before In takes In away
    // of the song chosen, or of the one a value was typed for (#882)
    function setIn(sec, clip = picked) {
        const length = OvcpViews.songLength(clip), out = (OvcpViews.points[clip] || {}).out || 0
        sec = Math.max(0, length > 0 ? Math.min(length - .5, sec) : sec)
        if (out > 0 && sec >= out) OvcpViews.setPoints(clip, sec, 0); else OvcpViews.setIn(clip, sec)
    }
    function setOut(sec, clip = picked) {
        const length = OvcpViews.songLength(clip)
        if (length > 0) sec = Math.min(length, sec)
        if (sec < .1) return
        if (sec <= inOf(clip)) OvcpViews.setPoints(clip, 0, sec); else OvcpViews.setOut(clip, sec)
    }
    function inOf(clip) { return (OvcpViews.points[clip] || {}).in || 0 }
    function noOut(clip = picked) { OvcpViews.setOut(clip, OvcpViews.songLength(clip)) }
    function typed(text, then) { const s = Util.seconds(text); s < 0 ? OvcpViews.toast(qsTr("A time is written as 1:23.4 or 83.4")) : then(s) }

    // ---- onto a lane: what is chosen in the hand, and the lane under it
    property bool held: false
    property point hand
    property string target: ""
    readonly property bool lanesShown: AppSettings.mediaLanes
    function aim(p) {
        hand = p; held = true
        // anywhere over the column is a lane: between two, over the first or under the last it is the nearest (#344)
        const q = names.mapFromItem(v, p.x, p.y), step = 72 + names.spacing
        const over = column.contains(column.mapFromItem(v, p.x, p.y)) && lanes.length > 0
        const y = Math.max(0, Math.min(names.height - 1, q.y)) + names.contentY
        target = over ? lanes[Math.max(0, Math.min(lanes.length - 1, Math.floor((y + names.spacing / 2) / step)))].addr : ""
    }
    // where the lane said "+ at the end": a hand that slips a little as it lets go changes nothing
    function drop(p) { if (!held || !target || Math.hypot(p.x - hand.x, p.y - hand.y) > 12) aim(p); const to = target; letGo(); if (to) OvcpViews.add(to, picked) }
    function letGo() { held = false; target = "" }
    // a lane itself in the hand: moved up or down among the others (#165); there is no bin here
    property var lifted: null
    property bool binned: false
    function overBin(p) { return false }
    // near its ends the column scrolls, when the hand stays there, and faster the nearer the end: it does not run away under a
    // hand that is on its way to a lane (#344)
    property int waits: 0
    Timer {
        interval: 16; repeat: true; running: (v.held || !!v.lifted) && names.contentHeight > names.height
        onTriggered: {
            const y = names.mapFromItem(v, v.hand.x, v.hand.y)
            const deep = y.y < 40 ? y.y - 40 : y.y > names.height - 40 ? y.y - names.height + 40 : 0
            if (y.x < 0 || y.x > names.width || !deep) { waits = 0; return }
            if (++waits < 25) return
            names.contentY = Math.max(0, Math.min(names.contentHeight - names.height, names.contentY + Math.max(-6, Math.min(6, deep / 7))))
            v.lifted ? v.lifted.grip.follow() : v.aim(v.hand)
        }
    }
    readonly property string ring: lanes.some(l => l.addr === OvcpViews.mediaLane) ? OvcpViews.mediaLane : ""
    function addToRing() {
        if (!picked) return
        if (ring) return OvcpViews.add(ring, picked)
        AppSettings.mediaLanes = true
        OvcpViews.toast(qsTr("Click a lane first: its edge lights up, and E adds to it"))
    }

    focus: true
    Keys.onEscapePressed: e => { e.accepted = wave.mode !== "" || !!lifted; if (lifted) lifted.grip.letGo(); wave.cancel() }
    Keys.onPressed: e => {
        const f = v.Window.activeFocusItem
        if (!song || (f && f.hasOwnProperty("echoMode"))) return
        const ctrl = e.modifiers & Qt.ControlModifier, alt = e.modifiers & Qt.AltModifier, shift = e.modifiers & Qt.ShiftModifier
        if (e.key === Qt.Key_Z && shift && !ctrl && !alt) wave.whole()
        else if (ctrl && (e.key === Qt.Key_Plus || e.key === Qt.Key_Equal)) wave.zoom(1.35)
        else if (ctrl && e.key === Qt.Key_Minus) wave.zoom(1 / 1.35)
        else if (ctrl) return
        else if (e.key === Qt.Key_I) alt ? OvcpViews.setIn(picked, 0) : setIn(at)
        else if (e.key === Qt.Key_O) alt ? noOut() : setOut(at)
        else if (alt) return
        else if (e.key === Qt.Key_X && !shift && abBar.shown) { if (!e.isAutoRepeat) abSwitch() }
        else if (e.key === Qt.Key_Home) player.toStart()
        else if (e.key === Qt.Key_Left || e.key === Qt.Key_Right) put(Math.max(0, Math.min(length, at + (e.key === Qt.Key_Left ? -1 : 1) * (shift ? 1 : .1))))
        else if (e.key === Qt.Key_E && !shift) { if (!e.isAutoRepeat) addToRing() }
        else return
        e.accepted = true
    }

    // ---- a DJ controller (#273): its knob goes through the songs, its load button adds the one chosen to a deck's lane
    Connections {
        target: Controls; enabled: v.settled
        function onBrowsed(songs) {
            const i = v.found.findIndex(s => s.clip === v.picked), to = Math.max(0, Math.min(v.found.length - 1, i + songs))
            if (!v.found.length || to === i) return
            v.touched = true; v.clip = v.found[to].clip; list.show(to)
        }
        function onLoadPressed(lane) { if (v.picked) OvcpViews.add(lane, v.picked) }
    }

    readonly property bool narrow: width < 1150

    // ---- the library
    Panel {
        id: shelf
        HoverHandler { id: overList }
        width: v.narrow ? 270 : Math.max(300, Math.min(420, parent.width * .27)); height: parent.height
        SongList {
            id: list
            name: "media"
            anchors.fill: parent
            picked: v.picked; sounding: v.sounding; moving: OvcpViews.lanes.some(l => l.sounds && !l.paused)
            onTouched: v.touched = true
            hand: MouseArea {
                hoverEnabled: true; cursorShape: Qt.PointingHandCursor; acceptedButtons: Qt.LeftButton | Qt.RightButton
                // a finger held: the same menu as a right click (#422)
                onPressAndHold: m => { v.touched = true; v.clip = parent.song.clip; v.forceActiveFocus(); menu.openAt(mapToItem(v, m.x, m.y)) }
                onClicked: m => { v.touched = true; v.clip = parent.song.clip; v.forceActiveFocus(); if (OvcpGame.listening && m.button === Qt.LeftButton) v.listen(v.own.in); if (m.button === Qt.RightButton) menu.openAt(mapToItem(v, m.x, m.y)) }
            }
        }
    }

    // a right click on a song: added to a lane without going there
    Popup {
        id: menu
        function openAt(p) { x = Math.min(p.x, v.width - width - 4); y = Math.max(0, Math.min(p.y, v.height - height - 4)); open() }
        width: 210; padding: 6
        height: Math.min(v.height - 8, 40 + 36 * v.lanes.length)
        background: Rectangle { radius: 10; color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line }
        onClosed: v.forceActiveFocus()
        contentItem: Item {
            Txt { id: addTo; x: 10; height: 26; px: 13; color: Rink.mute; text: qsTr("Add to") }
            ListView {
                anchors.top: addTo.bottom; anchors.bottom: parent.bottom; width: parent.width; clip: true; model: v.lanes; boundsBehavior: Flickable.StopAtBounds
                delegate: Rectangle {
                    required property var modelData
                    objectName: "media-menu-" + modelData.addr
                    property string text: modelData.name
                    width: ListView.view.width; height: 36; radius: 7; color: pickOne.containsMouse ? Rink.mix(Rink.acc, Rink.panel, .3) : "transparent"
                    OvcpIcon { objectName: parent.objectName + "-icon"; x: 9; anchors.verticalCenter: parent.verticalCenter; size: 19; stroke: 2; name: parent.modelData.icon; color: Rink.lane(parent.modelData.color) }
                    Txt { x: 38; width: parent.width - 44; height: parent.height; text: parent.modelData.name; px: 14; color: Rink.strong }
                    Hit { id: pickOne; onClicked: { const to = parent.modelData.addr; menu.close(); OvcpViews.add(to, v.picked) } }
                }
            }
        }
    }

    // ---- the lanes: between the songs and the editor, or, closed, over the songs while something is in the hand
    Panel {
        id: column
        objectName: "media-column"
        visible: v.lanesShown || v.held
        width: v.narrow ? 166 : 190; height: parent.height; pad: 10
        x: v.lanesShown ? shelf.width + 10 : shelf.width - width
        z: 5
        color: v.lanesShown ? Rink.panel : OvcpLook.bg
        Txt { id: over; objectName: "media-column-title"; x: 6; height: 22; text: qsTr("LANES"); px: 13; font.weight: Font.Bold; font.letterSpacing: 1; color: Rink.mute }
        ListView {
            id: names
            anchors.top: over.bottom; anchors.topMargin: 6; anchors.bottom: how.top; anchors.bottomMargin: 8
            width: parent.width; spacing: 4
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { }
            // by number: a lane that changes under the hand is still the same row
            model: Rows { of: v.lanes.length }
            // where the lane in the hand lands
            Rectangle {
                parent: names.contentItem
                objectName: "media-lane-ghost"
                visible: !!v.lifted
                width: names.width; height: 72; radius: 12
                y: v.lifted ? (v.lifted.index + v.lifted.by) * (height + names.spacing) : 0
                color: v.lifted ? Rink.mix(v.lifted.tint, OvcpLook.bg, .18) : "transparent"
                border.width: 2; border.color: v.lifted ? Rink.mix(v.lifted.tint, OvcpLook.bg, .6) : "transparent"
            }
            // as the shortcuts of In-game, small (#181): the lane's icon and colour, and the cover of what plays or comes next;
            // under a song in the hand, that one's
            delegate: Item {
                id: lane
                property var grip: null // what it is held by
                readonly property bool carried: v.lifted === lane
                property real dy: 0
                // among those of its group; to another it goes in the Set list
                readonly property int first: v.lanes.findIndex(l => l.ch === s.ch)
                readonly property int by: Math.max(first - index, Math.min(first + v.lanes.filter(l => l.ch === s.ch).length - 1 - index, Math.round(dy / (height + names.spacing))))
                z: carried ? 10 : 1
                opacity: carried ? .9 : 1
                // the others make room for the one in the hand
                readonly property real aside: {
                    const l = v.lifted, step = height + names.spacing
                    return !l || l === lane ? 0 : index > l.index && index <= l.index + l.by ? -step : index < l.index && index >= l.index + l.by ? step : 0
                }
                transform: Translate { y: lane.dy + lane.slide }
                property real slide: aside
                Behavior on slide { enabled: !!v.lifted; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                required property int index
                readonly property var s: v.lanes[index] || ({ addr: "", name: "", color: "", icon: "", mixes: [] })
                readonly property bool aimed: v.held && v.target === s.addr
                readonly property bool ringed: v.ring === s.addr
                readonly property color tint: Rink.lane(s.color)
                readonly property string next: {
                    const m = s.mixes.find(m => m.st === "p") || s.mixes.find(m => m.st === "n")
                    return aimed ? v.picked : m ? (m.songs.find(x => x.st === "p") || m.songs[0]).clip : ""
                }
                objectName: "media-lane-" + s.addr
                property string text: s.name
                width: names.width; height: 72
                Rectangle { visible: !!lane.s.sounds; anchors.fill: face; anchors.margins: -2; radius: 12; color: Qt.alpha(lane.tint, .35) }
                Rectangle {
                    id: face
                    anchors.fill: parent; anchors.margins: 2; radius: 10
                    color: Rink.mix(lane.tint, Rink.panel, lane.aimed || lane.carried ? .26 : on.containsMouse ? .16 : .08)
                    OvcpCover {
                        objectName: lane.objectName + "-cover"
                        visible: AppSettings.covers && !!lane.next
                        song: lane.next; soft: "pad"; radius: 10
                        side: Math.round(face.height / .69); height: face.height
                        anchors.right: parent.right
                        opacity: lane.aimed ? 1 : .75
                    }
                    Rectangle { anchors.fill: parent; radius: 10; color: "transparent"; visible: !lane.aimed; border.width: lane.s.sounds ? 2 : 1.5; border.color: lane.s.sounds ? lane.tint : Rink.mix(lane.tint, Rink.line, .3) }
                }
                Shape {
                    anchors.fill: face; visible: lane.aimed
                    ShapePath {
                        strokeColor: lane.tint; strokeWidth: 2; fillColor: "transparent"; strokeStyle: ShapePath.DashLine; dashPattern: [3, 3]
                        PathRectangle { x: 1; y: 1; width: face.width - 2; height: face.height - 2; radius: 9 }
                    }
                }
                // it glows while it plays, as in the Set list
                LaneBar { objectName: lane.objectName + "-glow"; visible: !!lane.s.sounds; lit: visible; x: 3; y: 10; height: parent.height - 20; tint: lane.tint }
                OvcpIcon { x: 12; y: 10; size: 20; stroke: 2; name: lane.s.icon; color: lane.tint }
                component Word: Txt { width: parent.width; style: Text.Outline; styleColor: Qt.alpha(Rink.panel, .7) }
                Column {
                    x: 12; width: parent.width - 22; anchors.bottom: parent.bottom; anchors.bottomMargin: 8
                    Word { text: lane.s.name; px: 15; font.weight: Font.Bold; color: Rink.strong }
                    Word {
                        objectName: lane.objectName + "-note"; leftPadding: bars.visible ? 17 : 0; px: 11; num: true; color: lane.aimed || lane.s.sounds ? Rink.strong : Rink.ink
                        text: lane.aimed ? qsTr("+ at the end")
                            : lane.s.sounds ? [lane.s.paused ? qsTr("paused") : qsTr("plays"), (OvcpGame.tick, lane.s.loop ? qsTr("loops") : OvcpViews.laneLeft(lane.s.addr))].filter(x => x).join(" · ")
                            : OvcpViews.laneNote(lane.s.addr, false) || qsTr("Empty")
                        PlayingMark { id: bars; objectName: lane.objectName + "-playing"; visible: !!lane.s.sounds && !lane.aimed; px: 9; tint: lane.tint; moving: !lane.s.paused; anchors.verticalCenter: parent.verticalCenter }
                    }
                }
                // the lane that E adds to: its edge glows (#237)
                Item {
                    objectName: lane.objectName + "-ring"
                    visible: lane.ringed
                    anchors.fill: parent
                    Repeater {
                        model: [[-1, .22], [0, .45], [2, 1], [4, .4], [6, .16]] // how far in, and how strong
                        Rectangle { required property var modelData
                                    anchors.fill: parent; anchors.margins: modelData[0]; radius: 12 - modelData[0]; color: "transparent"; border.width: 2; border.color: Qt.alpha(Rink.acc, modelData[1]) }
                    }
                }
                LaneHead {
                    id: on
                    anchors.fill: parent
                    view: v; lane: parent; column: names.contentItem
                    onTapped: { OvcpViews.mediaLane = lane.s.addr; v.forceActiveFocus() }
                    onMoved: by => GameTypes.movePad(lane.s.addr, by)
                }
            }
        }
        Txt { id: how; objectName: "media-column-foot"; x: 6; anchors.bottom: parent.bottom; width: parent.width - 12; px: 12; color: Rink.mute; wrapMode: Text.Wrap; lineHeight: 1.15
              text: qsTr("Click a lane to choose it: E adds to it.") }
    }

    // ---- the song picked, as an editor
    Panel {
        id: edit
        anchors.left: v.lanesShown ? column.right : shelf.right; anchors.leftMargin: 10; anchors.right: parent.right
        height: parent.height
        Txt { visible: !v.song; text: qsTr("Pick a song at the left."); color: Rink.mute }
        Item {
            id: desk
            anchors.fill: parent
            visible: !!v.song
            readonly property bool tight: width < 600

            Row {
                id: tools
                z: 50; spacing: 6; height: 40
                component Switch: Rectangle {
                    id: sw
                    property bool on
                    property string tip
                    default property alias face: inside.data
                    signal clicked()
                    height: 38; radius: Rink.radius
                    color: on ? Rink.mix(Rink.acc, Rink.panel, .3) : sp.containsMouse ? Rink.line : "transparent"
                    border.width: 1; border.color: on ? Rink.acc : Rink.mix(Rink.acc, Rink.panel, .5)
                    Item { id: inside; anchors.fill: parent }
                    Hit { id: sp; onClicked: { v.forceActiveFocus(); sw.clicked() } }
                    Rectangle {
                        visible: sp.containsMouse; y: parent.height + 6; width: said.implicitWidth + 20; height: 30; radius: 7; color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line
                        Txt { id: said; x: 10; height: parent.height; px: 13; color: Rink.strong; text: sw.tip }
                    }
                }
                Switch {
                    objectName: "media-lanes"; width: 62; on: v.lanesShown
                    tip: on ? qsTr("Hide the lanes: they come back when something is dragged") : qsTr("Show the lanes")
                    onClicked: AppSettings.mediaLanes = !AppSettings.mediaLanes
                    Txt { anchors.centerIn: parent; text: qsTr("Lanes"); px: 13; font.weight: Font.Bold; color: Rink.strong }
                }
                Switch {
                    objectName: "media-ab"; width: 48; visible: !!v.phones.lane; on: v.comparing
                    tip: qsTr("Choose between two songs, or two places in one, in the headphones")
                    onClicked: { v.comparing = !v.comparing; if (!v.comparing) OvcpViews.abClear() }
                    Txt { anchors.centerIn: parent; text: "A/B"; px: 13; font.weight: Font.Bold; color: Rink.strong }
                }
            }
            Transport { id: transport; name: "media"; player: player; z: 49; anchors.left: tools.right; anchors.leftMargin: desk.tight ? 2 : 10; room: !desk.tight }
            Row {
                anchors.right: parent.right; z: 50; height: 40; spacing: 2
                LookTool {
                    objectName: "media-tall"
                    icon: "M12 3v18M8 7l4-4 4 4M8 17l4 4 4-4"; tip: qsTr("The song's height: or Shift and the wheel"); atRight: true
                    on: heights.visible
                    onClicked: heights.visible ? heights.close() : heights.open()
                    Popup {
                        id: heights
                        y: 42; x: parent ? parent.width - width : 0; padding: 10
                        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
                        background: Rectangle { radius: 10; color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line }
                        contentItem: Column {
                            Txt { text: qsTr("The song's height"); px: 13; color: Rink.mute; leftPadding: 6 }
                            Slide { name: "media-height"; at: (AppSettings.songHeight - 30) / 70; step: .15; onTo: x => AppSettings.songHeight = Math.round(30 + 70 * x) }
                        }
                    }
                }
                LookTool { objectName: "media-whole"; icon: "M3 5v14M21 5v14M7 12h10M10 9l-3 3 3 3M14 9l3 3-3 3"; tip: qsTr("The whole song (Shift+Z); again: back"); atRight: true; on: !!wave.before; onClicked: wave.whole() }
                Slide { name: "media-zoom"; visible: !desk.tight; span: desk.width > 760 ? 120 : 64; at: wave.zoomAt; onTo: x => wave.slideTo(x) }
            }

            Item {
                id: titles
                y: 52; width: parent.width; height: 48
                OvcpCover { id: pic; objectName: "edit-cover"; song: v.picked; side: 46; radius: 8; visible: AppSettings.covers && !!v.song && !desk.tight }
                Column {
                    anchors.left: pic.visible ? pic.right : parent.left; anchors.leftMargin: pic.visible ? 12 : 0; anchors.right: values.left; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter
                    Txt { objectName: "edit-title"; width: parent.width; text: v.song ? v.song.title : ""; color: Rink.strong; px: 19; font.weight: Font.Bold }
                    Item {
                        width: parent.width; height: 17
                        SourceMark { id: from; objectName: "edit-from"; spotify: v.spotify; venue: !!v.song && v.song.venue; away: !!v.song && v.song.away; size: 14; anchors.verticalCenter: parent.verticalCenter }
                        Txt { objectName: "edit-facts"; anchors.left: from.right; anchors.leftMargin: 6; anchors.right: parent.right; height: parent.height; color: Rink.mute; px: 13; num: true
                              text: (from.over || !v.song ? [from.text] : [v.song.check ? qsTr("check the points") : "", v.song.away ? qsTr("not at %1").arg(Venues.planned.venue || qsTr("the venue")) : "", v.spotify ? OvcpViews.spotifyAccount : "", v.song.more, v.song.style, v.song.tempo ? v.song.tempo + " BPM" : "", v.length ? Util.fmt1(v.length) : ""]).filter(x => x).join(" · ") }
                    }
                }
                Row {
                    id: values
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: desk.tight ? 6 : 10
                    ValueField { name: "media-in"; label: qsTr("In"); value: Util.fmt1(wave.a); enabled: v.length > 0
                                 whose: v.picked; onTyped: (t, clip) => t === "" ? OvcpViews.setIn(clip, 0) : v.typed(t, s => v.setIn(s, clip))
                                 onStepped: n => v.setIn(v.own.in + n / 10); onDone: v.forceActiveFocus() }
                    ValueField { name: "media-out"; label: qsTr("Out"); value: Util.fmt1(wave.b); enabled: v.length > 0
                                 whose: v.picked; onTyped: (t, clip) => t === "" ? v.noOut(clip) : v.typed(t, s => v.setOut(s, clip))
                                 onStepped: n => v.setOut(wave.b + n / 10); onDone: v.forceActiveFocus() }
                    ValueField { name: "media-length"; label: qsTr("Length"); enabled: v.length > 0
                                 readonly property real sec: Math.max(0, wave.b - wave.a)
                                 value: sec < 59.95 ? sec.toFixed(1) + " s" : Util.fmt1(sec)
                                 whose: v.picked; onTyped: (t, clip) => t === "" ? v.noOut(clip) : v.typed(t, s => v.setOut(v.inOf(clip) + Math.max(.1, s), clip))
                                 onStepped: n => v.setOut(wave.b + n / 10); onDone: v.forceActiveFocus() }
                    ValueField { name: "media-db"; label: qsTr("Level"); wide: 78; value: wave.fmtDb(wave.gainDb); enabled: !!v.song
                                 whose: v.picked; onTyped: (t, clip) => { const d = t === "" ? 0 : Util.decibels(t); isNaN(d) ? OvcpViews.toast(qsTr("A level is written as +3 or −2.5")) : OvcpViews.setGain(clip, d) }
                                 onStepped: n => OvcpViews.nudgeGain(v.picked, n / 10); onDone: v.forceActiveFocus() }
                    // what the arena hears of it is in the sponsor's report, in Setup › Admin (#403)
                    ValueField { name: "media-sponsor"; label: qsTr("Sponsor"); wide: desk.tight ? 72 : 120; value: OvcpViews.sponsors[v.picked] || ""; enabled: !!v.song
                                 whose: v.picked; onTyped: (t, clip) => OvcpViews.setSponsor(clip, t); onDone: v.forceActiveFocus() }
                }
            }

            VenueSong { id: venueSong; objectName: "venue-song"; song: v.song; anchors.top: titles.bottom; anchors.topMargin: shown ? 12 : 0; width: parent.width }
            // planned at home with a version of another length (#179)
            Rectangle {
                id: checkBox
                objectName: "check-points"
                readonly property bool shown: !!v.song && !!v.song.check
                visible: shown
                anchors.top: venueSong.bottom; anchors.topMargin: shown ? 12 : 0
                width: parent.width; height: shown ? Math.max(checkOk.height, checkSays.height) + 20 : 0
                radius: Rink.radius; color: Rink.mix(Rink.warn, Rink.panel, .12); border.width: 1; border.color: Rink.mix(Rink.warn, Rink.panel, .45)
                Txt { id: checkSays; objectName: "check-points-says"; x: 12; anchors.verticalCenter: parent.verticalCenter; width: parent.width - checkOk.width - 36; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.ink
                      text: qsTr("Planned at home with a version of another length, so its points and level were left out. Set In and Out here, or leave it to play whole.") }
                Btn { id: checkOk; objectName: "check-points-ok"; anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; height: 34; size: 13; text: qsTr("It is right")
                      onClicked: Venues.checked(v.song.clip) }
            }
            // A/B (#90): each side is the song and the line where it was set; X changes between them
            Item {
                id: abBar
                objectName: "ab"
                readonly property bool shown: v.comparing && !!v.phones.lane
                visible: shown
                anchors.top: checkBox.bottom; anchors.topMargin: shown ? 12 : 0
                width: parent.width; height: shown ? 40 : 0
                Row {
                    id: sides
                    spacing: 8; height: 40
                    Repeater {
                        model: ["a", "b"]
                        Rectangle {
                            id: side
                            required property string modelData
                            readonly property var is: OvcpViews.ab[modelData]
                            readonly property bool set: !!is.clip
                            readonly property bool on: OvcpViews.ab.on === modelData && v.phones.clip === is.clip
                            objectName: "ab-" + modelData
                            property string text: set ? is.title + " · " + Util.fmt1(is.sec) : qsTr("Set from the line")
                            width: Math.max(90, (abBar.width - acts.width - 24) / 2); height: 40; radius: Rink.radius
                            color: on ? Rink.mix(Rink.acc, Rink.panel, .3) : setIt.containsMouse ? Rink.line : "transparent"
                            border.width: 1; border.color: on ? Rink.acc : Rink.line
                            Txt { x: 12; height: parent.height; text: side.modelData.toUpperCase(); px: 16; font.weight: Font.Bold; color: side.on ? Rink.strong : Rink.acc }
                            Txt { x: 34; width: parent.width - 42; height: parent.height; text: side.text; px: 13; num: true; color: side.set ? Rink.strong : Rink.mute; elide: Text.ElideMiddle }
                            Hit { id: setIt; onClicked: { v.forceActiveFocus(); OvcpViews.abSet(side.modelData, v.picked, v.at) } }
                        }
                    }
                }
                Row {
                    id: acts
                    anchors.right: parent.right; height: 40; spacing: 8
                    Btn { objectName: "ab-switch"; height: 40; size: 13; kind: "acc"; text: OvcpViews.ab.on ? qsTr("Switch (X)") : qsTr("Listen (X)"); enabled: !!OvcpViews.ab.a.clip && !!OvcpViews.ab.b.clip; onClicked: { v.forceActiveFocus(); v.abSwitch() } }
                    Btn { objectName: "ab-keep"; height: 40; size: 13; text: qsTr("Keep %1").arg(OvcpViews.ab.on.toUpperCase()); enabled: !!OvcpViews.ab.on; onClicked: { v.forceActiveFocus(); const c = OvcpViews.abKeep(); if (c) v.clip = c } }
                }
            }
            SongWave {
                id: wave
                anchors.top: abBar.bottom; anchors.topMargin: 14; anchors.bottom: parent.bottom
                width: parent.width
                under: help.visible ? help.height + 12 : 0
                song: v.picked; length: v.length; start: v.own.in; end: v.own.out; db: v.db; levels: OvcpViews.levels[v.picked] || []
                onPoints: all => OvcpViews.setLevels(v.picked, all)
                at: v.at; going: v.previewing
                tall: AppSettings.songHeight
                onPut: s => { v.forceActiveFocus(); v.put(s) }
                onMoveStart: s => OvcpViews.setIn(v.picked, s)
                onMoveEnd: s => OvcpViews.setOut(v.picked, s)
                onStepStart: by => OvcpViews.nudgeIn(v.picked, by)
                onStepEnd: by => OvcpViews.nudgeOut(v.picked, by)
                onLevel: d => { v.forceActiveFocus(); OvcpViews.setGain(v.picked, d) }
                onCarried: p => { if (!v.held) v.forceActiveFocus(); v.aim(wave.mapToItem(v, p.x, p.y)) }
                onDropped: p => v.drop(wave.mapToItem(v, p.x, p.y))
                onLost: v.letGo()
            }
            Text {
                id: help
                objectName: "media-help"
                visible: desk.height > 480
                anchors.bottom: parent.bottom; width: parent.width
                font.family: Rink.font; font.pixelSize: 13; color: Rink.mute; wrapMode: Text.Wrap; lineHeight: 1.2
                textFormat: Text.StyledText // our own words alone, never a song's (DC-13)
                function key(k) { return "<b><font color=\"" + Rink.strong + "\">" + k + "</font></b>" }
                text: qsTr("Set what plays by the yellow edges, with %1 and %2 at the line (%3 with them: none), or type the times. The yellow line is the level: a click on it makes a point to drag, %5 takes it away. Drag the chosen part onto a lane to add it at its end, or press %4 for the lane chosen.")
                      .arg(key("I")).arg(key("O")).arg(key("Alt")).arg(key("E")).arg(key("Delete"))
            }
        }
    }

    // what the hand holds: the part, small
    Rectangle {
        objectName: "media-held"
        property string text: held1.text
        visible: v.held
        x: v.hand.x - 24; y: v.hand.y + 10; z: 100; width: 232; height: 46; radius: 8; rotation: -2
        color: Rink.mix(Rink.acc, OvcpLook.bg, .25); opacity: .95; border.width: 1; border.color: Rink.acc
        Wave { x: 9; y: 4; width: parent.width - 18; height: 18; song: v.held ? v.picked : ""; from: wave.a; to: wave.b; tint: Rink.acc; gain: Math.pow(10, v.db / 20); levels: wave.pts }
        Txt { id: held1; x: 9; y: 23; width: parent.width - 18; height: 18; px: 12; num: true; color: Rink.strong; elide: Text.ElideMiddle
              text: (v.song ? v.song.title : "") + " · " + Util.fmt1(wave.a) + " – " + Util.fmt1(wave.b) }
    }
}
