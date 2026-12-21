import QtQuick
import QtQuick.Controls.Basic
import RinkDJ.Core

// Planning (#98): every pad's mixes in play order, as covers. One frame is what one press plays: a song, or songs that
// follow each other by themselves, their covers overlapping. A frame is dragged as one, to another place or another
// pad; a song of the music folder or of Spotify is dragged in from the right. The pads are the tracks: dragged by their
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
    // the pads changed under the hand (a song ended, another screen): what it held may be elsewhere now
    Connections { target: RcpViews; function onLanesChanged() { v.letGo() } }
    function letGo() { held = null; target = null }
    function aim(p) {
        hand = p
        target = null
        for (let i = 0; i < lanes.count; ++i) {
            const l = lanes.itemAt(i), q = l.mapFromItem(v, p.x, p.y)
            if (l.contains(q) && rows.contains(rows.mapFromItem(v, p.x, p.y)))
                target = { addr: l.s.addr, before: l.placeAt(q.x) }
        }
    }
    function drop() {
        const h = held, t = target
        letGo()
        if (!h || !t)
            return
        if (h.clip)
            RcpViews.dropSong(h.clip, t.addr, t.before)
        else
            RcpViews.moveMix(h.addr, h.mix, t.addr, t.before)
    }
    focus: true
    Keys.onEscapePressed: e => { e.accepted = !!held; letGo() }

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
        onPressed: m => { from = Qt.point(m.x, m.y); dragging = false }
        onPositionChanged: m => {
            if (!pressed || !movable)
                return
            if (!dragging && Math.hypot(m.x - from.x, m.y - from.y) > 8) {
                dragging = true
                v.held = what
            }
            if (dragging && v.held)
                v.aim(mapToItem(v, m.x, m.y))
        }
        onReleased: { if (dragging) v.drop(); else if (containsMouse) tapped(); dragging = false }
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
                required property var modelData
                required property int index
                x: index * cs.step
                z: modelData.st === "p" ? 99 : 50 - index
                song: modelData.clip; side: Math.round(cs.side); radius: 8
                Rectangle { anchors.fill: parent; anchors.margins: -2; z: -1; radius: 10; color: RcpLook.bg; visible: cs.songs.length > 1 }
            }
        }
    }

    Item {
        id: bar
        width: parent.width; height: 40
        Txt { anchors.left: parent.left; anchors.right: keys.left; anchors.rightMargin: 16; height: parent.height; px: 14; color: Rink.mute
              text: qsTr("One frame is one press. The coloured one is next: click another to choose it. Drag to move.") }
        Row {
            id: keys
            anchors.right: parent.right; spacing: 10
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
    }

    Flickable {
        id: rows
        anchors.top: bar.bottom; anchors.topMargin: 10; anchors.bottom: parent.bottom
        anchors.left: parent.left; anchors.right: library.left; anchors.rightMargin: 14
        clip: true
        contentHeight: col.height
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: rows.contentHeight > rows.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
        Column {
            id: col
            width: rows.width - (rows.contentHeight > rows.height + 1 ? 14 : 0)
            spacing: 6
            Repeater {
                id: lanes
                model: v.pads
                Rectangle {
                    id: lane
                    required property var modelData
                    readonly property var s: modelData
                    readonly property color tint: Rink.lane(s.color)
                    readonly property bool aimed: !!v.target && v.target.addr === s.addr
                    readonly property string title: s.name
                    objectName: "plan-" + s.addr
                    width: col.width; height: v.laneH
                    radius: 12
                    property real dy: 0
                    readonly property int by: Math.max(-index, Math.min(v.pads.length - 1 - index, Math.round(dy / (height + col.spacing))))
                    required property int index
                    z: head.dragging ? 10 : 0
                    transform: Translate { y: lane.dy }
                    color: aimed || head.dragging ? Rink.mix(tint, Rink.panel, .16) : RcpLook.panel
                    border.width: aimed ? 2 : 1; border.color: aimed ? tint : RcpLook.line
                    // the mix a thing let go here comes before: the one that plays is passed
                    function placeAt(x) {
                        const px = x - strip.x + strip.contentX - line.x - 1
                        for (let i = 0; i < mixes.count; ++i) {
                            const f = mixes.itemAt(i)
                            if (f.st !== "p" && px <= f.x + f.width / 2)
                                return i
                        }
                        return mixes.count
                    }
                    Rectangle { x: 1; y: 10; width: 4; height: parent.height - 20; radius: 2; color: lane.tint }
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
                            const dy = mapToItem(col, m.x, m.y).y - startY
                            if (!dragging && Math.abs(dy) > 8) dragging = true
                            if (dragging) lane.dy = dy
                        }
                        onReleased: { const by = dragging ? lane.by : 0; dragging = false; lane.dy = 0; if (by) GameTypes.movePad(lane.s.addr, by) }
                        onCanceled: { dragging = false; lane.dy = 0 }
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
                        color: hot ? Rink.danger : "transparent"
                        opacity: hot || head.containsMouse || gone.containsMouse ? 1 : .45
                        Txt { anchors.centerIn: parent; text: "✕"; px: 12; color: parent.hot ? Rink.accInk : Rink.mute }
                        MouseArea { id: gone; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: v.remove(lane.s.addr) }
                    }
                    // under the name, small, as in an audio editor: its songs in a random order, and over again after the last
                    component Mode: Rectangle {
                        id: mode
                        property string flag
                        property bool on
                        property alias icon: pic.name
                        readonly property alias over: hand.containsMouse
                        width: 24; height: 18; radius: 5
                        color: on ? Rink.mix(lane.tint, Rink.panel, .35) : over ? Rink.line : "transparent"
                        border.width: 1; border.color: on ? lane.tint : Rink.mix(Rink.mute, Rink.panel, .35)
                        RcpIcon { id: pic; anchors.centerIn: parent; size: 13; color: mode.on ? Rink.strong : Rink.mute }
                        MouseArea { id: hand; anchors.fill: parent; anchors.margins: -3; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: GameTypes.setFlag(lane.s.addr, mode.flag, !mode.on) }
                    }
                    Column {
                        visible: v.naming !== lane.s.addr
                        x: 16; width: 116; anchors.verticalCenter: parent.verticalCenter; spacing: 1
                        Txt { width: parent.width - 20; text: lane.s.name; px: 17; font.weight: Font.Bold; color: Rink.strong }
                        Txt { objectName: "plan-" + lane.s.addr + "-note"; width: parent.width; px: 12; color: v.armed === lane.s.addr ? Rink.danger : Rink.mute; wrapMode: Text.Wrap; maximumLineCount: 2
                              readonly property int n: lane.s.mixes.length
                              readonly property bool many: lane.s.mixes.some(m => m.songs.length > 1)
                              // what the switch under the mouse does, else what is on the pad
                              text: v.armed === lane.s.addr ? qsTr("Click ✕ again: remove it all")
                                  : mixed.over ? (lane.s.shuffle ? qsTr("Shuffle is on") : qsTr("Shuffle"))
                                  : again.over ? (lane.s.loop ? qsTr("Repeat is on") : qsTr("Repeat"))
                                  : lane.s.auto ? qsTr("Runs by itself") : n === 0 ? qsTr("Empty") : many ? (n === 1 ? qsTr("1 mix") : qsTr("%1 mixes").arg(n)) : n === 1 ? qsTr("1 song") : qsTr("%1 songs").arg(n) }
                        Item { visible: modes.visible; width: 1; height: 2 }
                        Row {
                            id: modes
                            visible: v.armed !== lane.s.addr
                            spacing: 5
                            Mode { id: mixed; objectName: "plan-" + lane.s.addr + "-shuffle"; flag: "SHUFFLE"; on: lane.s.shuffle; icon: "shuffle" }
                            Mode { id: again; objectName: "plan-" + lane.s.addr + "-loop"; flag: "LOOP"; on: lane.s.loop; icon: "loop" }
                        }
                    }
                    Rectangle { x: 138; y: 1; width: 1; height: parent.height - 2; color: RcpLook.line }
                    Flickable {
                        id: strip
                        x: 139; width: parent.width - x - 6; height: parent.height
                        clip: true
                        contentWidth: line.width + 24
                        flickableDirection: Flickable.HorizontalFlick
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.horizontal: ScrollBar { height: 6; policy: strip.contentWidth > strip.width ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
                        // the next one in sight when many are played
                        function showNext() {
                            const i = lane.s.mixes.findIndex(m => m.st === "n" || m.st === "p"), f = i > 0 ? mixes.itemAt(i) : null
                            contentX = !f || contentWidth <= width ? 0 : Math.max(0, Math.min(contentWidth - width, f.x - 90))
                        }
                        Component.onCompleted: Qt.callLater(showNext)
                        Txt { visible: lane.s.mixes.length === 0; x: 14; height: strip.height; px: 14; color: Rink.mute; text: qsTr("Drag a song here") }
                        Row {
                            id: line
                            x: 12; height: parent.height; spacing: 12
                            Repeater {
                                id: mixes
                                model: lane.s.mixes
                                Rectangle {
                                    id: frame
                                    required property var modelData
                                    required property int index
                                    readonly property string st: modelData.st
                                    objectName: "plan-" + lane.s.addr + "-" + index
                                    property string text: v.mark[st] + " " + modelData.name
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: art.width + (art.visible ? 12 : 4) + label.width + 38; height: v.side + 12
                                    radius: 10
                                    color: st === "p" ? Rink.mix(lane.tint, Rink.panel, .28) : Rink.mix(RcpLook.bg, Rink.panel, .5)
                                    border.width: st === "n" || st === "p" ? 2 : 1
                                    border.color: st === "n" || st === "p" ? lane.tint : Rink.mix(Rink.mute, Rink.panel, .4)
                                    opacity: v.held && v.held.addr === lane.s.addr && v.held.mix === index ? .35 : 1
                                    activeFocusOnTab: true
                                    Keys.onReturnPressed: RcpViews.makeMixNext(lane.s.addr, index)
                                    Keys.onDeletePressed: RcpViews.removeMix(lane.s.addr, index)
                                    Covers { id: art; x: 6; anchors.verticalCenter: parent.verticalCenter; songs: frame.modelData.songs; side: v.side }
                                    Column {
                                        id: label
                                        anchors.left: art.right; anchors.leftMargin: art.visible ? 12 : 8; anchors.verticalCenter: parent.verticalCenter
                                        width: Math.min(150, Math.max(56, whole.advanceWidth + 2))
                                        TextMetrics { id: whole; font: name.font; text: frame.modelData.name }
                                        Txt { visible: frame.st === "p"; text: qsTr("PLAYING"); px: 11; font.weight: Font.Bold; font.letterSpacing: 1; color: lane.tint }
                                        Txt { id: name; width: parent.width; text: frame.modelData.name; px: 14; font.weight: Font.DemiBold; wrapMode: Text.Wrap; maximumLineCount: 3; lineHeight: .95
                                              color: frame.modelData.missing ? Rink.warn : Rink.strong }
                                        Txt { visible: frame.modelData.missing; text: qsTr("missing"); px: 12; color: Rink.warn }
                                    }
                                    Grab {
                                        anchors.fill: parent
                                        movable: frame.st !== "p"
                                        what: ({ addr: lane.s.addr, mix: frame.index, songs: frame.modelData.songs, name: frame.modelData.name, color: lane.tint })
                                        onTapped: { frame.forceActiveFocus(); RcpViews.makeMixNext(lane.s.addr, frame.index) }
                                    }
                                    Rectangle {
                                        objectName: "plan-" + lane.s.addr + "-" + frame.index + "-remove"
                                        visible: frame.st !== "p"
                                        anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 4
                                        width: 24; height: 24; radius: 12
                                        color: off.containsMouse ? Rink.danger : "transparent"
                                        Txt { anchors.centerIn: parent; text: "✕"; px: 12; color: off.containsMouse ? Rink.accInk : Rink.mute }
                                        MouseArea { id: off; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: RcpViews.removeMix(lane.s.addr, frame.index) }
                                    }
                                }
                            }
                        }
                        // where it lands
                        Rectangle {
                            visible: lane.aimed
                            readonly property var at: lane.aimed ? mixes.itemAt(v.target.before) : null
                            x: at ? line.x + at.x - 8 : mixes.count ? line.x + line.width + 4 : 6
                            y: 8; width: 4; height: strip.height - 16; radius: 2; color: Rink.strong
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
                Txt { x: 16; height: parent.height; text: qsTr("+ Add a pad"); px: 14; font.weight: Font.DemiBold; color: Rink.mute }
                MouseArea { id: more; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: GameTypes.addPad(false) }
            }
            Txt { visible: v.pads.length === 0 && Rcp.connected; text: qsTr("No pads yet: add one, or load a game type."); color: Rink.mute }
        }
    }

    Rectangle {
        id: library
        anchors.top: rows.top; anchors.bottom: parent.bottom; anchors.right: parent.right
        width: Math.max(260, Math.min(340, parent.width * .25))
        radius: 12; color: RcpLook.panel; border.width: 1; border.color: RcpLook.line
        Field {
            id: search
            objectName: "plan-search"
            x: 12; y: 12; width: parent.width - 24
            placeholderText: qsTr("Search, or paste a link")
            readonly property bool isLink: /^(http|spotify:)/i.test(text.trim())
            onTextChanged: if (isLink) RcpViews.lookUp(text)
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
                       what: ({ addr: "", clip: row.modelData.clip, songs: [{ clip: row.modelData.clip, st: "w" }], name: row.modelData.title, color: Rink.acc }) }
            }
        }
        Txt { id: tip; x: 12; width: parent.width - 24; anchors.bottom: parent.bottom; anchors.bottomMargin: 10; px: 13; color: Rink.mute
              text: list.count ? qsTr("Drag a song to a pad.") : search.isLink ? qsTr("Looking up the link …") : search.text ? qsTr("Nothing found.") : qsTr("The music folder is empty.") }
    }

    // what the hand holds
    Rectangle {
        objectName: "plan-held"
        visible: !!v.held
        x: v.hand.x - 30; y: v.hand.y - 24; z: 100
        width: ghost.width + ghostName.width + 30; height: 68
        radius: 10; color: RcpLook.bg; opacity: .94
        border.width: 2; border.color: v.held ? v.held.color : Rink.acc
        Covers { id: ghost; x: 6; y: 6; side: 56; songs: v.held ? v.held.songs : [] }
        Txt { id: ghostName; anchors.left: ghost.right; anchors.leftMargin: 10; height: parent.height; width: Math.min(260, implicitWidth); text: v.held ? v.held.name : ""; px: 14; font.weight: Font.DemiBold; color: Rink.strong }
    }
}
