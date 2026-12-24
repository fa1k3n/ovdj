import QtQuick
import QtQuick.Dialogs
import Ovdj.Core

// Game type (#49, #65, #88): the pads of a game and the songs loaded on them, as a file on this computer (a preset,
// such as "F14 - Brinken"). One Load button lists the presets; Save and Save as write them. Left: the pads and the
// sound effects, shown or not, in order, new ones; right: the pad picked: its name, look, how it plays, its songs.
Item {
    id: v
    objectName: "view-gametype"
    readonly property var p: GameTypes.preview
    readonly property var pads: OvcpViews.lanes
    property string sel: ""
    readonly property var noPad: ({addr: "", name: "", icon: "music", color: "#839496", show: true, total: 0})
    // "", "load" (the presets) or "save" (Save as)
    property string open: ""
    property bool taken: false
    Component.onCompleted: Venues.looking = true
    Component.onDestruction: Venues.looking = false
    function openLoad() { GameTypes.readPresets(); open = open === "load" ? "" : "load" }
    Connections {
        target: GameTypes
        function onMoved(addr, to) { if (v.sel === addr) v.sel = to }
        function onAdded(addr) { v.sel = addr }
        function onSavedTo() { v.open = ""; v.taken = false }
    }
    FileDialog {
        id: openDlg
        title: qsTr("Load a game type")
        nameFilters: [qsTr("Game types (*.json)")]
        onAccepted: { v.open = ""; GameTypes.loadFile(selectedFile) }
    }

    // ---------- left: the preset and its pads ----------
    Panel {
        id: padsPanel
        width: Math.min(parent.width, 1100); height: parent.height; anchors.horizontalCenter: parent.horizontalCenter
        accent: Rink.ok
        Item {
            id: bar
            width: parent.width; height: 58
            Column { width: parent.width - buttons.width - 12
                Txt { text: qsTr("Game type"); u: true; px: 12; font.weight: Font.DemiBold; color: Rink.mute }
                Txt { objectName: "gt-name-now"; width: parent.width; text: GameTypes.name || qsTr("Not saved yet"); px: 21; font.weight: Font.Bold; color: Rink.strong }
                Txt { objectName: "gametype-now"; width: parent.width; px: 12; color: GameTypes.dirty ? Rink.warn : Rink.mute
                      text: GameTypes.nowText + (GameTypes.dirty ? " · " + qsTr("unsaved changes") : "") } }
            Row {
                id: buttons
                anchors.right: parent.right; spacing: 8
                Btn { objectName: "gt-load"; kind: "acc"; size: 13; text: qsTr("Load…"); onClicked: v.openLoad() }
                Btn { objectName: "gt-save"; size: 13; text: qsTr("Save"); enabled: GameTypes.file !== ""; onClicked: { GameTypes.save() } }
                Btn { objectName: "gt-saveas"; size: 13; text: qsTr("Save as…"); enabled: OvcpViews.lanes.length > 0
                      onClicked: { v.taken = false; v.open = v.open === "save" ? "" : "save"; if (v.open) { asName.text = GameTypes.name; asName.forceActiveFocus(); asName.selectAll() } } }
            }
        }
        Flickable {
            id: fl
            anchors.top: bar.bottom; anchors.topMargin: 10; anchors.bottom: parent.bottom
            width: parent.width
            contentHeight: col.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: col
                width: parent.width
                spacing: 12

                // Save as
                Rectangle {
                    objectName: "gt-saveas-card"
                    visible: v.open === "save"
                    width: parent.width; height: visible ? saveCol.height + 24 : 0; radius: Rink.radius; color: Rink.panel2
                    Column { id: saveCol; x: 14; y: 12; width: parent.width - 28; spacing: 8
                        Row { width: parent.width; spacing: 8
                            Field { id: asName; objectName: "gt-saveas-name"; width: parent.width - asBtn.width - 8; maximumLength: 60; placeholderText: qsTr("F14 - Brinken")
                                    onTextEdited: v.taken = false; onAccepted: asBtn.clicked() }
                            Btn { id: asBtn; objectName: "gt-saveas-ok"; height: 40; kind: v.taken ? "red" : "acc"; text: v.taken ? qsTr("Replace it") : qsTr("Save"); enabled: asName.text.trim() !== ""
                                  onClicked: { v.taken = !GameTypes.saveAs(asName.text, v.taken) } } }
                        Txt { width: parent.width; px: 12; color: v.taken ? Rink.warn : Rink.mute
                              text: v.taken ? qsTr("There is a game type with this name already.") : qsTr("Saved in %1").arg(GameTypes.folder) }
                        // to another computer: the venue's, or from it
                        Flow { width: parent.width; spacing: 8; visible: Venues.sticks.length > 0
                            Repeater { model: Venues.sticks
                                Btn { required property var modelData
                                      required property int index
                                      objectName: "gt-save-stick-" + index; height: 32; size: 13; text: qsTr("Save to %1").arg(modelData.name); enabled: asName.text.trim() !== ""
                                      onClicked: { GameTypes.saveCopy(asName.text, modelData.path) } } } }
                        Txt { objectName: "gt-save-venue"; visible: !!Venues.planned.venue; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                              text: qsTr("Planned for %1: its computer plays its own files, with the points and levels set here.").arg(Venues.planned.venue || "") } } }

                // Load: the presets of the folder
                Rectangle {
                    objectName: "gt-list"
                    visible: v.open === "load"
                    width: parent.width; height: visible ? list.height + 20 : 0; radius: Rink.radius; color: Rink.panel2
                    Column {
                        id: list
                        x: 10; y: 10; width: parent.width - 20
                        Repeater {
                            model: Venues.plans
                            Rectangle {
                                required property var modelData
                                required property int index
                                objectName: "gt-stick-" + index
                                property string text: modelData.name
                                width: list.width; height: 50; radius: Rink.radius / 2
                                color: sm.containsMouse ? Rink.line : "transparent"
                                Column { x: 10; width: parent.width - 180; anchors.verticalCenter: parent.verticalCenter
                                    Txt { width: parent.width; text: modelData.name; px: 15; font.weight: Font.DemiBold; color: Rink.strong }
                                    Txt { width: parent.width; visible: text !== ""; text: modelData.venue ? qsTr("Planned for %1").arg(modelData.venue) : ""; px: 12; color: Rink.mute } }
                                Txt { anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; px: 12; color: Rink.acc; text: qsTr("on %1").arg(modelData.stick) }
                                MouseArea { id: sm; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                            onClicked: { v.open = ""; GameTypes.loadCopy(modelData.path) } }
                            }
                        }
                        Repeater {
                            model: GameTypes.presets
                            Rectangle {
                                required property var modelData
                                required property int index
                                objectName: "gt-file-" + index
                                property string text: modelData.name
                                width: list.width; height: 50; radius: Rink.radius / 2
                                color: ma.containsMouse ? Rink.line : "transparent"
                                Column { x: 10; width: parent.width - 180; anchors.verticalCenter: parent.verticalCenter
                                    Txt { width: parent.width; text: modelData.name + (modelData.current ? " · " + qsTr("loaded") : ""); px: 15; font.weight: Font.DemiBold; color: Rink.strong }
                                    Txt { width: parent.width; visible: text !== ""; text: modelData.description; px: 12; color: Rink.mute } }
                                Txt { anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; px: 12; color: Rink.mute
                                      text: qsTr("%1 shortcuts · %2 songs").arg(modelData.pads).arg(modelData.songs) }
                                MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                            onClicked: { v.open = ""; GameTypes.loadFile(modelData.file) } }
                            }
                        }
                        Txt { visible: GameTypes.presets.length === 0; text: qsTr("No game types in %1").arg(GameTypes.folder); px: 13; color: Rink.mute }
                        Item { width: parent.width; height: 44
                            Btn { objectName: "gt-browse"; y: 8; height: 32; size: 13; text: qsTr("Another file…"); onClicked: { openDlg.currentFolder = Util.fileUrl(GameTypes.folder); openDlg.open() } } }
                    }
                }

                // the preview: what loading would do, then Load or Cancel; or what was loaded; or why it was not
                Rectangle {
                    objectName: "gametype-preview"
                    visible: !!v.p.kind
                    width: parent.width; height: visible ? prevCol.height + 28 : 0
                    radius: Rink.radius
                    color: Rink.panel2
                    border.width: 1; border.color: v.p.kind === "error" ? Rink.danger : Rink.acc
                    Column {
                        id: prevCol
                        x: 14; y: 14; width: parent.width - 28
                        spacing: 8
                        Txt { objectName: "gametype-preview-head"; u: true; px: 11; font.weight: Font.DemiBold; color: Rink.mute
                              text: v.p.kind === "error" ? (v.p.title || qsTr("Not loaded")) : v.p.kind === "done" ? qsTr("Loaded") : qsTr("Load this game type?") }
                        Txt { objectName: "gametype-preview-name"; visible: v.p.kind !== "error"; text: v.p.name || ""; px: 20; font.weight: Font.Bold; color: Rink.strong }
                        Txt { visible: !!v.p.description && v.p.kind === "preview"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone
                              text: v.p.description || ""; px: 13; color: Rink.ink }
                        Txt { objectName: "gametype-unsaved"; visible: v.p.kind === "preview" && !!v.p.unsaved; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone
                              text: qsTr("The changes to %1 are not saved and will be lost.").arg(v.p.unsaved || ""); px: 13; color: Rink.warn }
                        Txt { objectName: "gametype-deck"; visible: v.p.kind === "preview" && !!v.p.deck; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone
                              text: qsTr("The Stream Deck's keys change too."); px: 13; color: Rink.ink }
                        Txt { visible: v.p.kind === "preview"; u: true; px: 11; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("The shortcuts after") }
                        Flow { visible: v.p.kind === "preview"; width: parent.width; spacing: 8
                            Repeater { model: v.p.after || []
                                LaneChip { required property var modelData; name: modelData.name; icon: modelData.icon; tint: modelData.color; added: true } } }
                        Txt { visible: v.p.kind === "preview" && (v.p.gone || []).length > 0; u: true; px: 11; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("Gone") }
                        Flow { visible: v.p.kind === "preview" && (v.p.gone || []).length > 0; width: parent.width; spacing: 8
                            Repeater { model: v.p.gone || []
                                LaneChip { required property var modelData; name: modelData.name; icon: modelData.icon; tint: modelData.color; gone: true } } }
                        Txt { objectName: "gametype-missing"; visible: (v.p.missing || []).length > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.warn
                              text: {
                                  const n = (v.p.missing || []).length
                                  const s = n === 1 ? qsTr("1 song is") : qsTr("%1 songs are").arg(n)
                                  return s + (v.p.kind === "done" ? qsTr(" not in this computer's music folder: they show as missing on their shortcuts.")
                                                                  : qsTr(" not in this computer's music folder: they will show as missing on their shortcuts."))
                              } }
                        Txt { visible: (v.p.missing || []).length > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 11; color: Rink.mute
                              text: (v.p.missing || []).join(" · ") }
                        Txt { objectName: "gametype-check"; visible: (v.p.check || []).length > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.warn
                              text: qsTr("Check the points of: %1. The file here is another version than the one heard at home, so it plays whole.").arg((v.p.check || []).join(" · ")) }
                        Txt { objectName: "gametype-uncovered"; visible: (v.p.uncovered || []).length > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.ink
                              text: (v.p.uncovered || []).length === 1 ? qsTr("1 song is from Spotify, as no file here covers it.") : qsTr("%1 songs are from Spotify, as no file here covers them.").arg((v.p.uncovered || []).length) }
                        Txt { visible: v.p.kind === "done" && (v.p.missing || []).length === 0; text: v.p.venue && (v.p.uncovered || []).length === 0 ? qsTr("Every song is a file on this computer.") : qsTr("Every song was found."); px: 13; color: Rink.ink }
                        Txt { objectName: "gametype-error"; visible: v.p.kind === "error" || !!v.p.mustStop; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.danger
                              text: v.p.kind === "error" ? (v.p.error || "") : qsTr("Stop the music first: a game type loads only while nothing plays.") }
                        Row { spacing: 8
                            Btn { objectName: "gametype-confirm"; visible: v.p.kind === "preview"; kind: "acc"; enabled: !v.p.mustStop && !GameTypes.busy
                                  text: qsTr("Load %1").arg(v.p.name || ""); onClicked: GameTypes.confirm() }
                            Btn { objectName: "gametype-cancel"; text: v.p.kind === "preview" ? qsTr("Cancel") : qsTr("Close"); onClicked: GameTypes.cancel() } }
                    }
                }

                // the pads, under the headings of their groups (#264)
                Item { width: parent.width; height: 18
                    Txt { objectName: "gt-rule"; text: qsTr("Lanes in the same bus take turns. Buses play together."); px: 13; color: Rink.mute }
                    Txt { anchors.right: parent.right; anchors.rightMargin: 4; text: qsTr("Shown"); px: 12; color: Rink.mute } }
                Item {
                    id: board
                    width: parent.width; height: places.now.height
                    property var lifted: null // the row in the hand
                    LaneGroups { id: places; groups: OvcpViews.groups; rowH: 46; space: 2; lifted: board.lifted ? { addr: board.lifted.pad.addr, dy: board.lifted.dy } : null }
                    Repeater {
                        model: Rows { of: OvcpViews.groups.length }
                        GroupHead { required property int index
                            named: "gt"; group: OvcpViews.groups[index] || ({ ch: 0, name: "", music: true, lanes: [] })
                            y: places.now.heads[index] || 0; width: board.width; lit: !!places.landing && places.landing.ch === group.ch
                            adds: !group.music ? qsTr("+ Add sound effect") : qsTr("+ Add shortcut")
                            onAdd: setup.openNew(group.ch, !group.music ? qsTr("New sound") : qsTr("New shortcut")) }
                    }
                    Repeater {
                        model: Rows { of: v.pads.length } // by place: a change of the pads never rebuilds the rows, so a drag goes on
                        GameTypePadRow { required property int index; width: board.width; pad: v.pads[index] || v.noPad; view: board; groups: places
                                         selected: v.sel === pad.addr; onPicked: v.sel = pad.addr; onEdit: setup.openEdit(pad.addr)
                                         onAsked: p => menu.openAt(pad.addr, mapToItem(v, p.x, p.y)) }
                    }
                }
                Row { spacing: 10
                    Btn { objectName: "gt-arrange"; height: 32; size: 13; text: qsTr("Arrange In-game…"); enabled: Ovcp.connected; onClicked: { GameTypes.arrange() } }
                    BusAdd { named: "gt"; height: 32 } }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("A shortcut not shown is left out of In-game and the Stream Deck, and keeps its songs. Double-click a shortcut to set it up, drag it to move it, also to another bus. Its songs are added in the Set list.") }
            }
        }
    }

    LaneRemove { id: going; anchors.fill: parent; z: 200; onClosed: v.forceActiveFocus() }
    LaneDialog { id: setup; anchors.fill: parent; z: 200; onClosed: v.forceActiveFocus() }
    LaneMenu { id: menu; renames: false; onEdit: addr => setup.openEdit(addr); onRemove: addr => going.open(addr) }
}
