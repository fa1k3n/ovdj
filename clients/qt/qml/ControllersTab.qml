import QtQuick
import Ovdj.Core

// Setup › Controllers (#435): the Stream Decks, MIDI controllers and ShuttlePROs that are used on this computer. Those plugged in
// are added here, each once, and switched on and off; a press on one opens its own settings under the list.
Column {
    id: c
    /// On show: leaving the page stops waiting for a control, as Esc does (Main.qml), and looks for no more of them.
    property bool open
    property bool adding: false
    readonly property bool offers: adding || !Controls.list.length
    /// The one that is open: its settings, what drives it, and its row in the list.
    property var set: null
    property var dev: null
    readonly property var row: Controls.list.find(r => set && r.id === set.id) || ({ id: 0, kind: "", name: "", device: "", serial: "", on: false, there: false, error: "" })
    spacing: 14
    // Not at once: it is in the middle of the tabs' change, which goes by what the controllers say (#1017).
    onOpenChanged: if (!open) Qt.callLater(rest)
    function rest() { if (!open) { Controls.stopLearning(); adding = false } }
    Component.onCompleted: show()
    Binding { target: Controls; property: "looking"; value: c.open && c.offers }
    Connections { target: Controls; function onChosenChanged() { c.show() } }
    /// Made anew for each one: nothing of the last one's stays in a field.
    function show() {
        one.active = false
        if (!Controls.chosen) return
        set = Controls.chosen; dev = Controls.driver
        one.active = true
    }
    function kindName(kind) { return kind === "deck" ? qsTr("Stream Deck") : kind === "midi" ? qsTr("MIDI controller") : qsTr("ShuttlePRO") }
    function called(r) { return r.name || r.device || kindName(r.kind) }

    component Hint: Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute }

    Panel {
        width: parent.width; height: listCol.height + 60
        title: qsTr("Controllers · %1").arg(Controls.list.length)
        Btn { objectName: "control-add"; anchors.right: parent.right; y: -30; height: 32; size: 13; kind: "acc"; text: qsTr("+ Add a controller")
              visible: Controls.list.length > 0 && !c.adding
              onClicked: { Controls.choose(0); c.adding = true } }
        Column {
            id: listCol
            y: 8; width: parent.width; spacing: 6
            Hint { objectName: "control-none"; visible: !Controls.list.length; text: qsTr("No controller is used on this computer. Plug one in and add it here.") }
            Repeater {
                model: Rows { of: Controls.list.length }
                Rectangle {
                    id: r
                    required property int index
                    readonly property var it: Controls.list[index] || ({ id: 0, kind: "", name: "", device: "", serial: "", on: false, there: false, error: "" })
                    readonly property bool current: one.active && c.row.id === it.id
                    readonly property string named: "control-" + (index + 1)
                    readonly property bool wrong: it.on && !it.there
                    property string text: c.called(it)
                    objectName: named
                    width: listCol.width; height: 58; radius: Rink.radius
                    color: current ? Rink.panel2 : "transparent"
                    border.width: activeFocus ? 2 : 1; border.color: current || activeFocus ? Rink.acc : Rink.line
                    activeFocusOnTab: true
                    function pressed() { c.adding = false; Controls.choose(current ? 0 : it.id) }
                    Keys.onReturnPressed: pressed()
                    Keys.onSpacePressed: Controls.setOn(it.id, !it.on)
                    Hit { onClicked: r.pressed() }
                    // the area that takes the press is larger than the switch
                    Item {
                        id: sw
                        width: 58; height: parent.height
                        Toggle { objectName: r.named + "-on"; anchors.fill: parent; anchors.leftMargin: 12; anchors.topMargin: 20; anchors.bottomMargin: 20; on: r.it.on; onToggled: Controls.setOn(r.it.id, !r.it.on) }
                    }
                    Column {
                        anchors.left: sw.right; anchors.right: parent.right; anchors.rightMargin: 34; anchors.verticalCenter: parent.verticalCenter; spacing: 2
                        Txt { objectName: r.named + "-name"; width: parent.width; px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: r.text }
                        Txt { objectName: r.named + "-says"; width: parent.width; px: 13; color: r.wrong ? Rink.warn : Rink.mute
                              text: (!r.it.on ? qsTr("Off") : r.it.there ? qsTr("Connected") : r.it.error ? qsTr("Cannot be used") : qsTr("Not plugged in"))
                                    + (r.it.name ? " · " + (r.it.device || c.kindName(r.it.kind)) : r.it.kind === "midi" && r.it.device ? " · " + c.kindName(r.it.kind) : "")
                                    + (r.it.serial ? " · " + qsTr("serial number %1").arg(r.it.serial) : "") }
                    }
                    Rectangle { objectName: r.named + "-wrong"; visible: r.wrong; anchors.right: parent.right; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter; width: 8; height: 8; radius: 4; color: Rink.warn }
                }
            }
        }
    }

    // ---------- those plugged in ----------
    Panel {
        objectName: "control-found"
        visible: c.offers
        width: parent.width; height: foundCol.height + 60
        title: qsTr("Add a controller")
        Btn { objectName: "control-add-close"; visible: c.adding && Controls.list.length > 0; anchors.right: parent.right; y: -30; height: 32; size: 13; text: qsTr("Cancel"); onClicked: c.adding = false }
        Column {
            id: foundCol
            y: 8; width: parent.width; spacing: 6
            Repeater {
                model: Rows { of: Controls.found.length }
                Rectangle {
                    id: f
                    required property int index
                    readonly property var it: Controls.found[index] || ({ kind: "", name: "", serial: "", shown: "" })
                    width: foundCol.width; height: 58; radius: Rink.radius
                    color: "transparent"; border.width: 1; border.color: Rink.line
                    Column {
                        anchors.left: parent.left; anchors.leftMargin: 12; anchors.right: add.left; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; spacing: 2
                        Txt { objectName: "found-" + (f.index + 1) + "-name"; width: parent.width; px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: f.it.name }
                        Txt { objectName: "found-" + (f.index + 1) + "-says"; width: parent.width; px: 13; color: Rink.mute; text: c.kindName(f.it.kind) + (f.it.shown ? " · " + qsTr("serial number %1").arg(f.it.shown) : "") }
                    }
                    Btn { id: add; objectName: "found-" + (f.index + 1) + "-add"; anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; height: 34; size: 13; kind: "acc"; text: qsTr("Add")
                          onClicked: { const tab = c; if (Controls.add(f.it.kind, f.it.serial)) tab.adding = false } } // this row is gone by then
                }
            }
            Hint { objectName: "found-none"; visible: !Controls.found.length
                   text: Controls.list.length ? qsTr("Nothing more is plugged in. Plug one in, and it is shown here within some seconds.")
                                              : qsTr("Nothing is plugged in that can be used. Plug one in, and it is shown here within some seconds.") }
            Hint { objectName: "found-problem"; visible: Controls.problem !== ""; color: Rink.warn; text: Controls.problem }
            Hint { text: qsTr("Stream Decks (the XL, the 15-key one, the Neo, the Mini and the Pedal), DJ controllers and mixing surfaces over MIDI, and the Contour ShuttlePRO v2. Two of the same kind are two controllers.") }
        }
    }

    // ---------- the one that is open ----------
    Loader {
        id: one
        active: false
        visible: active
        width: parent.width
        sourceComponent: Column {
            id: o
            width: c.width; spacing: 14
            Panel {
                objectName: "control-open"
                width: parent.width; height: useCol.height + 60
                title: c.row.device || c.kindName(c.row.kind)
                Btn { id: gone; objectName: "control-remove"; property bool sure: false
                      anchors.right: parent.right; y: -30; height: 32; size: 13; kind: sure ? "red" : ""; text: sure ? qsTr("Click again") : qsTr("Remove")
                      onClicked: { if (sure) Controls.remove(c.row.id); else { sure = true; back.restart() } }
                      Timer { id: back; interval: 4000; onTriggered: gone.sure = false } }
                Column {
                    id: useCol
                    y: 8; width: parent.width; spacing: 10
                    Txt { objectName: "control-status"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13
                          color: !c.row.on ? Rink.mute : c.row.there ? Rink.ok : Rink.warn
                          text: !c.row.on ? qsTr("Off: it is neither read nor lit, and another program can use it. Its settings are kept.")
                              : c.row.there ? (c.row.kind === "deck" && !c.dev.ovcpConnected ? qsTr("Connected, but Engine is not") : qsTr("Connected"))
                              : c.row.error || (c.row.kind === "deck" ? qsTr("Not found. Check that its cable is in, and that no other program uses it, such as Elgato's Stream Deck app or Companion.")
                                                                      : qsTr("Not found. Check that its cable is in, and that no other program uses it.")) }
                    Row { spacing: 8
                        Txt { text: qsTr("Name"); anchors.verticalCenter: parent.verticalCenter; width: 130 }
                        Field { id: nameField; objectName: "control-name"; width: Math.min(300, useCol.width - 138); implicitHeight: 34; font.pixelSize: 15; maximumLength: 40; placeholderText: c.row.device || c.kindName(c.row.kind)
                                Component.onCompleted: text = c.set.name
                                onTextChanged: c.set.name = text } }
                    Row { spacing: 8
                        Txt { text: c.row.kind === "deck" ? qsTr("Announce key") : qsTr("Announce button"); anchors.verticalCenter: parent.verticalCenter; width: 130 }
                        Repeater {
                            model: [["hold", qsTr("While held")], ["toggle", qsTr("On and off")]]
                            Btn { required property var modelData
                                  objectName: "control-announce-" + modelData[0]; text: modelData[1]; height: 32
                                  kind: c.set.announce === modelData[0] ? "acc" : ""
                                  onClicked: c.set.announce = modelData[0] } } }
                }
            }
            Loader {
                width: parent.width
                sourceComponent: c.set.kind === "deck" ? deck : c.set.kind === "midi" ? midi : shuttle
            }
            Component { id: deck; DeckPanels { set: c.set; dev: c.dev } }
            Component { id: midi; ControllerPanels { dev: c.dev } }
            Component { id: shuttle; ShuttlePanels { dev: c.dev } }
        }
    }
}
