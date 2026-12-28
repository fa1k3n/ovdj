import QtQuick
import Ovdj.Core

// A lane's setup (#313), over the page: for a new lane, or for one that is there. What is chosen is a draft: the server has
// it when it is saved, and Esc or Cancel leaves everything as it was, a new lane too. How its songs play (by itself, random,
// over again, carry on) is set by the switches under its name in the Set list, and its songs are added there.
Item {
    id: d
    objectName: "lane-dialog"
    property string addr // "": a new lane
    property int ch: 0   // in this channel
    property bool shown: false
    property var was: ({})
    property var now: ({ name: "", color: "", icon: "", mix: 0, beats: 0, cut: false, resume: false, then: {}, "with": [] })
    readonly property var lane: OvcpViews.lanes.find(l => l.addr === addr) || null
    readonly property color tint: now.color ? Rink.lane(now.color) : Rink.acc
    readonly property var colors: ["#cb4b16", "#d9822b", "#b58900", "#859900", "#2aa198", "#268bd2", "#6c71c4", "#d33682", "#839496"]
    readonly property var icons: ["net", "puck", "whistle", "bolt", "burst", "flag", "clock", "pause", "loop", "music", "crowd", "mic", "horn", "drum", "bell", "trophy", "swap", "star"]
    signal closed()

    function openNew(channel, called) {
        addr = ""; ch = channel
        start({ name: called, color: "", icon: "", mix: 0, beats: 0, cut: false, resume: false, then: {}, "with": [] })
    }
    function openEdit(of) {
        const l = OvcpViews.lanes.find(x => x.addr === of)
        if (!l) return
        addr = of
        start({ name: l.name, color: l.color, icon: l.icon, mix: l.mix, beats: l.beats, cut: l.shape === "cut", resume: l.resume, then: l.then.to ? l.then : {}, "with": l.with })
    }
    function start(as) {
        was = as; now = as; shown = true
        name.text = as.name
        page.contentY = 0
        name.forceActiveFocus(); name.selectAll()
    }
    function set(what) { now = Object.assign({}, now, what) }
    function close() { if (!shown) return; shown = false; closed() }
    function save() {
        const called = name.text.trim()
        if (!called) return
        set({ name: called })
        if (addr) GameTypes.setLane(addr, was, now)
        else GameTypes.addLane(ch, now)
        close()
    }
    visible: shown
    onLaneChanged: if (shown && addr && !lane) close() // another screen removed it
    Connections { target: GameTypes; function onMoved(from, to) { if (d.addr === from) d.addr = to } }
    Keys.onEscapePressed: close()

    Rectangle { anchors.fill: parent; color: OvcpLook.bg; opacity: .6 }
    MouseArea { anchors.fill: parent; hoverEnabled: true; onWheel: w => w.accepted = true }
    Rectangle {
        id: box
        anchors.centerIn: parent
        width: Math.min(640, parent.width - 40); height: Math.min(parent.height - 20, page.contentHeight + 146); radius: 12
        color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
        MouseArea { anchors.fill: parent }
        Txt { objectName: "lane-title"; x: 24; y: 20; px: 19; font.weight: Font.Bold; color: Rink.strong; text: d.addr ? qsTr("Edit lane") : qsTr("New lane") }
        Flickable {
            id: page
            x: 24; y: 58; width: parent.width - 48; height: parent.height - y - 76
            contentHeight: all.height; clip: true; boundsBehavior: Flickable.StopAtBounds
            Column {
                id: all
                width: page.width; spacing: 12
                Row { width: parent.width; spacing: 12
                    Rectangle { width: 40; height: 40; radius: 8; color: Rink.mix(d.tint, Rink.panel, .25)
                        OvcpIcon { anchors.centerIn: parent; name: d.now.icon || "music"; size: 26; color: d.tint } }
                    Field { id: name; objectName: "lane-name"; width: parent.width - 52; maximumLength: 60; placeholderText: qsTr("Name"); onAccepted: d.save(); Keys.onEscapePressed: d.close() } }
                Txt { text: qsTr("Colour"); px: 12; color: Rink.mute }
                Flow { width: parent.width; spacing: 9
                    Repeater { model: d.colors
                        Rectangle { required property string modelData
                            objectName: "lane-color-" + modelData.slice(1)
                            width: 28; height: 28; radius: 14; color: modelData
                            border.width: d.now.color === modelData ? 3 : 0; border.color: Rink.strong
                            Hit { onClicked: d.set({ color: parent.modelData }) } } } }
                Txt { text: qsTr("Icon"); px: 12; color: Rink.mute }
                Flow { width: parent.width; spacing: 6
                    Repeater { model: d.icons
                        Rectangle { required property string modelData
                            readonly property bool on: d.now.icon === modelData
                            objectName: "lane-icon-" + modelData
                            width: 34; height: 34; radius: 7; color: on ? Rink.mix(d.tint, Rink.panel, .35) : Rink.panel2
                            OvcpIcon { anchors.centerIn: parent; name: parent.modelData; size: 20; color: parent.on ? Rink.strong : Rink.ink }
                            Hit { onClicked: d.set({ icon: parent.modelData }) } } } }
                Rectangle { width: parent.width; height: 1; color: OvcpLook.line }
                HandOverSetup { id: goes; width: parent.width; addr: d.addr; named: "lane"; draft: d.now; onEdited: what => d.set(what) }
                // one that goes over to another does that at the end of its song
                Txt { visible: !goes.then; text: qsTr("Fade to its next song"); px: 12; color: Rink.mute }
                Row { visible: !goes.then; spacing: 6
                    Repeater { model: [0, 1000, 2000, 4000]
                        Btn { required property int modelData
                              objectName: "lane-mix-" + modelData; height: 30; size: 13; text: modelData ? qsTr("%1 s").arg(modelData / 1000) : qsTr("None")
                              kind: !d.now.beats && d.now.mix === modelData ? "acc" : ""; onClicked: d.set({ mix: modelData, beats: 0 }) } }
                    // two that do not fit cross over as they did before it was chosen
                    Btn { objectName: "lane-mix-beat"; height: 30; size: 13; text: qsTr("On the beat"); kind: d.now.beats ? "acc" : ""
                          onClicked: if (!d.now.beats) d.set({ beats: 8, mix: d.now.mix || 2000 }) } }
                Row { visible: !goes.then && d.now.beats > 0; spacing: 6
                    Repeater { model: [4, 8, 16, 32]
                        Btn { required property int modelData
                              objectName: "lane-beats-" + modelData; height: 30; size: 13; text: qsTr("%1 beats").arg(modelData)
                              kind: d.now.beats === modelData ? "acc" : ""; onClicked: d.set({ beats: modelData }) } } }
                Txt { objectName: "lane-beat-says"; visible: !goes.then && d.now.beats > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12
                      readonly property string meets: d.lane && d.lane.beats === d.now.beats ? d.lane.meets : "" // as the server has it
                      color: meets && meets !== "ON" ? Rink.warn : Rink.mute
                      text: (meets ? qsTr("The songs that are next: %1. ").arg(d.lane.meetsHow) : "") + qsTr("Songs that do not fit each other crossfade over %1 s.").arg(d.now.mix / 1000) }
                // the shape of that fade (#91), or of the crossfade of a hand-over
                Row { visible: goes.then ? !goes.then.beat && goes.then.n > 0 : d.now.mix > 0 && !d.now.beats; spacing: 6
                    Btn { objectName: "lane-fade-smooth"; height: 30; size: 13; text: qsTr("Smooth"); kind: d.now.cut ? "" : "acc"; onClicked: d.set({ cut: false }) }
                    Btn { objectName: "lane-fade-cut"; height: 30; size: 13; text: qsTr("Next at full at once"); kind: d.now.cut ? "acc" : ""; onClicked: d.set({ cut: true }) } }
                Txt { visible: !goes.then; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("Used when the lane plays on by itself: a switch under its name in the Set list.") }
                Toggle { objectName: "lane-resume"; on: d.now.resume; text: qsTr("Come back after another shortcut has played"); onToggled: d.set({ resume: !d.now.resume }) }
            }
        }
        Rectangle { x: 1; width: parent.width - 2; height: 1; y: parent.height - 72; color: OvcpLook.line; visible: page.contentHeight > page.height }
        Row {
            anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 20; spacing: 10
            Btn { objectName: "lane-cancel"; text: qsTr("Cancel"); onClicked: d.close() }
            Btn { objectName: "lane-save"; kind: "acc"; text: d.addr ? qsTr("Save") : qsTr("Add lane"); enabled: name.text.trim() !== "" && Ovcp.connected; onClicked: d.save() }
        }
    }
}
