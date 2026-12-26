import QtQuick
import QtQuick.Dialogs
import Ovdj.Core

// A MIDI controller's own settings (#273), in Setup › Controllers (#435): what its two decks play, and what each of its buttons,
// faders and knobs does: press Set, then the control. `dev`: what drives it (Controller).
Column {
    id: c
    property var dev
    readonly property var rows: dev.rows
    spacing: 14

    component Hint: Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute }
    component Deck: Column {
        id: d
        property string which
        property string has
        width: parent.width; spacing: 6
        Txt { text: d.which === "a" ? qsTr("Deck A") : qsTr("Deck B"); px: 14; font.weight: Font.DemiBold; color: Rink.strong }
        Flow {
            width: parent.width; spacing: 6
            Btn { objectName: "ctl-deck-" + d.which + "-none"; height: 32; size: 13; text: qsTr("Nothing"); kind: d.has ? "" : "acc"; onClicked: c.dev.setDeck(d.which, "") }
            Repeater {
                model: c.dev.lanes.length
                Btn { required property int index
                      readonly property string lane: c.dev.lanes[index] || ""
                      objectName: "ctl-deck-" + d.which + "-" + index; height: 32; size: 13; text: lane; kind: d.has === lane ? "acc" : ""; onClicked: c.dev.setDeck(d.which, lane) }
            }
        }
        Txt { objectName: "ctl-deck-" + d.which + "-gone"; visible: d.has !== "" && Ovcp.connected && !c.dev.lanes.includes(d.has); px: 13; color: Rink.warn; text: qsTr("There is no shortcut %1 now").arg(d.has) }
    }

    Panel {
        width: parent.width; height: deckCol.height + 60
        title: qsTr("What the decks play")
        Column {
            id: deckCol
            width: parent.width; spacing: 12
            Deck { which: "a"; has: c.dev.deckA }
            Deck { which: "b"; has: c.dev.deckB }
        }
    }
    Panel {
        width: parent.width; height: does.height + 60
        title: qsTr("What each control does")
        FileDialog { id: loadDlg; title: qsTr("Load a layout"); nameFilters: [qsTr("Layouts (*.json)")]; onAccepted: c.dev.load(selectedFile) }
        FileDialog { id: saveDlg; title: qsTr("Save the layout"); fileMode: FileDialog.SaveFile; defaultSuffix: "json"; nameFilters: [qsTr("Layouts (*.json)")]; onAccepted: c.dev.save(selectedFile) }
        Column {
            id: does
            width: parent.width; spacing: 6
            Row {
                spacing: 8
                Btn { objectName: "ctl-load"; height: 34; text: qsTr("Load a layout…"); onClicked: loadDlg.open() }
                Btn { objectName: "ctl-save"; height: 34; text: qsTr("Save the layout…"); onClicked: { saveDlg.selectedFile = Util.fileUrl(GameTypes.folder + "/controller.json"); saveDlg.open() } }
            }
            Row {
                visible: c.dev.ready; spacing: 8
                Btn { objectName: "ctl-ready"; height: 34; kind: "acc"; text: qsTr("Use the ready layout"); onClicked: c.dev.useReady() }
                Txt { anchors.verticalCenter: parent.verticalCenter; px: 13; color: Rink.mute; text: qsTr("Faders 1 to 7 and their M buttons: the buses. Fader 8: the master.") }
            }
            Hint { text: qsTr("Press Set, then press or move the control. A fader takes hold when it passes the level that is set, so that nothing jumps.") }
            Hint { text: qsTr("Has the fader a motor, or the knob a ring of lights? Press Follows, and it goes where the level goes.") }
            Repeater {
                // by number: a row stays where it is while its light and level change under a finger
                model: c.rows.length
                Column {
                    id: one
                    required property int index
                    readonly property var r: c.rows[index] || ({fn: "", group: "", name: "", kind: "", control: "", on: false, level: 0, held: false, follows: false})
                    readonly property bool waits: r.fn !== "" && c.dev.learning === r.fn
                    readonly property string named: "ctl-" + r.fn
                    width: does.width; spacing: 6
                    Txt { visible: one.index === 0 || (c.rows[one.index - 1] || {}).group !== one.r.group; topPadding: 8; px: 13; font.weight: Font.DemiBold; color: Rink.mute; text: one.r.group }
                    Rectangle {
                        objectName: one.named
                        property string text: one.r.name + " · " + says.text
                        width: parent.width; height: 42; radius: Rink.radius; color: Rink.panel2
                        border.width: one.waits ? 2 : 1; border.color: one.waits ? Rink.warn : Rink.line
                        Txt { id: what; x: 12; width: Math.min(230, parent.width * .32); anchors.verticalCenter: parent.verticalCenter; px: 14; font.weight: Font.DemiBold; color: Rink.strong; text: one.r.name }
                        Txt { id: says; objectName: one.named + "-control"; anchors.left: what.right; anchors.right: shows.left; anchors.margins: 10; anchors.verticalCenter: parent.verticalCenter; px: 13
                              color: one.waits ? Rink.warn : one.r.control ? Rink.ink : Rink.mute
                              text: one.waits ? (one.r.kind === "level" ? qsTr("Move a fader or knob…") : one.r.kind === "turn" ? qsTr("Turn the knob…") : qsTr("Press a button…")) : one.r.control || qsTr("Not set") }
                        Item {
                            id: shows
                            anchors.right: goes.visible ? goes.left : set.left; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                            width: one.r.kind === "level" ? 110 : 12; height: 12; visible: one.r.control !== "" && !one.waits
                            Rectangle { visible: one.r.kind === "button" && !one.r.fn.endsWith(".load"); objectName: one.named + "-light"; property bool lit: one.r.on; width: 12; height: 12; radius: 6; color: lit ? Rink.ok : Rink.line }
                            Rectangle { visible: one.r.kind === "level"; y: 3; width: parent.width; height: 6; radius: 3; color: Rink.line
                                        Rectangle { width: parent.width * one.r.level; height: 6; radius: 3; color: one.r.held ? Rink.acc : Rink.mute } }
                        }
                        Btn { id: goes; objectName: one.named + "-follows"; visible: shows.visible && one.r.kind === "level"; anchors.right: set.left; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter
                              height: 30; size: 13; text: qsTr("Follows"); kind: one.r.follows ? "acc" : ""; onClicked: c.dev.setFollows(one.r.fn, !one.r.follows) }
                        Btn { id: set; objectName: one.named + "-set"; anchors.right: off.left; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; height: 30; size: 13; enabled: c.dev.enabled
                              text: one.waits ? qsTr("Cancel") : one.r.control ? qsTr("Change") : qsTr("Set"); onClicked: c.dev.learn(one.waits ? "" : one.r.fn) }
                        Btn { id: off; objectName: one.named + "-clear"; anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; height: 30; size: 13
                              text: "×"; enabled: one.r.control !== "" || one.r.fn.startsWith("pad:"); onClicked: c.dev.clear(one.r.fn) }
                    }
                }
            }
            Txt { topPadding: 8; px: 13; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("Add a shortcut") }
            Flow {
                width: parent.width; spacing: 6
                Repeater {
                    model: c.dev.lanes.length
                    Btn { required property int index
                          readonly property string lane: c.dev.lanes[index] || ""
                          objectName: "ctl-add-" + index; visible: !c.rows.some(r => r.fn === "pad:" + lane); height: 30; size: 13; enabled: c.dev.enabled; text: "+ " + lane; onClicked: c.dev.learn("pad:" + lane) }
                }
            }
        }
    }
}
