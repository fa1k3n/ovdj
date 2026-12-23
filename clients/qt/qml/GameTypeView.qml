import QtQuick
import QtQuick.Dialogs
import Puckspin.Core

// Game type (#49, #65, #88): the pads of a game and the songs loaded on them, as a file on this computer (a preset,
// such as "F14 - Brinken"). One Load button lists the presets; Save and Save as write them. Left: the pads and the
// sound effects, shown or not, in order, new ones; right: the pad picked: its name, look, how it plays, its songs.
Item {
    id: v
    objectName: "view-gametype"
    readonly property var p: GameTypes.preview
    readonly property var pads: RcpViews.lanes.filter(l => !l.pad)
    readonly property var sounds: RcpViews.lanes.filter(l => l.pad)
    property string sel: ""
    readonly property var noPad: ({addr: "", name: "", icon: "music", color: "#839496", show: true, total: 0})
    readonly property var pad: RcpViews.lanes.find(l => l.addr === sel) || pads[0] || sounds[0] || null
    // "", "load" (the presets) or "save" (Save as)
    property string open: ""
    property bool taken: false
    property bool armRemove: false
    Timer { id: disarm; interval: 4000; onTriggered: v.armRemove = false }
    onSelChanged: armRemove = false
    readonly property var colors: ["#cb4b16", "#d9822b", "#b58900", "#859900", "#2aa198", "#268bd2", "#6c71c4", "#d33682", "#839496"]
    readonly property var icons: ["net", "puck", "whistle", "bolt", "burst", "flag", "clock", "pause", "loop", "music", "crowd", "mic", "horn", "drum", "bell", "trophy", "swap", "star"]

    // the name typed so far is sent: at Enter, when the field loses the focus, and before anything else is pressed here
    function commitName() {
        const of = name.of, text = name.text.trim()
        if (!of || !text) return
        const l = RcpViews.lanes.find(x => x.addr === of)
        if (l && text !== l.name && text !== name.sent) { name.sent = text; GameTypes.rename(of, text) }
    }
    function pick(addr) { commitName(); sel = addr }

    Component.onCompleted: Venues.looking = true
    Component.onDestruction: Venues.looking = false
    function openLoad() { GameTypes.readPresets(); open = open === "load" ? "" : "load" }
    Connections {
        target: GameTypes
        function onAdded(addr) { v.pick(addr); name.forceActiveFocus(); name.selectAll() }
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
        width: Math.round(parent.width * 0.56); height: parent.height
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
                Btn { objectName: "gt-save"; size: 13; text: qsTr("Save"); enabled: GameTypes.file !== ""; onClicked: { v.commitName(); GameTypes.save() } }
                Btn { objectName: "gt-saveas"; size: 13; text: qsTr("Save as…"); enabled: RcpViews.lanes.length > 0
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
                                  onClicked: { v.commitName(); v.taken = !GameTypes.saveAs(asName.text, v.taken) } } }
                        Txt { width: parent.width; px: 12; color: v.taken ? Rink.warn : Rink.mute
                              text: v.taken ? qsTr("There is a game type with this name already.") : qsTr("Saved in %1").arg(GameTypes.folder) }
                        // to another computer: the venue's, or from it
                        Flow { width: parent.width; spacing: 8; visible: Venues.sticks.length > 0
                            Repeater { model: Venues.sticks
                                Btn { required property var modelData
                                      required property int index
                                      objectName: "gt-save-stick-" + index; height: 32; size: 13; text: qsTr("Save to %1").arg(modelData.name); enabled: asName.text.trim() !== ""
                                      onClicked: { v.commitName(); GameTypes.saveCopy(asName.text, modelData.path) } } } }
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
                                      text: qsTr("%1 shortcuts · %2 songs").arg(modelData.pads + modelData.sounds).arg(modelData.songs) }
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
                                LaneChip { required property var modelData; name: modelData.name; icon: modelData.icon; tint: modelData.color; pad: modelData.pad; added: true } } }
                        Txt { visible: v.p.kind === "preview" && (v.p.gone || []).length > 0; u: true; px: 11; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("Gone") }
                        Flow { visible: v.p.kind === "preview" && (v.p.gone || []).length > 0; width: parent.width; spacing: 8
                            Repeater { model: v.p.gone || []
                                LaneChip { required property var modelData; name: modelData.name; icon: modelData.icon; tint: modelData.color; pad: modelData.pad; gone: true } } }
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

                // the pads
                Item { width: parent.width; height: 18
                    Txt { text: qsTr("Shortcuts"); u: true; px: 12; font.weight: Font.DemiBold; color: Rink.mute }
                    Txt { anchors.right: parent.right; anchors.rightMargin: 4; text: qsTr("Shown"); px: 12; color: Rink.mute } }
                Column { width: parent.width; spacing: 2
                    Repeater { model: Rows { of: v.pads.length } // by place: a change of the pads never rebuilds the rows, so a drag goes on
                        GameTypePadRow { required index; width: col.width; pad: v.pads[index] || v.noPad; count: v.pads.length
                                         selected: !!v.pad && v.pad.addr === pad.addr; onPicked: v.pick(pad.addr) } } }
                Row { spacing: 8
                    Btn { objectName: "gt-addpad"; height: 32; size: 13; text: qsTr("+ Add shortcut"); enabled: Rcp.connected; onClicked: GameTypes.addPad(false) }
                    Btn { objectName: "gt-arrange"; height: 32; size: 13; text: qsTr("Arrange In-game…"); enabled: Rcp.connected; onClicked: { v.commitName(); GameTypes.arrange() } } }
                Item { width: parent.width; height: 18
                    Txt { text: qsTr("Sound effects"); u: true; px: 12; font.weight: Font.DemiBold; color: Rink.mute }
                    Txt { anchors.right: parent.right; anchors.rightMargin: 4; text: qsTr("One sound each"); px: 12; color: Rink.mute } }
                Column { width: parent.width; spacing: 2
                    Repeater { model: Rows { of: v.sounds.length } // by place: a change of the pads never rebuilds the rows, so a drag goes on
                        GameTypePadRow { required index; width: col.width; pad: v.sounds[index] || v.noPad; count: v.sounds.length
                                         selected: !!v.pad && v.pad.addr === pad.addr; onPicked: v.pick(pad.addr) } } }
                Btn { objectName: "gt-addsound"; height: 32; size: 13; text: qsTr("+ Add sound effect"); enabled: Rcp.connected; onClicked: GameTypes.addPad(true) }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("A shortcut not shown is left out of In-game and the Stream Deck, and keeps its songs. Drag a shortcut to move it.") }
            }
        }
    }

    // ---------- right: the pad picked ----------
    Panel {
        id: padPanel
        anchors.left: padsPanel.right; anchors.leftMargin: 14; anchors.right: parent.right
        height: parent.height
        title: v.pad && v.pad.pad ? qsTr("Sound effect") : qsTr("Shortcut")
        accent: v.pad ? Rink.lane(v.pad.color) : Rink.acc
        Txt { visible: !v.pad; text: qsTr("No shortcuts yet: load a game type, or add a shortcut."); color: Rink.mute; px: 13 }
        Flickable {
            anchors.fill: parent
            visible: !!v.pad
            contentHeight: ed.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: ed
                width: parent.width
                spacing: 12
                readonly property string addr: v.pad ? v.pad.addr : ""
                readonly property string padName: v.pad ? v.pad.name : ""
                // the field follows the pad unless it is being typed in
                onAddrChanged: { name.of = addr; name.sent = ""; name.text = padName }
                onPadNameChanged: if (!name.activeFocus) name.text = padName
                Row { width: parent.width; spacing: 10
                    Rectangle { width: 40; height: 40; radius: 8; color: Rink.mix(padPanel.accent, Rink.panel, 0.25)
                        RcpIcon { anchors.centerIn: parent; name: v.pad ? v.pad.icon : "music"; size: 26; color: padPanel.accent } }
                    Field { id: name; objectName: "gt-name"; width: parent.width - 50; maximumLength: 60
                            // the pad whose name is in the field, and what was sent of it last
                            property string of: ""
                            property string sent: ""
                            onActiveFocusChanged: if (activeFocus) sent = ""; else { v.commitName(); if (!text.trim()) text = ed.padName }
                            onAccepted: v.commitName() } }
                Txt { text: qsTr("Colour"); px: 12; color: Rink.mute }
                Flow { width: parent.width; spacing: 9
                    Repeater { model: v.colors
                        Rectangle { required property string modelData
                            objectName: "gt-color-" + modelData.slice(1)
                            width: 28; height: 28; radius: 14; color: modelData
                            border.width: !!v.pad && v.pad.color === modelData ? 3 : 0; border.color: Rink.strong
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { v.commitName(); GameTypes.setColor(ed.addr, modelData) } } } } }
                Txt { text: qsTr("Icon"); px: 12; color: Rink.mute }
                Flow { width: parent.width; spacing: 6
                    Repeater { model: v.icons
                        Rectangle { required property string modelData
                            readonly property bool on: !!v.pad && v.pad.icon === modelData
                            objectName: "gt-icon-" + modelData
                            width: 34; height: 34; radius: 7; color: on ? Rink.mix(padPanel.accent, Rink.panel, 0.35) : Rink.panel2
                            RcpIcon { anchors.centerIn: parent; name: modelData; size: 20; color: parent.on ? Rink.strong : Rink.ink }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { v.commitName(); GameTypes.setIcon(ed.addr, modelData) } } } } }

                // how it plays (a sound effect just plays its sound)
                Column {
                    visible: !!v.pad && !v.pad.pad
                    width: parent.width; spacing: 10
                    HandOverSetup { id: goes; width: parent.width; addr: v.pad ? v.pad.addr : ""; named: "gt" }
                    // one that goes over to another does that at the end of its song
                    Txt { visible: !goes.then; text: qsTr("When a song ends"); px: 12; color: Rink.mute }
                    Row { visible: !goes.then; spacing: 8
                        Btn { objectName: "gt-auto-off"; height: 32; size: 13; text: qsTr("Stop"); kind: v.pad && !v.pad.auto ? "acc" : ""; onClicked: { v.commitName(); GameTypes.setFlag(ed.addr, "AUTO", false) } }
                        Btn { objectName: "gt-auto-on"; height: 32; size: 13; text: qsTr("Play the next"); kind: v.pad && v.pad.auto ? "acc" : ""; onClicked: { v.commitName(); GameTypes.setFlag(ed.addr, "AUTO", true) } } }
                    Row { visible: !!v.pad && v.pad.auto && !goes.then; spacing: 8
                        Txt { text: qsTr("Fade"); px: 13; width: 40; anchors.verticalCenter: parent.verticalCenter }
                        Repeater { model: [0, 1000, 2000, 4000]
                            Btn { required property int modelData
                                  objectName: "gt-mix-" + modelData; height: 30; size: 13; text: modelData ? qsTr("%1 s").arg(modelData / 1000) : qsTr("None")
                                  kind: v.pad && v.pad.mix === modelData ? "acc" : ""; onClicked: { v.commitName(); GameTypes.setMix(ed.addr, modelData) } } } }
                    // the shape of that fade (#91), or of the crossfade of a hand-over
                    Row { visible: goes.then ? !goes.then.beat && goes.then.n > 0 : !!v.pad && v.pad.auto && v.pad.mix > 0; spacing: 8
                        Item { width: 40; height: 1 }
                        Btn { objectName: "gt-fade-smooth"; height: 30; size: 13; text: qsTr("Smooth"); kind: v.pad && v.pad.shape !== "cut" ? "acc" : ""; onClicked: { v.commitName(); GameTypes.setCut(ed.addr, v.pad.mix, false) } }
                        Btn { objectName: "gt-fade-cut"; height: 30; size: 13; text: qsTr("Next at full at once"); kind: v.pad && v.pad.shape === "cut" ? "acc" : ""; onClicked: { v.commitName(); GameTypes.setCut(ed.addr, v.pad.mix, true) } } }
                    Toggle { objectName: "gt-loop"; on: !!v.pad && v.pad.loop; text: qsTr("Start over after the last song"); onToggled: GameTypes.setFlag(ed.addr, "LOOP", !v.pad.loop) }
                    Toggle { objectName: "gt-shuffle"; on: !!v.pad && !!v.pad.shuffle; text: qsTr("Songs in a random order"); onToggled: GameTypes.setFlag(ed.addr, "SHUFFLE", !v.pad.shuffle) }
                    Toggle { objectName: "gt-hold"; on: !!v.pad && !!v.pad.hold; text: qsTr("Stop pauses the song: the next press goes on from there"); onToggled: GameTypes.setFlag(ed.addr, "HOLD", !v.pad.hold) }
                    Toggle { objectName: "gt-resume"; on: !!v.pad && v.pad.resume; text: qsTr("Come back after another shortcut has played"); onToggled: GameTypes.setFlag(ed.addr, "RESUME", !v.pad.resume) }
                }

                // its songs
                Item { width: parent.width; height: 18
                    Txt { text: v.pad && v.pad.pad ? qsTr("Its sound") : qsTr("Songs loaded with this shortcut"); px: 12; color: Rink.mute } }
                Field { id: find; objectName: "gt-find"; width: parent.width; placeholderText: qsTr("Search the music folder, or paste a Spotify link")
                        readonly property bool link: /^(http|spotify:)/i.test(text.trim())
                        onAccepted: {
                            const hit = link ? null : RcpViews.findSongs(text, 1)[0]
                            if (RcpViews.add(ed.addr, hit ? hit.clip : text)) text = ""
                        } }
                Column { width: parent.width; visible: found.count > 0
                    Repeater { id: found; model: find.link || find.text.trim().length < 2 ? [] : (Rcp.connected, RcpViews.findSongs(find.text, 6))
                        Rectangle { required property var modelData; required property int index
                            objectName: "gt-found-" + index
                            property string text: modelData.title
                            width: ed.width; height: 32; radius: Rink.radius / 2; color: fm.containsMouse ? Rink.line : Rink.panel2
                            Txt { x: 10; width: parent.width - 90; anchors.verticalCenter: parent.verticalCenter; text: "+ " + modelData.title; px: 13; color: Rink.strong }
                            Txt { anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; text: modelData.length ? Util.fmt(modelData.length) : ""; px: 12; num: true; color: Rink.mute }
                            MouseArea { id: fm; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { RcpViews.add(ed.addr, modelData.clip); find.text = "" } } } } }
                Column { width: parent.width
                    Repeater { model: v.pad ? v.pad.songs : []
                        Item { required property var modelData; required property int index
                            objectName: "gt-song-" + index
                            property string text: modelData.title
                            width: ed.width; height: 34
                            Txt { width: parent.width - 130; anchors.verticalCenter: parent.verticalCenter; px: 13
                                  text: modelData.title + (modelData.missing ? " · " + qsTr("missing") : modelData.st === "x" ? " · " + qsTr("played") : ""); color: modelData.missing || modelData.st === "x" ? Rink.mute : Rink.strong }
                            Txt { anchors.right: parent.right; anchors.rightMargin: 42; anchors.verticalCenter: parent.verticalCenter; px: 12; color: Rink.mute; text: qsTr("from %1").arg(Util.fmt(modelData.start)) }
                            Btn { objectName: "gt-song-" + index + "-remove"; visible: modelData.entry > 0; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; height: 28; size: 12; text: "✕"
                                  onClicked: RcpViews.removeSong(ed.addr, modelData.entry) }
                            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Rink.line } } } }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("Their order and parts are set in the Set list, a song's own in and out in Media. A played song can be removed after New game.") }
                Btn { objectName: "gt-remove"; height: 34; size: 13; kind: v.armRemove ? "red" : ""
                      text: v.armRemove ? qsTr("Click again: remove %1 and its songs").arg(ed.padName) : qsTr("Remove shortcut")
                      onClicked: { if (!v.armRemove) { v.armRemove = true; disarm.restart(); return } v.armRemove = false; GameTypes.removePad(ed.addr) } }
            }
        }
    }
}
