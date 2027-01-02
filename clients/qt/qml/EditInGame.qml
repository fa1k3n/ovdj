import QtQuick
import Ovdj.Core

// In-game's shortcuts are edited (#351, `design/ux/351b-02-in-game-edit.png`): each where it is, with what it does and its size.
// Dragged it moves, onto another they trade places, and what is seen meanwhile is what it will be when it is let go (#1028). Nothing here
// plays: the blocks are above what they stand for. A shortcut held in In-game begins it, in the hand already (#1027).
Item {
    id: v
    objectName: "edit-ingame"
    property real under // how far below its top the shortcuts begin
    property real cellW
    property real gap
    signal dialog(string id)
    signal go(string view)
    readonly property var blocks: GameTypes.blocks
    readonly property var says: ({ announce: qsTr("Announce"), stop: qsTr("Fade out"), stopnow: qsTr("Stop now"), entrance: qsTr("Entrance"), nextmatch: qsTr("Next match"), someone: qsTr("Someone else") })
    function laneName(addr) { const l = OvcpViews.lanes.find(x => x.addr === addr); return l ? l.name : "" }
    function autoName(id) { const a = Automations.instances.find(x => String(x.id) === String(id)); return a ? a.title : qsTr("one that is gone") }
    function does(a) {
        return a.kind === "play" ? qsTr("Plays %1").arg(laneName(a.arg)) : a.kind === "run" ? qsTr("Runs %1").arg(autoName(a.arg))
             : a.kind === "announce" ? (a.arg === "hold" ? qsTr("Announce, while held") : qsTr("Announce, on and off")) : a.kind === "arm" ? qsTr("Arms %1").arg(OvcpLook.transition(a.arg)) : a.kind === "stop" ? qsTr("Stops the music")
             : a.kind === "entrance" ? qsTr("Whoever is in the match now") : a.kind === "nextmatch" ? qsTr("Goes on in the card") : a.kind === "someone" ? qsTr("Everyone on the card") : qsTr("Cuts all sound")
    }
    function called(b) { return b.name || (b.actions[0].kind === "arm" ? OvcpLook.transition(b.actions[0].arg) : "") || says[b.actions[0].kind] || (b.actions[0].kind === "run" ? autoName(b.actions[0].arg) : "") }
    property string menuOf: ""
    readonly property var picked: blocks.find(b => b.id === menuOf) || null
    property string going: ""
    readonly property var leaving: blocks.find(b => b.id === going) || null
    function remove(id) { menuOf = ""; going = id }
    // the one in the hand: how far it has come, and where the hand is, both on `floor`
    property string carried: ""
    property point from
    property point at
    readonly property var inHand: blocks.find(b => b.id === carried) || null
    readonly property bool over: at.x >= 0 && at.y >= 0 && at.x < floor.width && at.y < floor.height
    readonly property real cellX: inHand ? inHand.x + (at.x - from.x) / floor.cw : 0
    readonly property real cellY: inHand ? inHand.y + (at.y - from.y) / floor.ch : 0
    /// The places as they will be, of those that change them; none outside, where it is let go without a move.
    readonly property var after: inHand && over ? GameTypes.blocksMovedTo(carried, cellX, cellY) : ({})
    // the others of an entrance, `entrance1/2`, sit in the one shortcut
    function take(id, item, x, y) { from = at = item.mapToItem(floor, x, y); menuOf = ""; carried = id.split("/")[0] }
    function carry(item, x, y) { at = item.mapToItem(floor, x, y) }
    function put(there) { const id = carried, x = cellX, y = cellY, moves = there && !!after[id]; carried = ""; if (moves) GameTypes.moveBlock(id, x, y) }
    function escaped() { if (carried) { carried = ""; return true } if (going) { going = ""; return true } if (menuOf) { menuOf = ""; return true } return false }

    // no press goes through to what is behind
    MouseArea { anchors.fill: parent; hoverEnabled: true; onWheel: w => w.accepted = true; onClicked: v.menuOf = "" }
    Rectangle { anchors.fill: parent; anchors.margins: -6; color: OvcpLook.bg; radius: 13 }

    Rectangle {
        width: parent.width; height: 96; radius: 13; color: OvcpLook.panel; border.color: OvcpLook.acc; border.width: 2
        Column {
            x: 20; width: parent.width - choices.width - 50; anchors.verticalCenter: parent.verticalCenter; spacing: 3
            Text { text: qsTr("Edit shortcuts"); color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 23; font.weight: Font.Bold }
            Text { width: parent.width; wrapMode: Text.WordWrap; text: qsTr("Drag to move. S, M and L set the size. Right-click or hold a shortcut for more. No shortcut plays while you edit."); color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 15 }
        }
        Row {
            id: choices
            anchors.right: parent.right; anchors.rightMargin: 18; anchors.verticalCenter: parent.verticalCenter; spacing: 10
            Btn { objectName: "edit-asitcame"; text: qsTr("As it came"); onClicked: GameTypes.asItCame() }
            Btn { objectName: "edit-cancel"; text: qsTr("Cancel"); onClicked: GameTypes.editDone(false) }
            Btn { objectName: "edit-done"; kind: "acc"; text: qsTr("Done"); onClicked: GameTypes.editDone(true) }
        }
    }

    Item {
        id: floor
        readonly property real cw: v.cellW + v.gap
        readonly property int rows: GameTypes.blockRows
        readonly property real ch: (height + v.gap) / rows
        y: v.under; width: parent.width; height: parent.height - y
        function taken(x, y, side) { return v.blocks.some(b => b.x < x + side && x < b.x + b.w && b.y < y + side && y < b.y + b.h) }
        // beside an XS: the free quarters of its cell
        Repeater {
            model: 24 * floor.rows
            Rectangle {
                required property int index
                readonly property real c: index % 12 / 2
                readonly property real r: Math.floor(index / 12) / 2
                visible: !floor.taken(c, r, .5) && floor.taken(Math.floor(c), Math.floor(r), 1)
                x: c * floor.cw; y: r * floor.ch; width: floor.cw / 2 - v.gap; height: floor.ch / 2 - v.gap
                radius: 11; color: "transparent"; border.width: 1.5; border.color: OvcpLook.line; opacity: .6
            }
        }
        // the free cells; the first one adds
        Repeater {
            model: 6 * floor.rows
            Rectangle {
                required property int index
                readonly property int c: index % 6
                readonly property int r: Math.floor(index / 6)
                readonly property bool free: !floor.taken(c, r, 1)
                readonly property bool adds: { if (!free) return false; for (let i = 0; i < index; ++i) if (!floor.taken(i % 6, Math.floor(i / 6), 1)) return false; return true }
                objectName: adds ? "edit-add" : ""
                visible: free
                x: c * floor.cw; y: r * floor.ch; width: v.cellW; height: floor.ch - v.gap
                radius: 13; color: "transparent"; border.width: 1.5; border.color: adds ? OvcpLook.acc : OvcpLook.line; opacity: adds ? 1 : .6
                Column { visible: parent.adds; anchors.centerIn: parent; spacing: 6
                    OvcpIcon { name: "M12 5v14M5 12h14"; size: 30; color: OvcpLook.acc; anchors.horizontalCenter: parent.horizontalCenter }
                    Text { text: qsTr("Add shortcut"); color: OvcpLook.acc; font.family: OvcpLook.font; font.pixelSize: 16; font.weight: Font.DemiBold } }
                Hit { space: false; enabled: parent.adds; onClicked: v.dialog("") }
            }
        }
        Text { objectName: "edit-full"; visible: !GameTypes.blockRoom; z: 9; anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.top; anchors.bottomMargin: -4
               text: qsTr("In-game is full: make a shortcut smaller to add one"); color: OvcpLook.yellow; font.family: OvcpLook.font; font.pixelSize: 13; font.weight: Font.DemiBold }
        Repeater {
            model: Rows { of: v.blocks.length } // by place: a change never rebuilds them, so a drag goes on
            Item {
                id: b
                required property int index
                readonly property var is: v.blocks[index] || ({ id: "", x: 0, y: 0, w: 1, h: 1, size: "S", sizes: {}, actions: [{ kind: "stop", arg: "" }], icon: "", color: "" })
                readonly property bool mini: is.size === "XS"
                readonly property bool cuts: is.actions.some(a => a.kind === "stopnow")
                readonly property bool held: is.id !== "" && v.carried === is.id
                readonly property real dx: held ? v.at.x - v.from.x : 0
                readonly property real dy: held ? v.at.y - v.from.y : 0
                readonly property bool gives: !held && !!v.after[is.id] // it goes where the other comes from
                readonly property rect to: v.after[is.id] || Qt.rect(is.x, is.y, is.w, is.h)
                readonly property rect drawn: gives ? to : Qt.rect(is.x, is.y, is.w, is.h)
                z: held ? 5 : 1
                Rectangle { // where it goes
                    objectName: b.held ? "edit-lands" : ""
                    visible: b.held && v.over
                    x: b.to.x * floor.cw; y: b.to.y * floor.ch; width: b.to.width * floor.cw - v.gap; height: b.to.height * floor.ch - v.gap
                    radius: 13; color: Qt.alpha(OvcpLook.acc, .1); border.color: OvcpLook.acc; border.width: 2
                }
                Rectangle {
                    id: card
                    objectName: "edit-" + b.is.id
                    property string text: v.called(b.is)
                    x: b.drawn.x * floor.cw + b.dx; y: b.drawn.y * floor.ch + b.dy; width: b.is.w * floor.cw - v.gap; height: b.is.h * floor.ch - v.gap
                    // it can be moved: as on a phone's home screen, its edges by 1.5 px whatever its size
                    SequentialAnimation on rotation {
                        id: wiggle
                        readonly property real by: 172 / Math.max(60, b.is.w * floor.cw)
                        running: Util.animate && v.visible && !b.held; loops: Animation.Infinite
                        onStopped: card.rotation = 0
                        NumberAnimation { to: wiggle.by; duration: 110 + b.index % 4 * 12; easing.type: Easing.InOutSine }
                        NumberAnimation { to: -wiggle.by; duration: 110 + b.index % 4 * 12; easing.type: Easing.InOutSine }
                    }
                    radius: 13; opacity: b.held ? .92 : b.gives ? .45 : 1; color: b.is.actions[0].kind === "announce" ? OvcpLook.annBottom : Qt.alpha(OvcpLook.panel, 1)
                    border.width: 1.5; border.color: b.held || v.menuOf === b.is.id || b.is.actions[0].kind === "announce" ? OvcpLook.acc : b.cuts ? OvcpLook.danger : OvcpLook.line
                    OvcpIcon { x: b.mini ? (parent.width - width) / 2 : 13; y: b.mini ? (parent.height - height) / 2 : 13; name: b.is.icon; size: b.mini ? 34 : 24; color: b.mini && !b.is.ownColor ? OvcpLook.text : b.cuts ? OvcpLook.stopnow : OvcpLook.tok(b.is.color) }
                    Text { visible: b.mini; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 5; text: "XS"; color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 10; font.weight: Font.Bold }
                    Column {
                        visible: !b.mini
                        x: 13; width: parent.width - 24; anchors.bottom: parent.bottom; anchors.bottomMargin: 10; spacing: 2
                        Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: v.called(b.is); color: b.cuts ? OvcpLook.stopnow : OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 20; font.weight: Font.Bold }
                        Text { objectName: "edit-" + b.is.id + "-does"; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: b.is.actions.map(v.does).join(" · "); color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 13 }
                    }
                    MouseArea {
                        id: hand
                        readonly property bool drag: b.held
                        anchors.fill: parent; acceptedButtons: Qt.LeftButton | Qt.RightButton; cursorShape: drag ? Qt.ClosedHandCursor : Qt.OpenHandCursor; preventStealing: true
                        onPressed: m => { if (m.button === Qt.RightButton) { v.menuOf = b.is.id; return } v.take(b.is.id, hand, m.x, m.y) }
                        onPositionChanged: m => { if (drag) v.carry(hand, m.x, m.y) }
                        onPressAndHold: m => { if (drag && Math.abs(b.dx) + Math.abs(b.dy) < 8) { v.put(false); v.menuOf = b.is.id } }
                        onCanceled: if (drag) v.put(false)
                        onReleased: if (drag) v.put(true)
                        onDoubleClicked: v.dialog(b.is.id)
                    }
                    SizeChoice { visible: !b.mini; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 8; named: "edit-" + b.is.id; size: b.is.size; can: b.is.sizes; onChosen: z => GameTypes.sizeBlock(b.is.id, z) }
                }
            }
        }

        // the menu of a right click, or of a finger held
        Rectangle {
            id: menu
            objectName: "edit-menu"
            visible: !!v.picked
            z: 20; width: 256; height: lines.height + 12; radius: 11; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
            readonly property var b: v.picked || ({ x: 0, y: 0, w: 1, h: 1, id: "", size: "S", sizes: {}, lane: "" })
            x: Math.max(0, Math.min((b.x + b.w) * floor.cw - 60, floor.width - width)); y: Math.max(-90, Math.min(b.y * floor.ch + 50, floor.height - height))
            MouseArea { anchors.fill: parent }
            component Line: Rectangle {
                id: line
                property string text
                property string icon
                property color ink: OvcpLook.text
                signal clicked()
                width: lines.width; height: 38; radius: 7; color: lm.containsMouse ? OvcpLook.panel : "transparent"
                OvcpIcon { x: 10; anchors.verticalCenter: parent.verticalCenter; name: line.icon; size: 18; color: line.ink }
                Text { x: 38; anchors.verticalCenter: parent.verticalCenter; text: line.text; color: line.ink; font.family: OvcpLook.font; font.pixelSize: 15; font.weight: Font.Medium }
                Hit { id: lm; space: false; onClicked: line.clicked() }
            }
            Column {
                id: lines
                x: 6; y: 6; width: parent.width - 12
                Line { objectName: "edit-menu-edit"; text: qsTr("Edit…"); icon: "M4 20l1-4L16 5l3 3L8 19zM14 7l3 3"; onClicked: { const id = v.menuOf; v.menuOf = ""; v.dialog(id) } }
                Item { width: lines.width; height: 38
                    Text { x: 10; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Size"); color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15; font.weight: Font.Medium }
                    SizeChoice { anchors.right: parent.right; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; named: "edit-menu"; size: menu.b.size; can: menu.b.sizes; onChosen: z => GameTypes.sizeBlock(menu.b.id, z) } }
                Line { objectName: "edit-menu-copy"; text: qsTr("Make a copy"); icon: "M8 8h11v12H8zM5 16V4h11"; onClicked: { GameTypes.copyBlock(v.menuOf); v.menuOf = "" } }
                Line { objectName: "edit-menu-lane"; visible: !!menu.b.lane; height: visible ? 38 : 0; text: qsTr("Show its lane in Set list"); icon: "planning"; onClicked: { v.menuOf = ""; GameTypes.editDone(true); v.go("planning") } }
                Line { objectName: "edit-menu-remove"; text: qsTr("Remove from In-game"); ink: OvcpLook.stopnow; icon: "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13"; onClicked: v.remove(v.menuOf) }
            }
        }
    }

    // asked before it goes
    Item {
        id: ask
        visible: !!v.leaving
        anchors.fill: parent; z: 60
        readonly property string lane: v.leaving ? v.laneName(v.leaving.lane) : ""
        Rectangle { anchors.fill: parent; anchors.margins: -6; color: OvcpLook.bg; opacity: .6 }
        MouseArea { anchors.fill: parent; hoverEnabled: true; onClicked: v.going = ""; onWheel: w => w.accepted = true }
        Rectangle {
            anchors.centerIn: parent; width: 540; height: askCol.height + 40; radius: 12; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
            MouseArea { anchors.fill: parent }
            Column { id: askCol; x: 20; y: 20; width: parent.width - 40; spacing: 14
                Txt { objectName: "edit-ask"; width: parent.width; px: 21; font.weight: Font.Bold; color: Rink.strong
                      text: qsTr("Remove %1 from In-game?").arg(v.leaving ? v.called(v.leaving) : "") }
                Txt { objectName: "edit-ask-note"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 16; color: Rink.ink
                      text: ask.lane ? qsTr("Only the button goes. The lane %1 and its songs stay in the Set list, and automations can still play it.").arg(ask.lane) : qsTr("Only the button goes. Add shortcut puts one there again.") }
                Row { anchors.right: parent.right; spacing: 10
                    Btn { objectName: "edit-ask-no"; text: qsTr("Cancel"); onClicked: v.going = "" }
                    Btn { objectName: "edit-ask-yes"; kind: "red"; text: qsTr("Remove"); onClicked: { GameTypes.removeBlock(v.going); v.going = "" } } } }
        }
    }
}
