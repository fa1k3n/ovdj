import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// The Set list's third view (#453): the card of a show. Wrestlers are dragged into a match and out of it, and a match is dragged to
// another place; all of that is also in the menu at a match and in a wrestler's own dialog.
Item {
    id: v
    objectName: "card-view"
    property bool here: false
    readonly property var card: OvcpGame.card
    readonly property var matches: card.matches || []
    readonly property var people: card.people || []
    onHereChanged: if (!here) { letGo(); naming = 0; menu.close(); person.close() }
    function escaped() { if (held) letGo(); else if (person.shown) person.close(); else if (naming) naming = 0; else return false; return true }
    property alias dialog: person

    // ---- what the hand holds: {addr, name, from (the match it was taken from, 0: the list)} or {match: n}
    property var held: null
    property point hand
    // where it would land: a match's number, one past the last for a new one, -1 out of its match, 0 nowhere
    property int target: 0
    function letGo() { held = null; target = 0 }
    function aim(p) {
        hand = p
        target = 0
        if (!held) return
        const q = rows.mapFromItem(v, p.x, p.y), inside = q.x >= 0 && q.x <= rows.width && q.y >= 0 && q.y <= rows.height
        if (!inside) { if (held.from && q.x > rows.width) target = -1; return }
        for (let i = 0; i < list.count; ++i) {
            const r = list.itemAt(i), at = r.mapFromItem(v, p.x, p.y)
            if (at.y >= -5 && at.y < r.height + 5) { target = i + 1; return }
        }
        target = held.match ? matches.length : matches.length + 1
    }
    function drop() {
        const h = held, t = target
        letGo()
        if (!h || !t) return
        if (h.match) return ShowCard.moveMatch(h.match, t)
        if (t < 0) return ShowCard.takeOut(h.addr, h.from)
        if (t === h.from) return
        if (h.from && t <= matches.length) return ShowCard.trade(h.addr, h.from, t)
        ShowCard.put(h.addr, t)
    }
    Timer { interval: 16; repeat: true; running: !!v.held
        onTriggered: { const y = rows.mapFromItem(v, v.hand.x, v.hand.y).y, by = y < 50 ? -8 : y > rows.height - 50 ? 8 : 0
                       if (by) { rows.contentY = Math.max(0, Math.min(Math.max(0, rows.contentHeight - rows.height), rows.contentY + by)); v.aim(v.hand) } } }
    component Grab: Grip {
        property var what: null
        onLifted: { v.held = what; v.forceActiveFocus() }
        onCarried: (x, y) => { if (v.held) v.aim(mapToItem(v, x, y)) }
        onDropped: (x, y) => { if (v.held) { v.aim(mapToItem(v, x, y)); v.drop() } }
        onLost: v.letGo()
    }
    Keys.onEscapePressed: e => { e.accepted = escaped() }

    property int naming: 0
    function rename(n) { naming = n }

    // a wrestler: a cover, the name, the theme
    component Who: Rectangle {
        id: w
        required property var modelData
        property string note
        property real room: 0
        height: 54; radius: 9; clip: true
        color: OvcpLook.panel2; border.width: 1; border.color: OvcpLook.line
        opacity: v.held && v.held.addr === modelData.addr ? .4 : 1
        Rectangle { width: 4; height: parent.height; radius: 2; color: OvcpLook.tok(w.modelData.color) }
        OvcpIcon { visible: pic.visible && !w.modelData.clip; x: 21; anchors.verticalCenter: parent.verticalCenter; name: "music"; size: 20; color: OvcpLook.mute }
        OvcpCover { id: pic; visible: AppSettings.covers; x: 12; anchors.verticalCenter: parent.verticalCenter; side: 38; radius: 7; song: w.modelData.clip }
        Column {
            anchors.left: parent.left; anchors.leftMargin: pic.visible ? 60 : 14; anchors.right: parent.right; anchors.rightMargin: w.room + 8; anchors.verticalCenter: parent.verticalCenter
            Txt { width: parent.width; px: 15; font.weight: Font.DemiBold; color: Rink.strong; text: w.modelData.name }
            Txt { width: parent.width; px: 12; color: w.modelData.gone ? Rink.warn : Rink.mute; text: w.modelData.gone ? qsTr("missing") : w.modelData.title }
        }
    }

    Rectangle {
        id: left
        width: parent.width - right.width - 16; height: parent.height
        radius: 12; color: OvcpLook.panel; border.width: 1; border.color: OvcpLook.line
        Txt { objectName: "card-count"; x: 18; y: 14; height: 34; px: 18; font.weight: Font.DemiBold; color: Rink.strong; text: v.matches.length === 1 ? qsTr("The card · 1 match") : qsTr("The card · %1 matches").arg(v.matches.length) }
        Btn { objectName: "card-add"; anchors.right: parent.right; anchors.rightMargin: 16; y: 14; height: 34; text: "+ " + qsTr("Add a match"); onClicked: { ShowCard.addMatch(); Qt.callLater(() => rows.contentY = Math.max(0, rows.contentHeight - rows.height)) } }
        Flickable {
            id: rows
            x: 16; y: 58; width: parent.width - 32; height: parent.height - y - 12
            contentHeight: col.height; clip: true; boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: rows.contentHeight > rows.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
            Column {
                id: col
                width: parent.width - (rows.contentHeight > rows.height ? 12 : 0); spacing: 10
                Repeater {
                    id: list
                    model: Rows { of: v.matches.length } // by place: a change never rebuilds them, so a drag goes on
                    Rectangle {
                        id: m
                        required property int index
                        readonly property var is: v.matches[index] || ({ n: 0, name: "", own: "", people: [], now: false, done: false })
                        readonly property bool aimed: v.target === index + 1 && !!v.held && v.held.match !== index + 1 && v.held.from !== index + 1
                        objectName: "card-match-" + (index + 1)
                        property string text: is.name
                        width: col.width; height: Math.max(78, chips.height + 22); radius: 10
                        color: aimed ? Qt.alpha(OvcpLook.acc, .12) : "transparent"; opacity: v.held && v.held.match === index + 1 ? .4 : 1
                        border.width: aimed ? 2 : 1; border.color: aimed ? OvcpLook.acc : is.now ? OvcpLook.home : OvcpLook.line
                        function menuAt(p) { menu.openAt(index + 1, mapToItem(v, p.x, p.y)) }
                        TapHandler { acceptedButtons: Qt.RightButton; onTapped: e => m.menuAt(e.position) }
                        Item {
                            width: 178; height: parent.height
                            OvcpIcon { x: 14; anchors.verticalCenter: parent.verticalCenter; name: "M9 5v.01M15 5v.01M9 12v.01M15 12v.01M9 19v.01M15 19v.01"; size: 18; stroke: 2.6; color: OvcpLook.mute }
                            Txt { x: 42; width: 30; height: parent.height; px: 24; font.weight: Font.Bold; color: Rink.strong; text: m.index + 1; horizontalAlignment: Text.AlignHCenter }
                            Column {
                                visible: v.naming !== m.index + 1
                                x: 84; width: parent.width - x; anchors.verticalCenter: parent.verticalCenter; spacing: 2
                                Txt { objectName: m.objectName + "-state"; visible: text !== ""; px: 11; font.weight: Font.Bold; font.letterSpacing: 1; color: m.is.now ? OvcpLook.home : Rink.mute; text: (m.is.now ? qsTr("Now") : m.is.done ? qsTr("Done") : "").toUpperCase() }
                                Txt { objectName: m.objectName + "-name"; width: parent.width; px: 15; font.weight: Font.DemiBold; color: Rink.strong; wrapMode: Text.Wrap; maximumLineCount: 2; text: m.is.name }
                            }
                            Grab { anchors.fill: parent; objectName: m.objectName + "-grip"; movable: v.matches.length > 1; what: ({ match: m.index + 1, name: m.is.name }); onDoubleClicked: v.rename(m.index + 1) }
                        }
                        Field {
                            objectName: m.objectName + "-field"
                            visible: v.naming === m.index + 1
                            x: 78; z: 3; width: 210; height: 36; anchors.verticalCenter: parent.verticalCenter; maximumLength: 60; placeholderText: qsTr("Match %1").arg(m.index + 1)
                            onVisibleChanged: if (visible) { text = m.is.own; forceActiveFocus(); selectAll() }
                            // called later too, when the row or the page may be gone (#551)
                            function done() { if (typeof v !== "undefined" && v && v.naming === m.index + 1) { v.naming = 0; ShowCard.nameMatch(m.index + 1, text) } }
                            onAccepted: done()
                            onActiveFocusChanged: if (!activeFocus && visible) Qt.callLater(done) // a click elsewhere keeps what is written
                            Keys.onEscapePressed: v.naming = 0
                        }
                        Flow {
                            id: chips
                            x: 184; width: dots.x - x - 10; anchors.verticalCenter: parent.verticalCenter; spacing: 8
                            Repeater {
                                model: m.is.people
                                Who {
                                    objectName: m.objectName + "-" + modelData.addr
                                    property string text: modelData.name
                                    width: Math.max(150, (chips.width - 8) / 2)
                                    Grab { anchors.fill: parent; what: ({ addr: parent.modelData.addr, name: parent.modelData.name, from: m.index + 1 }); onTapped: person.openEdit(parent.modelData.addr) }
                                }
                            }
                            Txt { objectName: m.objectName + "-empty"; visible: !m.is.people.length; height: 40; px: 14; color: Rink.mute; text: qsTr("Drag wrestlers here") }
                        }
                        Rectangle {
                            id: dots
                            objectName: m.objectName + "-more"
                            anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                            width: 40; height: 38; radius: 8; color: more.containsMouse ? OvcpLook.line : OvcpLook.panel2; border.width: 1; border.color: OvcpLook.line
                            Txt { anchors.centerIn: parent; text: "···"; font.weight: Font.Bold; color: Rink.strong }
                            Hit { id: more; onClicked: menu.openAt(m.index + 1, dots.mapToItem(v, 0, dots.height + 4)) }
                        }
                    }
                }
                // one more
                Rectangle {
                    id: fresh
                    objectName: "card-new"
                    readonly property bool aimed: v.target === v.matches.length + 1 && !!v.held && !v.held.match
                    width: col.width; height: 78; radius: 10; color: aimed ? Qt.alpha(OvcpLook.acc, .12) : "transparent"; border.width: aimed ? 2 : 1; border.color: aimed ? OvcpLook.acc : OvcpLook.line
                    Txt { anchors.centerIn: parent; px: 15; font.weight: Font.DemiBold; color: OvcpLook.acc; text: "+  " + qsTr("Drag wrestlers here for a new match") }
                    Hit { onClicked: ShowCard.addMatch() }
                }
                Txt { width: col.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute; text: qsTr("Drag a match to move it. In-game shows the match marked Now, and the one after it.") }
            }
        }
    }

    Rectangle {
        id: right
        anchors.right: parent.right; width: Math.max(300, Math.min(390, parent.width * .32)); height: parent.height
        radius: 12; color: v.target === -1 ? Qt.alpha(OvcpLook.acc, .12) : OvcpLook.panel; border.width: v.target === -1 ? 2 : 1; border.color: v.target === -1 ? OvcpLook.acc : OvcpLook.line
        Txt { objectName: "card-people"; x: 18; y: 14; height: 34; px: 18; font.weight: Font.DemiBold; color: Rink.strong; text: qsTr("Wrestlers · %1").arg(v.people.length) }
        Btn { objectName: "card-add-person"; anchors.right: parent.right; anchors.rightMargin: 16; y: 14; height: 34; text: "+ " + qsTr("Add"); onClicked: person.openNew(0) }
        ListView {
            id: all
            x: 16; y: 58; width: parent.width - 32; height: parent.height - y - 12; clip: true; spacing: 8; boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: all.contentHeight > all.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
            model: Rows { of: v.people.length }
            delegate: Item {
                id: row
                required property int index
                readonly property var is: v.people[index] || ({ addr: "", name: "", clip: "", title: "", color: "", gone: false, match: "" })
                width: all.width - (all.contentHeight > all.height ? 12 : 0); height: 54
                Who {
                    objectName: "card-person-" + row.is.addr
                    property string text: row.is.name
                    modelData: row.is; anchors.fill: parent; room: edit.width + 82
                    Txt { objectName: "card-person-" + row.is.addr + "-match"; anchors.right: edit.left; anchors.rightMargin: 4; height: parent.height; width: 74; horizontalAlignment: Text.AlignRight; px: 12; color: Rink.mute; text: row.is.match || qsTr("In no match") }
                    Grab { anchors.fill: parent; what: ({ addr: row.is.addr, name: row.is.name, from: 0 }); onTapped: person.openEdit(row.is.addr) }
                    Item { id: edit; anchors.right: parent.right; width: 38; height: parent.height
                        OvcpIcon { anchors.centerIn: parent; name: "pencil"; size: 18; color: OvcpLook.text }
                        Hit { objectName: "card-person-" + row.is.addr + "-edit"; onClicked: person.openEdit(row.is.addr) } }
                }
            }
        }
    }

    // what the hand holds
    Rectangle {
        objectName: "card-held"
        visible: !!v.held
        x: v.hand.x + 8; y: v.hand.y + 10; z: 100; width: ghost.implicitWidth + 28; height: 40; radius: 10; color: OvcpLook.bg; opacity: .94; border.width: 2; border.color: OvcpLook.acc
        Txt { id: ghost; x: 14; height: parent.height; px: 14; font.weight: Font.DemiBold; color: Rink.strong; text: v.held ? v.held.name : "" }
    }

    Popup {
        id: menu
        property int n: 0
        property bool sure: false
        readonly property var is: v.matches[n - 1] || null
        function openAt(of, p) { n = of; sure = false; x = Math.max(0, Math.min(p.x, v.width - width - 4)); y = Math.max(0, Math.min(p.y, v.height - implicitHeight - 4)); open() }
        onIsChanged: if (!is) close()
        width: 230; padding: 6; focus: true
        background: Rectangle { radius: 10; color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line }
        component Choice: Rectangle {
            id: choice
            property string text
            property bool stays: false
            signal chosen()
            width: parent.width; height: 38; radius: 7; opacity: enabled ? 1 : .45
            color: over.containsMouse && enabled ? Rink.mix(Rink.acc, Rink.panel, .3) : "transparent"
            Txt { x: 10; width: parent.width - 16; height: parent.height; text: choice.text; px: 14; color: Rink.strong }
            Hit { id: over; onClicked: { if (!choice.stays) menu.close(); choice.chosen() } }
        }
        contentItem: Column {
            Choice { objectName: "card-menu-now"; enabled: !!menu.is && !menu.is.now; text: qsTr("This is the match now"); onChosen: OvcpGame.goMatch(menu.n) }
            Choice { objectName: "card-menu-add"; text: qsTr("Add a new wrestler…"); onChosen: person.openNew(menu.n) }
            Choice { objectName: "card-menu-rename"; text: qsTr("Rename"); onChosen: v.rename(menu.n) }
            Choice { objectName: "card-menu-up"; enabled: menu.n > 1; text: qsTr("Move up"); onChosen: ShowCard.moveMatch(menu.n, menu.n - 1) }
            Choice { objectName: "card-menu-down"; enabled: menu.n < v.matches.length; text: qsTr("Move down"); onChosen: ShowCard.moveMatch(menu.n, menu.n + 1) }
            // it cannot be undone: asked once more, as everywhere
            Choice { objectName: "card-menu-remove"; stays: true; text: menu.sure ? qsTr("Click again: remove") : qsTr("Remove the match"); onChosen: { if (!menu.sure) { menu.sure = true; return } menu.close(); ShowCard.removeMatch(menu.n) } }
        }
    }

    CardPerson { id: person; anchors.fill: parent; z: 200; onClosed: v.forceActiveFocus() }
}
