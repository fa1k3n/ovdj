import QtQuick
import QtQuick.Controls.Basic
import Puckspin.Core

// Planning (#98): every pad's mixes in play order, as covers. One frame is what one press plays: a song, or songs that
// follow each other by themselves, their covers overlapping. A frame is dragged as one, to another place or another
// pad; a song of the music folder or of Spotify is dragged in from the drawer at the left. The pads are the tracks: dragged by their
// names, renamed, added and taken away here too. Pads are named, never numbered.
Item {
    id: v
    objectName: "view-planning"
    property bool armNewGame: false
    Timer { id: disarm; interval: 4000; onTriggered: v.armNewGame = false }
    readonly property var mark: ({ x: "·", p: "▶", n: "›", w: "·" })
    readonly property var pads: RcpViews.lanes.filter(l => !l.pad)
    readonly property real laneH: Math.max(72, Math.min(116, (rows.height - 44 - 6 * (pads.length - 1)) / Math.max(1, pads.length)))
    readonly property real side: laneH - 26
    property var told: null // the frame under the mouse: the bar says its name

    // ---- the pads themselves: the one whose ✕ was clicked once, and the one being named (with what is written so far)
    property string armed: ""
    Timer { id: calm; interval: 4000; onTriggered: v.armed = "" }
    property string naming: ""
    property string written: ""
    function rename(addr, name) { written = name; naming = addr }
    function named(ok) { if (ok && naming) GameTypes.rename(naming, written); naming = "" }
    function remove(addr) {
        if (armed !== addr) { armed = addr; calm.restart(); return }
        armed = ""
        GameTypes.removePad(addr)
    }
    Connections { target: GameTypes; function onAdded(addr) { v.rename(addr, ""); Qt.callLater(() => rows.contentY = Math.max(0, rows.contentHeight - rows.height)) } }

    // ---- what the hand holds: {addr, mix, songs, name, color} of a pad, or {clip, songs, name} of the list
    property var held: null
    property point hand
    // where it would land: {addr, before}, `before` a mix of that pad (or one past the last); null: nowhere
    property var target: null
    // it is over the bin: let go there, it is taken off its lane (#138)
    property bool binned: false
    // let go, and the server has not answered yet: it is drawn where it landed until then
    property bool landing: false
    Timer { id: landed; interval: 600; onTriggered: v.letGo() }
    // the lanes changed under the hand (a song ended, another screen): let go only when what it holds is not there now
    Connections {
        target: RcpViews
        function onLanesChanged() {
            const h = v.held
            if (!h || v.landing) return v.letGo()
            const l = h.addr ? v.pads.find(x => x.addr === h.addr) : null, m = l ? l.mixes[h.mix] : null
            if (h.addr && (!m || m.st === "p" || m.name !== h.name)) v.letGo()
        }
    }
    function letGo() { target = null; binned = false; held = null; landing = false; landed.stop(); if (line.item) line.item.letGo() }
    // the other view: every second of a lane, to set how its songs meet
    readonly property bool byTime: AppSettings.timeline
    onByTimeChanged: letGo()
    // how far each row is scrolled, by its pad: an edit leaves it where it is
    property var scrolled: ({})
    // near an edge the hand scrolls: a row sideways, the pads up and down
    property var lifted: null // the pad dragged by its name
    function pull(at, size) { return at < 60 ? -Math.min(1, (60 - at) / 60) : at > size - 60 ? Math.min(1, (at - size + 60) / 60) : 0 }
    function scroll(f, by, most) { return Math.max(0, Math.min(Math.max(0, most), f + 16 * by)) }
    Timer {
        interval: 16; repeat: true
        running: !v.byTime && ((!!v.held && !v.landing) || !!v.lifted)
        onTriggered: {
            const p = rows.mapFromItem(v, v.hand.x, v.hand.y)
            if (v.binned || p.x < 0 || p.x > rows.width)
                return
            rows.contentY = v.scroll(rows.contentY, v.pull(p.y, rows.height) * .6, rows.contentHeight - rows.height)
            if (v.lifted)
                v.lifted.follow()
            else if (v.target)
                lanes.itemAt(v.pads.findIndex(l => l.addr === v.target.addr)).pullStrip()
            if (v.held)
                v.aim(v.hand)
        }
    }
    function aim(p) {
        hand = p
        target = null
        if (byTime) {
            const l = line.item
            l.held = { kind: "new", addr: "", clip: held.clip, songs: held.songs, name: held.name, long: held.long }
            return l.aim(l.mapFromItem(v, p.x, p.y))
        }
        binned = bin.holds(v, p)
        if (binned) return
        for (let i = 0; i < lanes.count; ++i) {
            const l = lanes.itemAt(i), q = l.mapFromItem(v, p.x, p.y)
            if (l.contains(q) && rows.contains(rows.mapFromItem(v, p.x, p.y)))
                target = { addr: l.s.addr, before: l.placeAt(q.x) }
        }
    }
    function drop() {
        if (byTime) { const l = line.item; held = null; return l.drop() }
        const h = held, t = target
        if (h && binned) {
            landing = true
            landed.restart()
            return RcpViews.removeMix(h.addr, h.mix)
        }
        if (!h || !t || (h.addr === t.addr && (t.before === h.mix || t.before === h.mix + 1)))
            return letGo()
        landing = true
        landed.restart()
        if (h.clip)
            RcpViews.dropSong(h.clip, t.addr, t.before)
        else
            RcpViews.moveMix(h.addr, h.mix, t.addr, t.before)
    }
    // the chosen lane, and what plays it, in both views (#164)
    LanePlayer { id: deck; pads: v.pads; onMoved: if (!v.byTime) v.show() }
    // in the covers, when a lane plays for the arena (or is paused), Space is that one's press: what we listen to would cover it
    function space() { if (!byTime && pads.some(l => l.sounds)) RcpGame.space(); else deck.playPause() }
    function choose(addr) { deck.open = addr; forceActiveFocus() }
    // the frame the line is in, in sight
    function show() { const l = lanes.itemAt(pads.findIndex(x => x.addr === deck.opened)); if (l) l.showMix(deck.mix) }
    focus: true
    Keys.onEscapePressed: e => { e.accepted = !!held; letGo() }
    Keys.onPressed: e => { if (e.key === Qt.Key_Home && !byTime) { deck.toStart(); e.accepted = true } }

    // Drags what it lies on; a press without a move is a click.
    component Grab: MouseArea {
        id: grab
        property var what: null
        property bool movable: true
        property bool dragging: false
        property point from
        signal tapped()
        preventStealing: true
        hoverEnabled: true
        cursorShape: dragging ? Qt.ClosedHandCursor : movable ? Qt.OpenHandCursor : Qt.ArrowCursor
        onPressed: m => { from = Qt.point(m.x, m.y); dragging = false; if (v.landing) v.letGo() }
        onPositionChanged: m => {
            if (!pressed || !movable)
                return
            if (!dragging && Math.hypot(m.x - from.x, m.y - from.y) > 8) {
                dragging = true
                v.held = what
                if (what.addr) v.forceActiveFocus() // Esc is for what is in the hand, not for the music
            }
            if (dragging && v.held)
                v.aim(mapToItem(v, m.x, m.y))
        }
        // where it is let go counts, also without a move to there first (touch)
        onReleased: m => { if (dragging) { if (v.held) v.aim(mapToItem(v, m.x, m.y)); v.drop() } else if (containsMouse) tapped(); dragging = false }
        onCanceled: { dragging = false; v.letGo() }
    }

    // The covers of a mix, overlapping, the one that plays in front.
    component Covers: Item {
        id: cs
        property var songs: []
        property real side: 70
        readonly property real step: songs.length > 4 ? side * .36 : side * .64
        visible: AppSettings.covers
        width: visible ? side + Math.max(0, songs.length - 1) * step : 0
        height: side
        Repeater {
            model: cs.songs
            RcpCover {
                id: one
                required property var modelData
                required property int index
                x: index * cs.step
                z: modelData.st === "p" ? 99 : 50 - index
                song: modelData.clip; side: Math.round(cs.side); radius: 8
                Rectangle { anchors.fill: parent; anchors.margins: -2; z: -1; radius: 10; color: RcpLook.bg; visible: cs.songs.length > 1 }
                // no art of its own: its name, on the part that the covers before it leave free
                Txt {
                    readonly property bool front: one.index === 0 || one.modelData.st === "p"
                    visible: !one.real
                    x: (front ? 0 : cs.side - cs.step) + 4; width: (front ? cs.side : cs.step) - 7; height: parent.height
                    text: one.modelData.name || ""; px: 11; font.weight: Font.Bold; color: "white"
                    wrapMode: Text.WordWrap; maximumLineCount: 4; fontSizeMode: Text.Fit; minimumPixelSize: 7; style: Text.Outline; styleColor: "#80000000"; verticalAlignment: Text.AlignVCenter; horizontalAlignment: Text.AlignHCenter
                }
            }
        }
    }

    // What one press plays: its covers; its name is told while the mouse is on it. With covers off in Setup, its name.
    component Frame: Rectangle {
        id: fr
        property var songs: []
        property string name
        property string st: "w"
        property bool missing: false
        property bool paused: false
        property color tint
        readonly property alias over: hover.hovered
        HoverHandler { id: hover; onHoveredChanged: if (hovered) v.told = fr; else if (v.told === fr) v.told = null }
        Component.onDestruction: if (v.told === fr) v.told = null
        width: art.visible ? art.width + 12 : label.width + 42; height: v.side + 12
        radius: 10
        color: st === "p" ? Rink.mix(tint, Rink.panel, .28) : Rink.mix(RcpLook.bg, Rink.panel, .5)
        border.width: st === "n" || st === "p" ? 2 : 1
        border.color: st === "n" || st === "p" ? tint : Rink.mix(Rink.mute, Rink.panel, .4)
        Covers { id: art; x: 6; anchors.verticalCenter: parent.verticalCenter; songs: fr.songs; side: v.side }
        // the one that plays: a sign on its cover
        Rectangle {
            visible: art.visible && fr.st === "p"
            anchors.horizontalCenter: art.horizontalCenter; anchors.bottom: art.bottom; anchors.bottomMargin: 4
            width: says.implicitWidth + 12; height: 17; radius: 5; color: fr.tint
            Txt { id: says; anchors.centerIn: parent; text: fr.paused ? qsTr("PAUSED") : qsTr("PLAYING"); px: 9; font.weight: Font.Bold; color: Rink.accInk }
        }
        Rectangle { visible: art.visible && fr.missing; anchors.fill: art; radius: 8; color: Qt.alpha(RcpLook.bg, .6)
                    Txt { anchors.centerIn: parent; text: qsTr("missing"); px: 11; font.weight: Font.Bold; color: Rink.warn } }
        Column {
            id: label
            visible: !art.visible
            anchors.left: art.right; anchors.leftMargin: art.visible ? 12 : 8; anchors.verticalCenter: parent.verticalCenter
            width: Math.min(150, Math.max(56, whole.advanceWidth + 2))
            TextMetrics { id: whole; font: name.font; text: fr.name }
            Txt { visible: fr.st === "p"; text: fr.paused ? qsTr("PAUSED") : qsTr("PLAYING"); px: 11; font.weight: Font.Bold; font.letterSpacing: 1; color: fr.tint }
            Txt { id: name; width: parent.width; text: fr.name; px: 14; font.weight: Font.DemiBold; wrapMode: Text.Wrap; maximumLineCount: 3; lineHeight: .95
                  color: fr.missing ? Rink.warn : Rink.strong }
            Txt { visible: fr.missing; text: qsTr("missing"); px: 12; color: Rink.warn }
        }
    }

    Item {
        id: bar
        z: 2 // what its buttons say lies over the lanes
        width: parent.width; height: 40
        // the songs to drag in: a drawer at the left
        Rectangle {
            id: shelf
            objectName: "plan-library"
            readonly property bool on: AppSettings.library
            width: 42; height: 38; radius: Rink.radius
            color: on ? Rink.mix(Rink.acc, Rink.panel, .3) : pull.containsMouse ? Rink.line : Rink.panel2
            border.width: 1; border.color: on ? Rink.acc : Rink.line
            RcpIcon { anchors.centerIn: parent; size: 18; stroke: 2; name: "M4 5h16M4 10h16M4 15h9M4 20h9"; color: parent.on ? Rink.strong : Rink.mute }
            MouseArea { id: pull; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: AppSettings.library = !AppSettings.library }
        }
        Txt { visible: !v.byTime; anchors.left: shelf.right; anchors.leftMargin: 14; anchors.right: plays.left; anchors.rightMargin: 16; height: parent.height; px: 13; wrapMode: Text.Wrap; maximumLineCount: 2
              color: v.told ? Rink.strong : Rink.mute
              text: v.told ? v.told.name : qsTr("One frame is one press, the coloured one is next. Click to choose, drag to move, Delete takes it off.") }
        Transport {
            id: plays
            name: "plan"; player: deck
            visible: !v.byTime
            z: 49; x: Math.min((parent.width - width) / 2, keys.x - width - 16)
        }
        Row {
            id: keys
            visible: !v.byTime
            anchors.right: parent.right; spacing: 10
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
    }

    // the two views, at the bottom as an editor's pages: covers, or by the second
    Item {
        id: foot
        anchors.bottom: parent.bottom; width: parent.width; height: 40
        Rectangle { width: parent.width; height: 1; color: RcpLook.line }
        Row {
            id: views
            anchors.horizontalCenter: parent.horizontalCenter; y: 4; spacing: 6
            Repeater {
                model: [{ name: "covers", on: false, text: qsTr("Covers") }, { name: "timeline", on: true, text: qsTr("Timeline") }]
                Rectangle {
                    required property var modelData
                    objectName: "plan-view-" + modelData.name
                    readonly property bool on: modelData.on === v.byTime
                    width: word.implicitWidth + 50; height: 34; radius: Rink.radius
                    color: on ? Rink.mix(Rink.acc, Rink.panel, .3) : see.containsMouse ? Rink.line : "transparent"
                    border.width: 1; border.color: on ? Rink.acc : "transparent"
                    RcpIcon { id: pic; x: 12; anchors.verticalCenter: parent.verticalCenter; size: 16; name: parent.modelData.name; color: parent.on ? Rink.strong : Rink.mute }
                    Txt { id: word; anchors.left: pic.right; anchors.leftMargin: 8; height: parent.height; text: parent.modelData.text; px: 13; font.weight: Font.DemiBold; color: parent.on ? Rink.strong : Rink.mute }
                    MouseArea { id: see; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: AppSettings.timeline = parent.modelData.on }
                }
            }
        }
    }

    Loader {
        id: line
        anchors.fill: parent
        active: v.byTime
        anchors.bottomMargin: foot.height + 10
        z: 1 // its bin stands over the buttons at the bottom
        sourceComponent: RcpTimeline { player: deck; under: foot.height + 10; inset: shelf.x + shelf.width + 16; drawer: library.visible ? library.width + 12 : 0 }
    }

    Flickable {
        id: rows
        anchors.top: bar.bottom; anchors.topMargin: 10; anchors.bottom: foot.top; anchors.bottomMargin: 10
        x: library.visible ? library.width + 14 : 0; width: parent.width - x
        visible: !v.byTime
        clip: true
        contentHeight: col.height
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: rows.contentHeight > rows.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
        // where the pad in the hand lands
        Rectangle {
            objectName: "plan-pad-ghost"
            visible: !!v.lifted
            width: col.width; height: v.laneH; radius: 12
            y: v.lifted ? (v.lifted.index + v.lifted.by) * (v.laneH + col.spacing) : 0
            color: v.lifted ? Rink.mix(v.lifted.tint, RcpLook.bg, .18) : "transparent"
            border.width: 2; border.color: v.lifted ? Rink.mix(v.lifted.tint, RcpLook.bg, .6) : "transparent"
        }
        Column {
            id: col
            width: rows.width - (rows.contentHeight > rows.height + 1 ? 14 : 0)
            spacing: 6
            Repeater {
                id: lanes
                // by number, so that a row stays (and stays scrolled) when its songs change
                model: v.pads.length
                Rectangle {
                    id: lane
                    readonly property var s: v.pads[index] || ({ addr: "", name: "", color: "", mixes: [] })
                    readonly property color tint: Rink.lane(s.color)
                    readonly property bool aimed: !!v.target && v.target.addr === s.addr
                    readonly property bool chosen: s.addr !== "" && s.addr === deck.opened
                    readonly property string title: s.name
                    objectName: "plan-" + s.addr
                    width: col.width; height: v.laneH
                    radius: 12
                    property real dy: 0
                    readonly property int by: Math.max(-index, Math.min(v.pads.length - 1 - index, Math.round(dy / (height + col.spacing))))
                    required property int index
                    z: head.dragging ? 10 : 0
                    opacity: head.dragging ? .9 : 1
                    // the others make room for the one in the hand
                    readonly property real aside: {
                        const l = v.lifted, step = height + col.spacing
                        return !l || l === lane ? 0 : index > l.index && index <= l.index + l.by ? -step : index < l.index && index >= l.index + l.by ? step : 0
                    }
                    transform: Translate { y: lane.dy + lane.slide }
                    property real slide: aside
                    Behavior on slide { enabled: !!v.lifted; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                    function follow() { dy = col.mapFromItem(v, v.hand.x, v.hand.y).y - head.startY }
                    function pullStrip() {
                        const x = strip.mapFromItem(v, v.hand.x, v.hand.y).x
                        strip.contentX = v.scroll(strip.contentX, v.pull(x, strip.width), strip.contentWidth - strip.width)
                    }
                    // what is in the hand, when it would land here; `same`: it is of this pad
                    readonly property bool same: aimed && !!v.held && v.held.addr === s.addr
                    readonly property real room: aimed ? ghost.width + line.spacing : 0
                    color: aimed || head.dragging ? Rink.mix(tint, Rink.panel, .16) : RcpLook.panel
                    border.width: aimed || chosen ? 2 : 1; border.color: aimed || chosen ? tint : RcpLook.line
                    function showMix(i) {
                        const f = mixes.itemAt(i)
                        if (f && (f.x < strip.contentX || f.x + f.width + 24 > strip.contentX + strip.width))
                            strip.contentX = Math.max(0, Math.min(Math.max(0, strip.contentWidth - strip.width), f.x - 90))
                    }
                    // the mix a thing let go here comes before
                    function placeAt(x) {
                        const px = x - strip.x + strip.contentX - line.x - 1
                        for (let i = 0; i < mixes.count; ++i) {
                            const f = mixes.itemAt(i)
                            if (px <= f.x + f.width / 2)
                                return i
                        }
                        return mixes.count
                    }
                    LaneBar { x: 1; y: 10; height: parent.height - 20; tint: lane.tint; lit: !!lane.s.sounds }
                    // the pad's name: dragged up and down, a double click names it
                    MouseArea {
                        id: head
                        objectName: "plan-" + lane.s.addr + "-head"
                        width: 138; height: parent.height
                        preventStealing: true
                        hoverEnabled: true
                        cursorShape: dragging ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                        property bool dragging: false
                        property real startY: 0
                        onPressed: m => { startY = mapToItem(col, m.x, m.y).y; dragging = false }
                        onPositionChanged: m => {
                            if (!pressed) return
                            v.hand = mapToItem(v, m.x, m.y)
                            if (!dragging && Math.abs(mapToItem(col, m.x, m.y).y - startY) > 8) { dragging = true; v.lifted = lane }
                            if (dragging) lane.follow()
                        }
                        function letGo() { const by = dragging ? lane.by : 0; dragging = false; v.lifted = null; lane.dy = 0; return by }
                        onReleased: { const moved = dragging, by = letGo(); if (!moved) v.choose(lane.s.addr); if (by) GameTypes.movePad(lane.s.addr, by) }
                        onCanceled: letGo()
                        onDoubleClicked: v.rename(lane.s.addr, lane.s.name)
                    }
                    Field {
                        objectName: "plan-" + lane.s.addr + "-name"
                        visible: v.naming === lane.s.addr
                        x: 10; width: 122; height: 36; z: 2; anchors.verticalCenter: parent.verticalCenter
                        placeholderText: qsTr("Name")
                        onVisibleChanged: if (visible) { text = v.written; forceActiveFocus(); selectAll() }
                        Component.onCompleted: if (visible) { text = v.written; forceActiveFocus() }
                        onTextChanged: if (visible) v.written = text
                        onAccepted: v.named(true)
                        // a click elsewhere keeps what is written
                        onActiveFocusChanged: if (!activeFocus && v.naming === lane.s.addr && v.written) Qt.callLater(v.named, true)
                        Keys.onEscapePressed: v.named(false)
                    }
                    Rectangle {
                        objectName: "plan-" + lane.s.addr + "-off"
                        visible: v.naming !== lane.s.addr
                        x: 111; y: 2; width: 23; height: 23; radius: 12
                        readonly property bool hot: v.armed === lane.s.addr
                        color: hot || gone.containsMouse ? Rink.mix(Rink.mute, Rink.panel, .3) : "transparent"
                        opacity: hot || head.containsMouse || gone.containsMouse ? 1 : .45
                        Txt { anchors.centerIn: parent; text: "✕"; px: 12; color: parent.hot ? Rink.danger : gone.containsMouse ? Rink.strong : Rink.mute }
                        MouseArea { id: gone; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: v.remove(lane.s.addr) }
                    }
                    // under the name, small, as in an audio editor: its songs in a random order, over again after the last,
                    // and paused rather than ended by a stop
                    Column {
                        visible: v.naming !== lane.s.addr
                        x: 16; width: 116; anchors.verticalCenter: parent.verticalCenter; spacing: dense ? 0 : 1
                        readonly property bool dense: !!lane.s.sounds && v.laneH < 88 // a line more in a low lane
                        Txt { width: parent.width - 20; text: lane.s.name; px: parent.dense ? 16 : 17; font.weight: Font.Bold; color: Rink.strong }
                        PlayingMark { id: plays; objectName: "plan-" + lane.s.addr + "-playing"; tint: lane.tint; moving: !lane.s.paused; most: 121
                                      readonly property string rest: (RcpGame.tick, lane.s, RcpViews.laneLeft(lane.s.addr))
                                      text: (lane.s.paused ? qsTr("PAUSED") : qsTr("PLAYING")) + (rest ? " · " + rest : "")
                                      visible: !!lane.s.sounds && !(note.asked && note.tight) }
                        Txt { id: note; objectName: "plan-" + lane.s.addr + "-note"; width: parent.width; px: 12; color: v.armed === lane.s.addr ? Rink.danger : Rink.mute; wrapMode: Text.Wrap; maximumLineCount: 2
                              // no room for both it and that the lane plays: that, until something is asked
                              readonly property bool tight: v.laneH < 75
                              // room for a second line
                              readonly property bool roomy: v.laneH >= (lane.s.sounds ? 106 : 91)
                              readonly property bool asked: v.armed === lane.s.addr || mixed.over || kept.over || again.over
                              visible: !lane.s.sounds || !tight || asked
                              readonly property string long: (RcpGame.tick, lane.s, RcpViews.laneNote(lane.s.addr, !roomy))
                              // what the switch under the mouse does, else how long the lane is and what is left (#135)
                              text: v.armed === lane.s.addr ? qsTr("Click ✕ again: remove it all")
                                  : mixed.over ? (lane.s.shuffle ? qsTr("Shuffle is on") : qsTr("Shuffle"))
                                  : kept.over ? (lane.s.hold ? qsTr("Carries on where it stopped") : qsTr("Stop goes to the next song"))
                                  : again.over ? (lane.s.loop ? qsTr("Repeat is on") : qsTr("Repeat"))
                                  : lane.s.auto && (!long || head.containsMouse) ? qsTr("Runs by itself") : long || qsTr("Empty") }
                        Item { visible: modes.visible && !parent.dense; width: 1; height: 2 }
                        Row {
                            id: modes
                            visible: v.armed !== lane.s.addr
                            spacing: 5
                            LaneMode { id: mixed; addr: lane.s.addr; objectName: "plan-" + lane.s.addr + "-shuffle"; flag: "SHUFFLE"; on: lane.s.shuffle; icon: "shuffle" }
                            LaneMode { id: again; addr: lane.s.addr; objectName: "plan-" + lane.s.addr + "-loop"; flag: "LOOP"; on: lane.s.loop; icon: "loop" }
                            LaneMode { id: kept; addr: lane.s.addr; objectName: "plan-" + lane.s.addr + "-hold"; flag: "HOLD"; on: lane.s.hold; icon: "carry" }
                        }
                    }
                    Rectangle { x: 138; y: 1; width: 1; height: parent.height - 2; color: RcpLook.line }
                    Flickable {
                        id: strip
                        objectName: "plan-" + lane.s.addr + "-strip"
                        x: 139; width: parent.width - x - 6; height: parent.height
                        clip: true
                        contentWidth: line.width + 24 + (lane.same ? 0 : lane.room)
                        flickableDirection: Flickable.HorizontalFlick
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.horizontal: ScrollBar { height: 6; policy: strip.contentWidth > strip.width ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
                        // the next one in sight when many are played
                        function showNext() {
                            const i = lane.s.mixes.findIndex(m => m.st === "n" || m.st === "p"), f = i > 0 ? mixes.itemAt(i) : null
                            contentX = !f || contentWidth <= width ? 0 : Math.max(0, Math.min(contentWidth - width, f.x - 90))
                        }
                        // where this pad's row was; one just opened shows the next song
                        readonly property string addr: lane.s.addr
                        property string of: ""
                        function settle() {
                            if (v.scrolled[addr] === undefined) showNext()
                            else contentX = Math.max(0, Math.min(contentWidth - width, v.scrolled[addr]))
                            of = addr
                        }
                        onContentXChanged: if (of === addr) v.scrolled[addr] = contentX
                        onAddrChanged: Qt.callLater(settle)
                        Component.onCompleted: Qt.callLater(settle)
                        MouseArea { width: Math.max(strip.width, strip.contentWidth); height: strip.height; onClicked: v.choose(lane.s.addr) }
                        Txt { visible: lane.s.mixes.length === 0 && !lane.aimed; x: 14; height: strip.height; px: 14; color: Rink.mute; text: qsTr("Drag a song here") }
                        Row {
                            id: line
                            x: 12; height: parent.height; spacing: 12
                            Repeater {
                                id: mixes
                                model: lane.s.mixes.length
                                Frame {
                                    id: frame
                                    readonly property var modelData: lane.s.mixes[index] || ({ st: "w", name: "", songs: [] })
                                    required property int index
                                    readonly property bool inHand: !!v.held && v.held.addr === lane.s.addr && v.held.mix === index
                                    objectName: "plan-" + lane.s.addr + "-" + index
                                    property string text: v.mark[st] + " " + modelData.name
                                    songs: modelData.songs; name: modelData.name; st: modelData.st; paused: !!lane.s.paused; missing: !!modelData.missing; tint: lane.tint
                                    anchors.verticalCenter: parent.verticalCenter
                                    opacity: !inHand ? 1 : lane.same ? 0 : .35
                                    // the others make room for it
                                    property real slide: !lane.aimed ? 0 : (index >= v.target.before ? lane.room : 0) - (lane.same && index > v.held.mix ? lane.room : 0)
                                    Behavior on slide { enabled: !!v.held; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                                    transform: Translate { x: frame.slide }
                                    activeFocusOnTab: true
                                    Keys.onReturnPressed: RcpViews.makeMixNext(lane.s.addr, index)
                                    Keys.onDeletePressed: RcpViews.removeMix(lane.s.addr, index)
                                    Keys.onPressed: e => { if (e.key === Qt.Key_Backspace) { RcpViews.removeMix(lane.s.addr, index); e.accepted = true } }
                                    Grab {
                                        anchors.fill: parent
                                        movable: frame.st !== "p"
                                        what: ({ addr: lane.s.addr, mix: frame.index, songs: frame.modelData.songs, name: frame.modelData.name, st: frame.st, color: lane.tint })
                                        onTapped: {
                                            deck.open = lane.s.addr
                                            frame.forceActiveFocus()
                                            // heard from its start; another is left alone when it is the arena's
                                            const s = frame.modelData.songs[0]
                                            if (s && !deck.live) deck.put(s.place, s.start)
                                            RcpViews.makeMixNext(lane.s.addr, frame.index)
                                        }
                                    }
                                    // how far it is heard
                                    Rectangle {
                                        objectName: frame.objectName + "-heard"
                                        readonly property var clock: deck.clock
                                        visible: lane.chosen && !deck.live && deck.mix === frame.index && (deck.going || clock.at > 0)
                                        x: 6; y: parent.height - 5; width: parent.width - 12; height: 3; radius: 1.5; color: Rink.mix(Rink.mute, Rink.panel, .5)
                                        Rectangle { width: parent.width * Math.min(1, parent.clock.at / Math.max(.1, parent.clock.of)); height: 3; radius: 1.5; color: Rink.strong }
                                    }
                                }
                            }
                        }
                        // where it lands: itself, faint
                        Frame {
                            id: ghost
                            objectName: "plan-" + lane.s.addr + "-ghost"
                            visible: lane.aimed
                            readonly property int before: lane.aimed ? v.target.before : 0
                            readonly property var at: lane.aimed ? mixes.itemAt(before) : null
                            songs: lane.aimed ? v.held.songs : []; name: lane.aimed ? v.held.name : ""; st: lane.aimed && v.held.st || "w"; tint: lane.tint
                            x: line.x + (at ? at.x : mixes.count ? line.width + line.spacing : 0) - (lane.same && before > v.held.mix ? lane.room : 0)
                            anchors.verticalCenter: parent.verticalCenter
                            opacity: v.landing ? 1 : .5
                            border.width: 2; border.color: lane.tint
                        }
                    }
                }
            }
            Rectangle {
                objectName: "plan-addpad"
                width: col.width; height: 38; radius: 12
                color: more.containsMouse ? RcpLook.panel : "transparent"
                border.width: 1; border.color: RcpLook.line
                visible: Rcp.connected
                Txt { x: 16; height: parent.height; text: qsTr("+ Add a lane"); px: 14; font.weight: Font.DemiBold; color: Rink.mute }
                MouseArea { id: more; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: GameTypes.addPad(false, qsTr("New lane")) }
            }
            Txt { visible: v.pads.length === 0 && Rcp.connected; text: qsTr("No lanes yet: add one, or load a game type."); color: Rink.mute }
        }
    }

    Rectangle {
        id: library
        objectName: "plan-drawer"
        visible: AppSettings.library
        anchors.top: bar.bottom; anchors.topMargin: 10; anchors.bottom: foot.top; anchors.bottomMargin: 10
        width: Math.max(260, Math.min(320, parent.width * .24))
        radius: 12; color: RcpLook.panel; border.width: 1; border.color: RcpLook.line
        Field {
            id: search
            objectName: "plan-search"
            x: 12; y: 12; width: parent.width - 24
            placeholderText: qsTr("Search, or paste a link")
            readonly property bool isLink: /^(http|spotify:)/i.test(text.trim())
            onTextChanged: if (/^(http|spotify:)/i.test(text.trim())) RcpViews.lookUp(text) // not isLink: it may not have followed yet
        }
        ListView {
            id: list
            anchors.top: search.bottom; anchors.topMargin: 8; anchors.bottom: tip.top; anchors.bottomMargin: 6
            x: 12; width: parent.width - 24
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { }
            // asked again when the server tells of new files or titles
            model: (Rcp.tracksRev, Rcp.clips, RcpViews.linked, RcpViews.library(search.text))
            delegate: Item {
                id: row
                required property var modelData
                required property int index
                objectName: "plan-song-" + index
                property string text: modelData.title
                width: list.width; height: 52
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: RcpLook.line; opacity: .5 }
                RcpCover { id: pic; visible: AppSettings.covers; song: row.modelData.clip; side: 38; radius: 6; anchors.verticalCenter: parent.verticalCenter }
                Txt { anchors.left: pic.visible ? pic.right : parent.left; anchors.leftMargin: 10; anchors.right: len.left; anchors.rightMargin: 8; height: parent.height
                      text: row.modelData.title; px: 14; font.weight: Font.Medium; color: Rink.strong; wrapMode: Text.Wrap; maximumLineCount: 2; lineHeight: .95 }
                Txt { id: len; anchors.right: parent.right; anchors.rightMargin: 10; height: parent.height; text: row.modelData.length ? Util.fmt(row.modelData.length) : ""; num: true; px: 12; color: Rink.mute }
                Grab { anchors.fill: parent
                       what: ({ addr: "", clip: row.modelData.clip, songs: [{ clip: row.modelData.clip, st: "w", name: row.modelData.title }], name: row.modelData.title, long: row.modelData.length || 30, color: Rink.acc }) }
            }
        }
        Txt { id: tip; x: 12; width: parent.width - 24; anchors.bottom: parent.bottom; anchors.bottomMargin: 10; px: 13; color: Rink.mute
              text: list.count ? qsTr("Drag a song to a lane.") : search.isLink ? qsTr("Looking up the link …") : search.text ? qsTr("Nothing found.") : qsTr("The music folder is empty.") }
    }

    RcpBin {
        id: bin
        objectName: "plan-bin"
        anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom
        up: !!v.held && !!v.held.addr && !v.landing
        over: v.binned
        text: qsTr("Take it off the lane"); note: v.held && v.held.songs.length > 1 ? qsTr("The songs stay in Media") : qsTr("The song stays in Media")
    }

    // what the hand holds
    Rectangle {
        objectName: "plan-held"
        rotation: v.binned ? -6 : 0
        visible: !!v.held && !v.landing
        x: v.hand.x + 8; y: v.hand.y + 12; z: 100 // beside the hand, so that the place it lands is seen
        width: lift.width + ghostName.width + 30; height: 68
        radius: 10; color: RcpLook.bg; opacity: .94
        border.width: 2; border.color: v.held ? v.held.color : Rink.acc
        Covers { id: lift; x: 6; y: 6; side: 56; songs: v.held ? v.held.songs : [] }
        Txt { id: ghostName; anchors.left: lift.right; anchors.leftMargin: 10; height: parent.height; width: Math.min(260, implicitWidth); text: v.held ? v.held.name : ""; px: 14; font.weight: Font.DemiBold; color: Rink.strong }
    }
}
