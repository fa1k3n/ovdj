import QtQuick
import QtQuick.Dialogs
import Puckspin.Core

// Setup › Controller (#273): a DJ controller over MIDI. Whether it is used, what its two decks play, and what each of its
// buttons, faders and knobs does: press Set, then the control.
Column {
    id: c
    /// On show: leaving the page stops waiting for a control.
    property bool open
    readonly property var rows: Controller.rows
    spacing: 14
    onOpenChanged: if (!open) Controller.learn("")

    component Hint: Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute }
    component Deck: Column {
        id: d
        property string which
        property string has
        width: parent.width; spacing: 6
        Txt { text: d.which === "a" ? qsTr("Deck A") : qsTr("Deck B"); px: 14; font.weight: Font.DemiBold; color: Rink.strong }
        Flow {
            width: parent.width; spacing: 6
            Btn { objectName: "ctl-deck-" + d.which + "-none"; height: 32; size: 13; text: qsTr("Nothing"); kind: d.has ? "" : "acc"; onClicked: Controller.setDeck(d.which, "") }
            Repeater {
                model: Controller.lanes.length
                Btn { required property int index
                      readonly property string lane: Controller.lanes[index] || ""
                      objectName: "ctl-deck-" + d.which + "-" + index; height: 32; size: 13; text: lane; kind: d.has === lane ? "acc" : ""; onClicked: Controller.setDeck(d.which, lane) }
            }
        }
        Txt { objectName: "ctl-deck-" + d.which + "-gone"; visible: d.has !== "" && Rcp.connected && !Controller.lanes.includes(d.has); px: 13; color: Rink.warn; text: qsTr("There is no shortcut %1 now").arg(d.has) }
    }

    Panel {
        width: parent.width; height: useCol.height + 60
        title: qsTr("DJ controller")
        Column {
            id: useCol
            width: parent.width; spacing: 10
            Toggle { objectName: "toggle-controller"; on: AppSettings.controller; text: qsTr("Use a DJ controller on this computer"); onToggled: AppSettings.controller = !AppSettings.controller }
            Txt { objectName: "ctl-status"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13
                  color: !AppSettings.controller ? Rink.mute : Controller.plugged ? Rink.ok : Rink.warn
                  text: !AppSettings.controller ? qsTr("Off") : Controller.plugged ? qsTr("%1 is connected").arg(Controller.device) : Controller.error || qsTr("No controller found. Check that its cable is in, and that no other DJ program uses it.") }
            Row {
                spacing: 8; visible: AppSettings.controller
                Btn { objectName: "ctl-load"; height: 34; text: qsTr("Load a layout…"); onClicked: loadDlg.open() }
                Btn { objectName: "ctl-save"; height: 34; text: qsTr("Save the layout…"); onClicked: { saveDlg.selectedFile = Util.fileUrl(GameTypes.folder + "/controller.json"); saveDlg.open() } }
            }
        }
        FileDialog { id: loadDlg; title: qsTr("Load a layout"); nameFilters: [qsTr("Layouts (*.json)")]; onAccepted: Controller.load(selectedFile) }
        FileDialog { id: saveDlg; title: qsTr("Save the layout"); fileMode: FileDialog.SaveFile; defaultSuffix: "json"; nameFilters: [qsTr("Layouts (*.json)")]; onAccepted: Controller.save(selectedFile) }
    }
    Panel {
        visible: AppSettings.controller
        width: parent.width; height: deckCol.height + 60
        title: qsTr("What the decks play")
        Column {
            id: deckCol
            width: parent.width; spacing: 12
            Deck { which: "a"; has: Controller.deckA }
            Deck { which: "b"; has: Controller.deckB }
        }
    }
    Panel {
        visible: AppSettings.controller
        width: parent.width; height: does.height + 60
        title: qsTr("What each control does")
        Column {
            id: does
            width: parent.width; spacing: 6
            Hint { text: qsTr("Press Set, then press or move the control. A fader takes hold when it passes the level that is set, so that nothing jumps.") }
            Repeater {
                // by number: a row stays where it is while its light and level change under a finger
                model: c.rows.length
                Column {
                    id: one
                    required property int index
                    readonly property var r: c.rows[index] || ({fn: "", group: "", name: "", kind: "", control: "", on: false, level: 0, held: false})
                    readonly property bool waits: r.fn !== "" && Controller.learning === r.fn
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
                              text: one.waits ? (one.r.kind === "level" ? qsTr("Move a fader or knob…") : qsTr("Press a button…")) : one.r.control || qsTr("Not set") }
                        Item {
                            id: shows
                            anchors.right: set.left; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                            width: one.r.kind === "level" ? 110 : 12; height: 12; visible: one.r.control !== "" && !one.waits
                            Rectangle { visible: one.r.kind !== "level"; objectName: one.named + "-light"; property bool lit: one.r.on; width: 12; height: 12; radius: 6; color: lit ? Rink.ok : Rink.line }
                            Rectangle { visible: one.r.kind === "level"; y: 3; width: parent.width; height: 6; radius: 3; color: Rink.line
                                        Rectangle { width: parent.width * one.r.level; height: 6; radius: 3; color: one.r.held ? Rink.acc : Rink.mute } }
                        }
                        Btn { id: set; objectName: one.named + "-set"; anchors.right: off.left; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; height: 30; size: 13
                              text: one.waits ? qsTr("Cancel") : one.r.control ? qsTr("Change") : qsTr("Set"); onClicked: Controller.learn(one.waits ? "" : one.r.fn) }
                        Btn { id: off; objectName: one.named + "-clear"; anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; height: 30; size: 13
                              text: "×"; enabled: one.r.control !== "" || one.r.fn.startsWith("pad:"); onClicked: Controller.clear(one.r.fn) }
                    }
                }
            }
            Txt { topPadding: 8; px: 13; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("Add a shortcut") }
            Flow {
                width: parent.width; spacing: 6
                Repeater {
                    model: Controller.lanes.length
                    Btn { required property int index
                          readonly property string lane: Controller.lanes[index] || ""
                          objectName: "ctl-add-" + index; visible: !c.rows.some(r => r.fn === "pad:" + lane); height: 30; size: 13; text: "+ " + lane; onClicked: Controller.learn("pad:" + lane) }
                }
            }
        }
        Shortcut { sequence: "Escape"; enabled: c.open && Controller.learning !== ""; onActivated: Controller.learn("") }
    }
}
