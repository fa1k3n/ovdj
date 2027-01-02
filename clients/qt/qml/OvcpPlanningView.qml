import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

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
    readonly property var pads: OvcpViews.lanes
    readonly property real laneH: Math.max(72, Math.min(116, (rows.height - 32 - groups.head * OvcpViews.groups.length - 6 * pads.length) / Math.max(1, pads.length)))
    readonly property real side: laneH - 26
    property var told: null // the frame under the mouse: the bar says its name

    // ---- the pads themselves: the one being named, with what is written so far
    property string naming: ""
    property string written: ""
    function rename(addr, name) { written = name; naming = addr }
    function named(ok) { if (ok && naming) GameTypes.rename(naming, written); naming = "" }
    // a lane was let go of over the bin: asked first; one that plays for the arena is not taken (#170)
    function remove(addr) { const l = pads.find(x => x.addr === addr); if (l && !onAir(l)) going.open(addr) }
    function onAir(l) { return !!l.sounds && !l.paused }
    function overBin(p) { return bin.holds(v, p) }
    Connections { target: GameTypes; enabled: v.here; function onAdded(addr) { deck.open = addr; Qt.callLater(() => {
        const y = groups.base.tops[addr] || 0
        if (y < rows.contentY || y + v.laneH > rows.contentY + rows.height) rows.contentY = Math.max(0, Math.min(rows.contentHeight - rows.height, y - rows.height / 2))
    }) }
        function onMoved(addr, to) { if (deck.open === addr) deck.open = to } }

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
        target: OvcpViews
        function onLanesChanged() {
            const h = v.held
            if (!h && v.byTime) return // the timeline sees to its own hand (#269)
            if (!h || v.landing) return v.letGo()
            const l = h.addr ? v.pads.find(x => x.addr === h.addr) : null, m = l ? l.mixes[h.mix] : null
            if (h.addr && (!m || m.st === "p" || m.name !== h.name)) v.letGo()
        }
    }
    function letGo() { target = null; binned = false; held = null; landing = false; landed.stop(); if (line.item) line.item.letGo() }
    // the other view: every second of a lane, to set how its songs meet
    readonly property bool byTime: AppSettings.timeline && !byCard
    // the card of a show (#453), when there is one
    property bool wantsCard: false
    readonly property bool byCard: wantsCard && OvcpGame.card.count !== undefined
    onByCardChanged: if (!byCard) forceActiveFocus()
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
                v.lifted.grip.follow()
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
            l.held = { kind: "new", addr: "", all: !!held.all, clip: held.clip, songs: held.songs, name: held.name, span: held.span }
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
            return OvcpViews.removeMix(h.addr, h.mix)
        }
        if (!h || !t || (h.addr === t.addr && (t.before === h.mix || t.before === h.mix + 1)))
            return letGo()
        landing = true
        landed.restart()
        if (h.all)
            OvcpViews.dropLinked(t.addr, t.before)
        else if (h.clip)
            OvcpViews.dropSong(h.clip, t.addr, t.before)
        else
            OvcpViews.moveMix(h.addr, h.mix, t.addr, t.before)
    }
    // the chosen lane, and what plays it, in both views (#164)
    LanePlayer { id: deck; pads: v.pads; onMoved: if (!v.byTime) v.show() }
    // in the covers, when a lane plays for the arena (or is paused), Space is that one's press: what we listen to would cover it
    function space() { if (byCard) OvcpGame.space(); else if (!byTime && !OvcpGame.listening && pads.some(l => l.sounds)) OvcpGame.space(); else deck.playPause() }
    // a ShuttlePRO (#384): in the timeline it winds the chosen lane, in the covers its ring scrolls
    Connections {
        target: Controls; enabled: v.here
        function onJogged(steps) { if (v.byTime && v.free) deck.wind(steps * (deck.live ? 1 : .1), false) }
        function onRolled(sec) { if (v.byTime && v.free) deck.wind(sec, true) }
        function onRested() { deck.unwind(false) }
        function onPositionChanged() { if (!Controls.position) deck.unwind(true) }
    }
    ShuttleScroll { list: rows; on: !v.byTime && v.free }
    function shuttleKey(fn) {
        if (fn !== "next" && fn !== "prev") return false
        if (v.free) deck.jump(fn === "next" ? 1 : -1)
        return true
    }
    function choose(addr) { deck.open = addr; forceActiveFocus() }
    // the frame the line is in, in sight
    function show() { const l = lanes.itemAt(pads.findIndex(x => x.addr === deck.opened)); if (l) l.showMix(deck.mix) }
    focus: true
    // the page is built once and kept (#416): it rests while another is shown, and is as new when it is opened
    // Not shown until the window says so: to be built is not to be left, which ends what is heard.
    property bool here: false
    onHereChanged: here ? enter() : leave()
    function enter() { OvcpViews.forgetEdits(); if (line.item) line.item.enter() }
    function leave() {
        if (lifted) lifted.grip.letGo()
        letGo(); naming = ""; armNewGame = false
        deck.rest(); going.close(); setup.close(); menu.close(); handing.close(); songList.rest()
    }
    // not while something is in the hand, or a question is over the page
    readonly property bool free: here && !byCard && !held && !lifted && !setup.visible && !going.visible && (!line.item || (!line.item.held && !line.item.lifted && !line.item.edging))
    Shortcut { sequence: "Ctrl+Z"; enabled: v.free; onActivated: OvcpViews.undo() }
    Shortcut { sequence: "Ctrl+Shift+Z"; enabled: v.free; onActivated: OvcpViews.redo() }
    Keys.onEscapePressed: e => { if (byCard) { e.accepted = false; return } e.accepted = !!held || !!lifted; if (lifted) lifted.grip.letGo(); letGo() }
    Keys.onPressed: e => { if (e.key === Qt.Key_Home && !byTime) { deck.toStart(); e.accepted = true } }

    // Drags what it lies on; a press without a move is a click.
    component Grab: Grip {
        property var what: null
        onBegan: if (v.landing) v.letGo()
        onLifted: {
            v.held = what
            if (what.addr) v.forceActiveFocus() // Esc is for what is in the hand, not for the music
        }
        onCarried: (x, y) => { if (v.held) v.aim(mapToItem(v, x, y)) }
        onDropped: (x, y) => { if (v.held) v.aim(mapToItem(v, x, y)); v.drop() }
        onLost: v.letGo()
    }

    // The covers of a mix, overlapping, the one that plays in front.
    component Covers: Item {
        id: cs
        property var songs: []
        property real side: 70
        readonly property real step: songs.length > 4 ? side * .36 : side * .64
        visible: AppSettings.covers
        width: visible && songs.length ? side + (songs.length - 1) * step : 0
        height: side
        Repeater {
            model: cs.songs
            OvcpCover {
                id: one
                required property var modelData
                required property int index
                x: index * cs.step
                z: modelData.st === "p" ? 99 : 50 - index
                song: modelData.clip; side: Math.round(cs.side); radius: 8
                Rectangle { anchors.fill: parent; anchors.margins: -2; z: -1; radius: 10; color: OvcpLook.bg; visible: cs.songs.length > 1 }
                // a song of Spotify is told from the own files (#134)
                SourceMark { visible: one.modelData.clip.startsWith("spotify:") || !!one.modelData.venue || !!one.modelData.away; objectName: "plan-spotify"; spotify: one.modelData.clip.startsWith("spotify:"); venue: !!one.modelData.venue; away: !!one.modelData.away; badge: true; size: Math.min(14, cs.side / 4); z: 2; anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 3 }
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
        property bool check: false // planned at home with another version of the song (#179)
        property bool silent: false // a venue's song with no Spotify track to hear it by (#178)
        property bool paused: false
        property color tint
        readonly property alias over: hover.hovered
        HoverHandler { id: hover; onHoveredChanged: if (hovered) v.told = fr; else if (v.told === fr) v.told = null }
        Component.onDestruction: if (v.told === fr) v.told = null
        width: art.visible ? art.width + 12 : label.width + 42; height: v.side + 12
        radius: 10
        color: st === "p" ? Rink.mix(tint, Rink.panel, .28) : Rink.mix(OvcpLook.bg, Rink.panel, .5)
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
        Rectangle { visible: art.visible && (fr.missing || fr.silent || fr.check); anchors.fill: art; radius: 8; color: Qt.alpha(OvcpLook.bg, .6)
                    Txt { anchors.centerIn: parent; text: fr.missing ? qsTr("missing") : fr.silent ? qsTr("silent") : qsTr("check"); px: 11; font.weight: Font.Bold; color: Rink.warn } }
        Column {
            id: label
            visible: !art.visible
            anchors.left: art.right; anchors.leftMargin: art.visible ? 12 : 8; anchors.verticalCenter: parent.verticalCenter
            width: Math.min(150, Math.max(56, whole.advanceWidth + 2))
            TextMetrics { id: whole; font: name.font; text: fr.name }
            Txt { visible: fr.st === "p"; text: fr.paused ? qsTr("PAUSED") : qsTr("PLAYING"); px: 11; font.weight: Font.Bold; font.letterSpacing: 1; color: fr.tint }
            Txt { id: name; width: parent.width; text: fr.name; px: 14; font.weight: Font.DemiBold; wrapMode: Text.Wrap; maximumLineCount: 3; lineHeight: .95
                  color: fr.missing ? Rink.warn : Rink.strong }
            Txt { visible: fr.missing || fr.silent || fr.check; text: fr.missing ? qsTr("missing") : fr.silent ? qsTr("not heard here") : qsTr("check the points"); px: 12; color: Rink.warn }
        }
    }

    Item {
        id: bar
        visible: !v.byCard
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
            OvcpIcon { anchors.centerIn: parent; size: 18; stroke: 2; name: "M4 5h16M4 10h16M4 15h9M4 20h9"; color: parent.on ? Rink.strong : Rink.mute }
            Hit { id: pull; onClicked: AppSettings.library = !AppSettings.library }
        }
        // every edit since the page was opened (#315)
        Row {
            id: back
            anchors.left: shelf.right; anchors.leftMargin: 8
            LookTool { objectName: "plan-undo"; dim: !OvcpViews.undoes; icon: "M8 5L4 9l4 4M4 9h10a5 5 0 0 1 0 10h-4"
                       tip: OvcpViews.undoes ? qsTr("Undo: %1 (Ctrl+Z)").arg(OvcpViews.undoes) : qsTr("Nothing to undo"); onClicked: OvcpViews.undo() }
            LookTool { objectName: "plan-redo"; dim: !OvcpViews.redoes; icon: "M16 5l4 4-4 4M20 9H10a5 5 0 0 0 0 10h4"
                       tip: OvcpViews.redoes ? qsTr("Redo: %1 (Ctrl+Shift+Z)").arg(OvcpViews.redoes) : qsTr("Nothing to redo"); onClicked: OvcpViews.redo() }
        }
        Txt { visible: !v.byTime; anchors.left: back.right; anchors.leftMargin: 14; anchors.right: plays.left; anchors.rightMargin: 16; height: parent.height; px: 13; wrapMode: Text.Wrap; maximumLineCount: 2
              color: v.told ? Rink.strong : Rink.mute
              text: v.told ? v.told.name : qsTr("One frame is one press, the coloured one is next. Click to choose, drag to move, Delete takes it off.") }
        Transport {
            id: plays
            name: "plan"; player: deck
            visible: !v.byTime
            z: 49; x: (parent.width - width) / 2
        }
    }

    // the two views, at the bottom as an editor's pages: covers, or by the second
    Item {
        id: foot
        anchors.bottom: parent.bottom; width: parent.width; height: 40
        Rectangle { width: parent.width; height: 1; color: OvcpLook.line }
        // of the whole Set list, whichever view shows (#355)
        Btn {
            objectName: "btn-newgame"
            anchors.right: parent.right; y: 4; height: 34
            kind: v.armNewGame ? "red" : "acc"
            text: v.armNewGame ? qsTr("Click again: new game") : qsTr("New game")
            onClicked: {
                if (!v.armNewGame) {
                    if (OvcpViews.newGameWaits()) return
                    v.armNewGame = true; disarm.restart(); return
                }
                v.armNewGame = false
                OvcpViews.newGame()
            }
        }
        Row {
            id: views
            anchors.horizontalCenter: parent.horizontalCenter; y: 4; spacing: 6
            Repeater {
                model: [{ name: "covers", text: qsTr("Covers") }, { name: "timeline", text: qsTr("Timeline") }].concat(OvcpGame.card.count !== undefined ? [{ name: "card", text: qsTr("Card") }] : [])
                Rectangle {
                    required property var modelData
                    objectName: "plan-view-" + modelData.name
                    readonly property bool on: modelData.name === (v.byCard ? "card" : v.byTime ? "timeline" : "covers")
                    width: word.implicitWidth + 50; height: 34; radius: Rink.radius
                    color: on ? Rink.mix(Rink.acc, Rink.panel, .3) : see.containsMouse ? Rink.line : "transparent"
                    border.width: 1; border.color: on ? Rink.acc : "transparent"
                    OvcpIcon { id: pic; x: 12; anchors.verticalCenter: parent.verticalCenter; size: 16; name: parent.modelData.name === "card" ? "ingame" : parent.modelData.name; color: parent.on ? Rink.strong : Rink.mute }
                    Txt { id: word; anchors.left: pic.right; anchors.leftMargin: 8; height: parent.height; text: parent.modelData.text; px: 13; font.weight: Font.DemiBold; color: parent.on ? Rink.strong : Rink.mute }
                    Hit { id: see; onClicked: { const to = parent.modelData.name; if (to !== "card") AppSettings.timeline = to === "timeline"; v.wantsCard = to === "card" } }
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
        sourceComponent: OvcpTimeline { onThrown: addr => v.remove(addr); onAdds: (ch, name) => setup.openNew(ch, name); onAsked: (addr, p) => menu.openAt(addr, mapToItem(v, p.x, p.y)); onHanded: (addr, chip) => handing.openAt(addr, chip); player: deck; under: foot.height + 10; inset: back.x + back.width + 12; drawer: library.visible ? library.width + 12 : 0 }
    }

    Flickable {
        id: rows
        anchors.top: bar.bottom; anchors.topMargin: 10; anchors.bottom: foot.top; anchors.bottomMargin: 10
        x: library.visible ? library.width + 14 : 0; width: parent.width - x
        visible: !v.byTime && !v.byCard
        clip: true
        contentHeight: col.height
        LaneGroups { id: groups; groups: OvcpViews.groups; rowH: v.laneH; top: 32
                     lifted: v.lifted && !v.binned ? { addr: v.lifted.s.addr, dy: v.lifted.dy } : null }
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: rows.contentHeight > rows.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
        // where the pad in the hand lands
        Rectangle {
            objectName: "plan-pad-ghost"
            visible: !!v.lifted
            width: col.width; height: v.laneH; radius: 12
            y: v.lifted ? groups.y(v.lifted.s.addr) : 0
            color: v.lifted ? Rink.mix(v.lifted.tint, OvcpLook.bg, .18) : "transparent"
            border.width: 2; border.color: v.lifted ? Rink.mix(v.lifted.tint, OvcpLook.bg, .6) : "transparent"
        }
        Item {
            id: col
            width: rows.width - (rows.contentHeight > rows.height + 1 ? 14 : 0)
            height: groups.now.height
            readonly property real spacing: groups.space
            Txt { objectName: "plan-rule"; visible: Ovcp.connected; height: 26; px: 13; color: Rink.mute; text: qsTr("Lanes in the same bus take turns. Buses play together.") }
            BusAdd { named: "plan"; anchors.right: parent.right; height: 26; visible: Ovcp.connected }
            Repeater {
                model: Rows { of: OvcpViews.groups.length }
                GroupHead { required property int index
                    named: "plan"; group: OvcpViews.groups[index] || ({ ch: 0, name: "", music: true, lanes: [] })
                    y: groups.now.heads[index] || 0; width: col.width; lit: !!groups.landing && groups.landing.ch === group.ch
                    adds: !group.music ? qsTr("+ Add a sound effect") : qsTr("+ Add a lane")
                    onAdd: setup.openNew(group.ch, !group.music ? qsTr("New sound") : qsTr("New lane")) }
            }
            Repeater {
                id: lanes
                // by number, so that a row stays (and stays scrolled) when its songs change
                model: Rows { of: v.pads.length }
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
                    // its place, and how far the lane in the hand moves it from there
                    readonly property real own: groups.base.tops[s.addr] || 0
                    readonly property var landing: carried ? groups.landing : null
                    y: own
                    required property int index
                    z: carried ? 10 : 0
                    opacity: !carried ? 1 : v.binned ? .3 : .9
                    // the others make room for the one in the hand
                    readonly property real aside: carried ? 0 : groups.y(s.addr) - own
                    transform: Translate { y: lane.dy + lane.slide }
                    property real slide: aside
                    Behavior on slide { enabled: !!v.lifted; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                    property var grip: null // what it is held by
                    readonly property bool carried: v.lifted === lane
                    function pullStrip() {
                        const x = strip.mapFromItem(v, v.hand.x, v.hand.y).x
                        strip.contentX = v.scroll(strip.contentX, v.pull(x, strip.width), strip.contentWidth - strip.width)
                    }
                    // what is in the hand, when it would land here; `same`: it is of this pad
                    readonly property bool same: aimed && !!v.held && v.held.addr === s.addr
                    readonly property real room: aimed ? ghost.width + line.spacing : 0
                    color: aimed || carried ? Rink.mix(tint, Rink.panel, .16) : OvcpLook.panel
                    border.width: aimed || chosen ? 2 : 1; border.color: aimed || chosen ? tint : OvcpLook.line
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
                    // anywhere on the lane, its songs too
                    function menuAt(p) { menu.openAt(s.addr, mapToItem(v, p.x, p.y)) }
                    TapHandler { acceptedButtons: Qt.RightButton; onTapped: e => lane.menuAt(e.position) }
                    LaneBar { x: 1; y: 10; height: parent.height - 20; tint: lane.tint; lit: !!lane.s.sounds }
                    // the pad's name: dragged up and down, a double click names it
                    LaneHead {
                        id: head
                        objectName: "plan-" + lane.s.addr + "-head"
                        width: 148; height: parent.height
                        view: v; lane: parent; column: col
                        onTapped: v.choose(lane.s.addr)
                        onPlaced: (ch, at) => GameTypes.placeLane(lane.s.addr, ch, at)
                        onThrown: v.remove(lane.s.addr)
                        onDoubleClicked: v.rename(lane.s.addr, lane.s.name)
                    }
                    Field {
                        objectName: "plan-" + lane.s.addr + "-name"
                        visible: v.naming === lane.s.addr && lane.s.addr !== "" // a row that goes has none, and took the keys
                        x: 10; width: 132; height: 36; z: 2; anchors.verticalCenter: parent.verticalCenter
                        placeholderText: qsTr("Name")
                        onVisibleChanged: if (visible) { text = v.written; forceActiveFocus(); selectAll() }
                        Component.onCompleted: if (visible) { text = v.written; forceActiveFocus() }
                        onTextChanged: if (visible) v.written = text
                        onAccepted: v.named(true)
                        // a click elsewhere keeps what is written
                        onActiveFocusChanged: if (!activeFocus && v.naming === lane.s.addr && v.written) Qt.callLater(v.named, true)
                        Keys.onEscapePressed: v.named(false)
                    }
                    // under the name, small, as in an audio editor: its songs in a random order, over again after the last,
                    // and paused rather than ended by a stop
                    Column {
                        visible: v.naming !== lane.s.addr
                        x: 16; width: 126; anchors.verticalCenter: parent.verticalCenter; spacing: dense ? 0 : 1
                        readonly property bool dense: !!lane.s.sounds && v.laneH < 88 // a line more in a low lane
                        Txt { width: parent.width - 20; text: lane.s.name; px: parent.dense ? 16 : 17; font.weight: Font.Bold; color: Rink.strong }
                        PlayingMark { id: plays; objectName: "plan-" + lane.s.addr + "-playing"; tint: lane.tint; moving: !lane.s.paused; most: 131
                                      readonly property string rest: (OvcpGame.tick, lane.s, OvcpViews.laneLeft(lane.s.addr))
                                      text: (lane.s.paused ? qsTr("PAUSED") : qsTr("PLAYING")) + (rest ? " · " + rest : "")
                                      visible: !!lane.s.sounds }
                        Txt { id: note; objectName: "plan-" + lane.s.addr + "-note"; width: parent.width; px: 12; color: Rink.mute; wrapMode: Text.Wrap; maximumLineCount: 2
                              // no room for both it and that the lane plays: that
                              readonly property bool tight: v.laneH < 75
                              // room for a second line
                              readonly property bool roomy: v.laneH >= (lane.s.sounds ? 106 : 91) + (modes.two ? 23 : 0)
                              visible: !lane.s.sounds || !tight
                              readonly property string span: (OvcpGame.tick, lane.s, OvcpViews.laneNote(lane.s.addr, !roomy))
                              // how long the lane is and what is left (#135)
                              text: span || (lane.s.goesOn ? qsTr("Runs by itself") : qsTr("Empty")) }
                        Item { visible: modes.visible && !parent.dense; width: 1; height: 2 }
                        LaneModes {
                            id: modes
                            s: lane.s; base: "plan-" + lane.s.addr; two: v.laneH >= 98
                            // not reached through the list's edge: only while they are in sight
                            opacity: !v.byTime && lane.y + lane.height / 2 + 8 > rows.contentY && lane.y + lane.height - 4 < rows.contentY + rows.height ? 1 : 0
                        }
                    }
                    Rectangle { x: 148; y: 1; width: 1; height: parent.height - 2; color: OvcpLook.line }
                    // whether In-game has a shortcut for it (#351), or a press that adds one
                    Rectangle {
                        id: placed
                        readonly property bool there: !!lane.s.show
                        objectName: "plan-" + lane.s.addr + "-ingame"
                        property string text: said.text
                        anchors.right: parent.right; anchors.rightMargin: 9; y: 8; z: 2; width: said.implicitWidth + (there ? 40 : adds.implicitWidth + 50); height: 28; radius: 8
                        color: im.containsMouse && !there ? OvcpLook.menu : "transparent"; border.width: 1; border.color: OvcpLook.line
                        OvcpIcon { x: 9; anchors.verticalCenter: parent.verticalCenter; name: "ingame"; size: 15; color: parent.there ? OvcpLook.acc : OvcpLook.mute }
                        Txt { id: said; x: 30; height: parent.height; px: 12; font.weight: Font.DemiBold; color: parent.there ? OvcpLook.acc : Rink.mute; text: parent.there ? qsTr("In-game") : qsTr("Not in In-game") }
                        Txt { id: adds; visible: !parent.there; anchors.right: parent.right; anchors.rightMargin: 10; height: parent.height; px: 12; font.weight: Font.DemiBold; color: OvcpLook.acc; text: qsTr("+ Add") }
                        Hit { id: im; enabled: !parent.there; onClicked: GameTypes.setShow(lane.s.addr, true) }
                    }
                    Flickable {
                        id: strip
                        readonly property Item owner: lane
                        objectName: "plan-" + lane.s.addr + "-strip"
                        x: 149; width: parent.width - x - placed.width - 16; height: parent.height
                        clip: true
                        contentWidth: line.width + 24 + (hands.text ? hands.width + 12 : 0) + (lane.same ? 0 : lane.room)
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
                            if (typeof v === "undefined" || !v) return // called later, when the lane has gone: its names are gone too
                            if (v.scrolled[addr] === undefined) showNext()
                            else contentX = Math.max(0, Math.min(contentWidth - width, v.scrolled[addr]))
                            of = addr
                        }
                        onContentXChanged: if (of === addr) v.scrolled[addr] = contentX
                        onAddrChanged: Qt.callLater(settle)
                        Component.onCompleted: Qt.callLater(settle)
                        LaneHead {
                            objectName: "plan-" + lane.s.addr + "-empty"
                            width: Math.max(strip.width, strip.contentWidth); height: strip.height
                            view: v; lane: strip.owner; column: col; songs: strip
                            onTapped: v.choose(lane.s.addr)
                            onPlaced: (ch, at) => GameTypes.placeLane(lane.s.addr, ch, at)
                            onThrown: v.remove(lane.s.addr)
                        }
                        Txt { id: hint; visible: lane.s.mixes.length === 0 && !lane.aimed; x: 14; height: strip.height; px: 14; color: Rink.mute; text: qsTr("Drag a song here") }
                        Row {
                            id: line
                            x: 12; height: parent.height; spacing: lane.s.beats && lane.s.goesOn ? 28 : 12 // room for how two songs meet (#529)
                            Repeater {
                                id: mixes
                                model: Rows { of: lane.s.mixes.length }
                                Frame {
                                    id: frame
                                    readonly property var modelData: lane.s.mixes[index] || ({ st: "w", name: "", songs: [] })
                                    required property int index
                                    readonly property bool inHand: !!v.held && v.held.addr === lane.s.addr && v.held.mix === index
                                    objectName: "plan-" + lane.s.addr + "-" + index
                                    property string text: v.mark[st] + " " + modelData.name
                                    songs: modelData.songs; name: modelData.name; st: modelData.st; paused: !!lane.s.paused; missing: !!modelData.missing; silent: !!modelData.silent; check: !!modelData.check; tint: lane.tint
                                    anchors.verticalCenter: parent.verticalCenter
                                    opacity: !inHand ? 1 : lane.same ? 0 : .35
                                    // the others make room for it
                                    property real slide: !lane.aimed ? 0 : (index >= v.target.before ? lane.room : 0) - (lane.same && index > v.held.mix ? lane.room : 0)
                                    Behavior on slide { enabled: !!v.held; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
                                    transform: Translate { x: frame.slide }
                                    activeFocusOnTab: true
                                    Keys.onReturnPressed: OvcpViews.makeMixNext(lane.s.addr, index)
                                    Keys.onDeletePressed: OvcpViews.removeMix(lane.s.addr, index)
                                    Keys.onPressed: e => { if (e.key === Qt.Key_Backspace) { OvcpViews.removeMix(lane.s.addr, index); e.accepted = true } }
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
                                            OvcpViews.makeMixNext(lane.s.addr, frame.index)
                                        }
                                    }
                                    JoinMark { objectName: frame.objectName + "-meets"; into: frame.modelData; opacity: lane.aimed || frame.index === 0 ? 0 : 1
                                               x: -(line.spacing + width) / 2; anchors.verticalCenter: parent.verticalCenter }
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
                    // where it goes over to, after its last song; in sight at the strip's edge when that is not (#330)
                    LaneThen {
                        id: hands
                        objectName: "plan-" + lane.s.addr + "-then"
                        readonly property real end: (lane.s.mixes.length ? line.x + line.width : hint.x + hint.implicitWidth) + 12 - strip.contentX
                        readonly property real last: strip.width - width - 8
                        then: lane.s.then || ({}); opens: true; floats: end > last
                        visible: text !== "" && !lane.aimed
                        x: strip.x + Math.min(end, last); anchors.verticalCenter: parent.verticalCenter
                        onClicked: handing.openAt(lane.s.addr, hands)
                    }
                }
            }
        }
    }

    Rectangle {
        id: library
        objectName: "plan-drawer"
        visible: AppSettings.library && !v.byCard
        anchors.top: bar.bottom; anchors.topMargin: 10; anchors.bottom: foot.top; anchors.bottomMargin: 10
        width: Math.max(260, Math.min(320, parent.width * .24))
        radius: 12; color: OvcpLook.panel; border.width: 1; border.color: OvcpLook.line
        SongList {
            id: songList
            name: "plan"
            anchors.fill: parent; anchors.margins: 12
            sounding: { const out = []; for (const l of OvcpViews.lanes) if (l.sounds) for (const m of l.mixes) for (const s of m.songs) if (s.st === "p") out.push(s.clip); return out }
            moving: OvcpViews.lanes.some(l => l.sounds && !l.paused)
            hint: qsTr("Drag one to a lane")
            hand: Grab {
                readonly property var s: parent.song
                what: ({ addr: "", clip: s.clip, songs: [{ clip: s.clip, st: "w", name: s.title }], name: s.title, span: s.length || 30, color: Rink.acc })
            }
            handAll: Grab {
                what: ({ addr: "", all: true, clip: parent.songs[0], songs: parent.songs.slice(0, 4).map(c => ({ clip: c, st: "w", name: "" })), name: parent.text, span: 240, color: Rink.acc })
            }
        }
    }

    Loader {
        anchors.fill: parent; anchors.bottomMargin: foot.height + 10
        active: v.byCard
        z: 3
        sourceComponent: CardView { here: v.here }
    }

    OvcpBin {
        id: bin
        objectName: "plan-bin"
        anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom
        up: (!!v.held && !!v.held.addr && !v.landing) || !!v.lifted
        over: v.binned
        lane: v.lifted ? v.lifted.s : null
        text: qsTr("Take it off the lane"); note: v.held && v.held.songs.length > 1 ? qsTr("The songs stay in Media") : qsTr("The song stays in Media")
    }

    // what the hand holds
    Rectangle {
        objectName: "plan-held"
        rotation: v.binned ? -6 : 0
        visible: (!!v.held && !v.landing) || (!!v.lifted && v.binned)
        x: v.hand.x + 8; y: v.hand.y + 12; z: 100 // beside the hand, so that the place it lands is seen
        width: lift.visible ? lift.width + 12 : ghostName.width + 28; height: lift.visible ? 68 : 40
        radius: 10; color: OvcpLook.bg; opacity: .94
        border.width: 2; border.color: v.held ? v.held.color : v.lifted ? v.lifted.tint : Rink.acc
        Covers { id: lift; objectName: "plan-held-covers"; visible: AppSettings.covers && songs.length > 0; x: 6; y: 6; side: 56; songs: v.held ? v.held.songs : [] }
        // its cover tells what it is (#316); the name stands for it when there are no covers, and for a lane
        Txt { id: ghostName; objectName: "plan-held-name"; visible: !lift.visible; x: 14; height: parent.height; width: Math.min(260, implicitWidth); text: v.held ? v.held.name : v.lifted ? v.lifted.s.name : ""; px: 14; font.weight: Font.DemiBold; color: Rink.strong }
    }

    LaneRemove { id: going; anchors.fill: parent; z: 200; onClosed: v.forceActiveFocus() }
    LaneDialog { id: setup; anchors.fill: parent; z: 200; onClosed: v.forceActiveFocus() }
    HandOverPop { id: handing }
    LaneMenu { id: menu; onEdit: addr => setup.openEdit(addr); onRemove: addr => v.remove(addr)
               onRename: addr => { const l = v.pads.find(x => x.addr === addr); if (!v.byTime) v.rename(addr, l.name); else { line.item.written = l.name; line.item.naming = addr } } }
}
