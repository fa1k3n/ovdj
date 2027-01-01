import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// The game types, in Sessions (#351; `design/ux/351b-12-sessions.png`): how a game begins, its lanes, shortcuts and automations. Those that
// come with the program stay as they are; one's own are files of this computer, and can be on a stick (#179).
Panel {
    id: g
    title: qsTr("Game types · %1").arg(GameTypes.presets.length)
    accent: Rink.ok
    property string saving: "" // "new", or the file that gets another name
    property bool taken: false
    property string going: "" // the file asked about before it is deleted
    readonly property bool theirs: saving !== "" && GameTypes.comes(asName.text)
    function openSave(as, name) { taken = false; going = ""; saving = as; asName.text = name; asName.forceActiveFocus(); asName.selectAll() }
    function save() {
        if (asName.text.trim() === "" || theirs) return
        if (saving === "new") taken = !GameTypes.saveAs(asName.text, taken)
        else if (GameTypes.renameFile(saving, asName.text)) saving = ""
        else taken = true
    }
    property bool here: true // its page is shown
    onHereChanged: { if (here) GameTypes.readPresets(); else { saving = ""; going = ""; taken = false } }
    Component.onCompleted: if (here) GameTypes.readPresets()
    Connections { target: GameTypes; function onSavedTo() { g.saving = ""; g.taken = false } }
    FileWindow { id: openDlg; title: qsTr("Open a game type"); nameFilters: [qsTr("Game types (*.json)")]; onAccepted: GameTypes.loadFile(selectedFile) }

    Row {
        z: 2; y: -28; anchors.right: parent.right; spacing: 8
        Btn { objectName: "gt-browse"; height: 30; size: 13; text: qsTr("Open a file…"); onClicked: { openDlg.currentFolder = Util.fileUrl(GameTypes.folder); openDlg.choose() } }
        Btn { objectName: "gt-save"; height: 30; size: 13; visible: GameTypes.file !== ""; enabled: GameTypes.dirty; text: qsTr("Save to %1").arg(GameTypes.name); onClicked: GameTypes.save() }
        Btn { objectName: "gt-saveas"; height: 30; size: 13; text: qsTr("Save this setup as one…"); enabled: OvcpViews.lanes.length > 0
              onClicked: g.saving === "new" ? g.saving = "" : g.openSave("new", GameTypes.file !== "" ? GameTypes.name : "") }
    }
    Flickable {
        id: fl
        anchors.fill: parent; anchors.topMargin: 8
        contentHeight: col.height; clip: true; boundsBehavior: Flickable.StopAtBounds
        Column {
            id: col
            width: fl.width; spacing: 6
            Rectangle {
                objectName: "gt-saveas-card"
                visible: g.saving !== ""
                width: parent.width; height: visible ? saveCol.height + 24 : 0; radius: Rink.radius; color: Rink.panel2
                Column { id: saveCol; x: 14; y: 12; width: parent.width - 28; spacing: 8
                    Row { width: parent.width; spacing: 8
                        Field { id: asName; objectName: "gt-saveas-name"; width: parent.width - asBtn.width - no.width - 16; maximumLength: 60; placeholderText: qsTr("F14 - Brinken")
                                onTextEdited: g.taken = false; onAccepted: g.save(); Keys.onEscapePressed: g.saving = "" }
                        Btn { id: no; objectName: "gt-saveas-no"; height: 40; text: qsTr("Cancel"); onClicked: g.saving = "" }
                        Btn { id: asBtn; objectName: "gt-saveas-ok"; height: 40; kind: g.taken && g.saving === "new" ? "red" : "acc"; enabled: asName.text.trim() !== "" && !g.theirs && !(g.taken && g.saving !== "new")
                              text: g.saving !== "new" ? qsTr("Change the name") : g.taken ? qsTr("Replace it") : qsTr("Save"); onClicked: g.save() } }
                    Txt { objectName: "gt-saveas-note"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: g.taken || g.theirs ? Rink.warn : Rink.mute
                          text: g.theirs ? qsTr("That one comes with the program and stays as it is: choose another name.")
                              : g.taken ? qsTr("There is a game type with this name already.") : g.saving === "new" ? qsTr("The lanes, their songs, the shortcuts, the automations and the deck's keys. Saved in %1").arg(GameTypes.folder) : "" }
                    Row { width: parent.width; spacing: 10; visible: g.saving === "new"
                        Txt { id: sportHead; height: 40; text: qsTr("Sport"); px: 13; font.weight: Font.DemiBold; color: Rink.ink; verticalAlignment: Text.AlignVCenter }
                        Chooser { id: sportBox; objectName: "gt-sport"; width: 220; at: OvcpGame.sport; onChosen: v => GameTypes.setSport(v)
                                  options: [["", qsTr("None")], ["hockey", qsTr("Ice hockey")], ["bandy", qsTr("Bandy")], ["skating", qsTr("Figure skating")], ["handball", qsTr("Handball")],
                                            ["basketball", qsTr("Basketball")], ["wrestling", qsTr("Professional wrestling")], ["hall", qsTr("Another hall sport")]] }
                        Txt { width: parent.width - sportHead.width - sportBox.width - 20; height: 40; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute; verticalAlignment: Text.AlignVCenter
                              text: qsTr("The picture behind In-game, on every device.") } }
                    // what In-game shows of the match (#920)
                    Row { width: parent.width; spacing: 18; visible: g.saving === "new"
                        Toggle { id: scoreOn; objectName: "gt-show-score"; height: 40; text: qsTr("Score"); on: OvcpGame.showsScore; onToggled: GameTypes.setShown("score", !on) }
                        Toggle { id: clockOn; objectName: "gt-show-clock"; height: 40; text: qsTr("Game clock"); on: OvcpGame.showsClock; onToggled: GameTypes.setShown("clock", !on) }
                        Txt { width: parent.width - scoreOn.width - clockOn.width - 36; height: 40; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute; verticalAlignment: Text.AlignVCenter
                              text: qsTr("In-game on every device. Off when there is no game, as at a party.") } }
                    // to another computer: the venue's, or from it
                    Flow { width: parent.width; spacing: 8; visible: g.saving === "new" && Venues.sticks.length > 0
                        Repeater { model: Venues.sticks
                            Btn { required property var modelData
                                  required property int index
                                  objectName: "gt-save-stick-" + index; height: 32; size: 13; text: qsTr("Save to %1").arg(modelData.name); enabled: asName.text.trim() !== ""
                                  onClicked: GameTypes.saveCopy(asName.text, modelData.path) } } }
                    Txt { objectName: "gt-save-venue"; visible: g.saving === "new" && !!Venues.planned.venue; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                          text: qsTr("Planned for %1: its computer plays its own files, with the points and levels set here.").arg(Venues.planned.venue || "") } }
            }
            Repeater {
                model: Venues.plans
                Rectangle {
                    required property var modelData
                    required property int index
                    objectName: "gt-stick-" + index
                    property string text: modelData.name
                    width: col.width; height: 60; radius: Rink.radius; color: "transparent"; border.width: 1; border.color: OvcpLook.line
                    Column { x: 12; width: parent.width - sb.width - 34; anchors.verticalCenter: parent.verticalCenter
                        Txt { width: parent.width; text: modelData.name; px: 16; font.weight: Font.Bold; color: Rink.strong }
                        Txt { width: parent.width; px: 12; color: Rink.mute; text: qsTr("on %1").arg(modelData.stick) + (modelData.venue ? " · " + qsTr("Planned for %1").arg(modelData.venue) : "") } }
                    Btn { id: sb; objectName: "gt-stick-" + index + "-start"; anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; size: 13; height: 34; kind: "acc"; text: qsTr("Start from it"); onClicked: GameTypes.loadCopy(modelData.path) }
                }
            }
            Repeater {
                model: GameTypes.presets
                Rectangle {
                    id: row
                    required property var modelData
                    required property int index
                    readonly property bool asked: g.going === modelData.file
                    objectName: "gt-file-" + index
                    property string text: modelData.name
                    width: col.width; height: 60; radius: Rink.radius; color: modelData.current ? Rink.panel2 : "transparent"; border.width: 1; border.color: modelData.current ? OvcpLook.acc : OvcpLook.line
                    Column { x: 12; width: parent.width - does.width - 34; anchors.verticalCenter: parent.verticalCenter
                        Row { width: parent.width; spacing: 8
                            Txt { id: called; width: Math.min(implicitWidth, parent.width - whose.implicitWidth - 8); text: row.modelData.name; px: 16; font.weight: Font.Bold; color: Rink.strong }
                            Txt { id: whose; objectName: "gt-file-" + row.index + "-whose"; anchors.baseline: called.baseline; px: 12; color: row.modelData.comes || row.modelData.current ? Rink.acc : Rink.mute
                                  text: (row.modelData.comes ? qsTr("Comes with the program") : qsTr("Yours")) + (row.modelData.current ? " · " + qsTr("in use") : "") } }
                        Txt { objectName: "gt-file-" + row.index + "-info"; width: parent.width; px: 12; color: row.asked ? Rink.warn : Rink.mute
                              text: row.asked ? qsTr("Delete it? What is loaded now stays as it is.")
                                  : [row.modelData.lanes === 1 ? qsTr("1 lane") : qsTr("%1 lanes").arg(row.modelData.lanes), row.modelData.shortcuts === 1 ? qsTr("1 shortcut") : qsTr("%1 shortcuts").arg(row.modelData.shortcuts),
                                     row.modelData.songs === 1 ? qsTr("1 song") : row.modelData.songs ? qsTr("%1 songs").arg(row.modelData.songs) : "",
                                     row.modelData.automations === 1 ? qsTr("1 automation") : row.modelData.automations ? qsTr("%1 automations").arg(row.modelData.automations) : ""].filter(Boolean).join(" · ") } }
                    Row {
                        id: does
                        anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; spacing: 6
                        Btn { objectName: "gt-file-" + row.index + "-start"; visible: !row.asked; size: 13; height: 34; kind: "acc"; text: qsTr("Start from it"); onClicked: GameTypes.loadFile(row.modelData.file) }
                        Btn { objectName: "gt-file-" + row.index + "-more"; visible: !row.asked; size: 13; height: 34; text: "···"; onClicked: { menu.of = row.modelData; const p = mapToItem(g, 0, height + 4); menu.x = p.x + width - menu.width; menu.y = Math.min(p.y, g.height - menu.implicitHeight - 20); menu.open() } }
                        Btn { objectName: "gt-file-" + row.index + "-keep"; visible: row.asked; size: 13; height: 34; text: qsTr("Keep it"); onClicked: g.going = "" }
                        Btn { objectName: "gt-file-" + row.index + "-delete"; visible: row.asked; size: 13; height: 34; kind: "red"; text: qsTr("Delete"); onClicked: { g.going = ""; GameTypes.deleteFile(row.modelData.file) } }
                    }
                }
            }
            Txt { width: parent.width; topPadding: 6; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                  text: qsTr("A game type is how a game begins: its lanes, shortcuts and automations. Starting from one replaces what is there.") }
        }
    }

    Popup {
        id: menu
        property var of: ({ comes: true })
        width: 250; padding: 6; focus: true
        background: Rectangle { radius: 10; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line }
        component Choice: Rectangle {
            id: choice
            property string text
            property color ink: Rink.strong
            signal chosen()
            width: parent.width; height: visible ? 36 : 0; radius: 7; color: over.containsMouse ? Rink.mix(Rink.acc, Rink.panel, .3) : "transparent"
            Txt { x: 10; width: parent.width - 16; height: parent.height; text: choice.text; px: 14; color: choice.ink }
            Hit { id: over; onClicked: { menu.close(); choice.chosen() } }
        }
        contentItem: Column {
            Repeater { model: Venues.sticks
                Choice { required property var modelData; required property int index
                         objectName: "gt-menu-stick-" + index; text: qsTr("Save to %1").arg(modelData.name); onChosen: GameTypes.copyFile(menu.of.file, modelData.path) } }
            Txt { objectName: "gt-menu-nostick"; visible: !Venues.sticks.length; x: 10; width: parent.width - 20; topPadding: 8; bottomPadding: 8; px: 13; color: Rink.mute; wrapMode: Text.WordWrap; elide: Text.ElideNone; text: qsTr("Plug in a USB stick to save it there.") }
            Choice { objectName: "gt-menu-rename"; visible: !menu.of.comes; text: qsTr("Change the name…"); onChosen: g.openSave(menu.of.file, menu.of.name) }
            Choice { objectName: "gt-menu-delete"; visible: !menu.of.comes; ink: OvcpLook.stopnow; text: qsTr("Delete…"); onChosen: g.going = menu.of.file }
            Txt { objectName: "gt-menu-comes"; visible: !!menu.of.comes; x: 10; width: parent.width - 20; bottomPadding: 8; topPadding: 4; px: 13; color: Rink.mute; wrapMode: Text.WordWrap; elide: Text.ElideNone; text: qsTr("It comes with the program: it cannot be changed or deleted.") }
        }
    }
}
