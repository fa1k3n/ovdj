import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// A wrestler (#453): a name, a corner, the sting and the theme of the entrance, and the matches. A draft until Save.
Item {
    id: d
    objectName: "person-dialog"
    property string addr // "": a new one
    property bool shown: false
    property bool sure: false // Remove was pressed once
    property var now: ({ name: "", color: "", sting: "", theme: "", matches: [] })
    readonly property var is: (OvcpGame.card.people || []).find(p => p.addr === addr) || null
    readonly property var start: OvcpViews.points[now.theme] || ({})
    signal closed()
    function openNew(match) { addr = ""; begin({ name: "", color: ShowCard.red, sting: "", theme: "", matches: match ? [match] : [] }) }
    function openEdit(of) {
        const p = (OvcpGame.card.people || []).find(x => x.addr === of)
        if (!p) return
        // what plays is not what its next press plays: the plan says that
        const l = OvcpViews.lanes.find(x => x.addr === of), first = l && l.mixes.length ? l.mixes[0].songs : []
        addr = of
        begin({ name: p.name, color: p.color, sting: first.length > 1 ? first[0].clip : "", theme: first.length ? first[first.length - 1].clip : "", matches: p.matches })
    }
    function begin(as) { now = as; sure = false; shown = true; name.text = as.name; name.forceActiveFocus(); if (!addr) name.selectAll() }
    function set(what) { now = Object.assign({}, now, what) }
    function close() { if (!shown) return; pick.close(); shown = false; closed() }
    function save() { if (!name.text.trim()) return false; set({ name: name.text.trim() }); ShowCard.save(addr, now); close(); return true }
    function turn(n) { set({ matches: now.matches.includes(n) ? now.matches.filter(x => x !== n) : now.matches.concat([n]) }) }
    visible: shown
    onIsChanged: if (shown && addr && !is) close() // another screen removed it
    Keys.onEscapePressed: close()
    Timer { interval: 4000; running: d.sure; onTriggered: d.sure = false }

    component Song: Rectangle {
        id: s
        property string clip
        property string empty
        property string note
        property string icon
        property string named
        property bool takes: false
        signal pick()
        signal drop()
        default property alias more: extra.data
        width: parent.width; height: 58; radius: 9; color: "transparent"; border.width: 1; border.color: OvcpLook.line
        OvcpCover { visible: AppSettings.covers && s.clip !== "" && !s.icon; x: 8; anchors.verticalCenter: parent.verticalCenter; side: 42; radius: 7; song: s.clip }
        OvcpIcon { visible: !!s.icon || !s.clip; x: 17; anchors.verticalCenter: parent.verticalCenter; name: s.icon || "music"; size: 22; color: OvcpLook.mute }
        Column {
            x: 62; width: buttons.x - x - 10; anchors.verticalCenter: parent.verticalCenter
            Txt { objectName: s.named; width: parent.width; px: 15; font.weight: Font.DemiBold; color: !s.clip ? Rink.mute : OvcpViews.hasSong(s.clip) ? Rink.strong : Rink.warn; text: !s.clip ? s.empty : (OvcpViews.songsRev, OvcpViews.songTitle(s.clip)) }
            Txt { objectName: s.named + "-note"; visible: text !== ""; width: parent.width; px: 12; color: Rink.mute; text: s.clip ? s.note : "" }
        }
        Row {
            id: buttons
            anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; spacing: 8
            Row { id: extra; spacing: 8 }
            Btn { objectName: s.named + "-off"; visible: s.takes && s.clip !== ""; height: 32; size: 13; text: qsTr("None"); onClicked: s.drop() }
            Btn { objectName: s.named + "-change"; height: 32; size: 13; text: s.clip ? qsTr("Change") : qsTr("Choose a song…"); onClicked: s.pick() }
        }
    }

    Rectangle { anchors.fill: parent; color: OvcpLook.bg; opacity: .6 }
    MouseArea { anchors.fill: parent; hoverEnabled: true; onWheel: w => w.accepted = true }
    Rectangle {
        anchors.centerIn: parent
        width: Math.min(600, parent.width - 40); height: Math.min(parent.height - 8, page.contentHeight + 124); radius: 12; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
        MouseArea { anchors.fill: parent }
        Txt { objectName: "person-title"; x: 20; y: 16; width: parent.width - 40; px: 20; font.weight: Font.Bold; color: Rink.strong; text: d.addr ? d.is ? d.is.name : "" : qsTr("New wrestler") }
        Flickable {
            id: page
            x: 20; y: 50; width: parent.width - 40; height: parent.height - y - 66; contentHeight: all.height; clip: true; boundsBehavior: Flickable.StopAtBounds
            Column {
                id: all
                width: page.width; spacing: 7
                Txt { text: qsTr("Name"); px: 12; color: Rink.mute }
                Field { id: name; objectName: "person-name"; width: parent.width; maximumLength: 60; placeholderText: qsTr("Name"); onAccepted: d.save(); Keys.onEscapePressed: d.close() }
                Txt { text: qsTr("Corner"); px: 12; color: Rink.mute; topPadding: 5 }
                Row { spacing: 6
                    Repeater {
                        model: [{ name: "red", color: ShowCard.red, text: qsTr("Red") }, { name: "blue", color: ShowCard.blue, text: qsTr("Blue") }]
                        Btn { required property var modelData; objectName: "person-" + modelData.name; height: 34; text: modelData.text; mark: "star"; tint: modelData.color; kind: d.now.color === modelData.color ? "acc" : ""; onClicked: d.set({ color: modelData.color }) }
                    }
                }
                Txt { text: qsTr("Sting, before the theme"); px: 12; color: Rink.mute; topPadding: 5 }
                Song { named: "person-sting"; clip: d.now.sting; icon: "burst"; empty: qsTr("None"); takes: true; onPick: pick.ask("sting"); onDrop: d.set({ sting: "" }) }
                Txt { text: qsTr("Theme"); px: 12; color: Rink.mute; topPadding: 5 }
                Song {
                    named: "person-theme"; clip: d.now.theme; empty: qsTr("No song yet"); onPick: pick.ask("theme")
                    note: d.start.in ? qsTr("Starts at %1").arg(Math.floor(d.start.in / 60) + ":" + String(Math.floor(d.start.in % 60)).padStart(2, "0")) : qsTr("Starts at its beginning")
                    Btn { objectName: "person-start"; visible: d.now.theme !== ""; height: 32; size: 13; enabled: name.text.trim() !== ""; text: qsTr("Set the start"); onClicked: { const clip = d.now.theme; if (d.save()) ShowCard.openMedia(clip) } }
                }
                Txt { visible: (OvcpGame.card.matches || []).length > 0; text: qsTr("In"); px: 12; color: Rink.mute; topPadding: 5 }
                Flow { width: parent.width; spacing: 6
                    Repeater {
                        model: OvcpGame.card.matches || []
                        Btn { required property var modelData; objectName: "person-match-" + modelData.n; height: 32; size: 13; text: modelData.name; kind: d.now.matches.includes(modelData.n) ? "acc" : ""; onClicked: d.turn(modelData.n) }
                    }
                }
                Btn { objectName: "person-hear"; visible: d.addr !== "" && !!OvcpGame.headphones.lane; mark: "headphones"; enabled: !!d.is && d.is.clip !== ""; onClicked: OvcpGame.hearPad(d.addr)
                      text: OvcpGame.headphones.from === d.addr ? qsTr("Stop listening") : qsTr("Listen in the headphones") }
            }
        }
        Btn { objectName: "person-remove"; visible: d.addr !== ""; enabled: !d.is || d.is.st !== "playing" /* one that plays for the arena is not taken (#170) */; x: 20; anchors.bottom: parent.bottom; anchors.bottomMargin: 16; kind: d.sure ? "red" : ""; text: d.sure ? qsTr("Click again: remove") : qsTr("Remove from the show")
              onClicked: { if (!d.sure) { d.sure = true; return } ShowCard.removePerson(d.addr); d.close() } }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 20; anchors.bottom: parent.bottom; anchors.bottomMargin: 16; spacing: 10
            Btn { objectName: "person-cancel"; text: qsTr("Cancel"); onClicked: d.close() }
            Btn { objectName: "person-save"; kind: "acc"; text: d.addr ? qsTr("Save") : qsTr("Add"); enabled: name.text.trim() !== "" && Ovcp.connected; onClicked: d.save() }
        }
    }

    Popup {
        id: pick
        property string what
        function ask(w) { what = w; open() }
        parent: Overlay.overlay
        anchors.centerIn: parent
        width: parent ? Math.min(620, parent.width - 80) : 620; height: parent ? Math.min(620, parent.height - 80) : 620
        padding: 18; modal: true; focus: true
        background: Rectangle { radius: 12; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line }
        contentItem: Item {
            Txt { objectName: "person-song-title"; width: parent.width - cancel.width - 10; height: 34; px: 18; font.weight: Font.Bold; color: Rink.strong; text: pick.what === "sting" ? qsTr("Sting, before the theme") : qsTr("Theme") }
            Btn { id: cancel; objectName: "person-song-cancel"; anchors.right: parent.right; height: 34; size: 13; text: qsTr("Cancel"); onClicked: pick.close() }
            Loader {
                anchors.fill: parent; anchors.topMargin: 46; active: pick.visible
                sourceComponent: Component {
                    SongList {
                        name: "person-song"
                        hand: MouseArea { cursorShape: Qt.PointingHandCursor; onClicked: { d.set(pick.what === "sting" ? { sting: parent.song.clip } : { theme: parent.song.clip }); pick.close() } }
                    }
                }
            }
        }
    }
}
