import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import Ovdj.Core

// Setup, in tabs (#140, DC-85): a few panels that belong together in each. Server: where the OVCP server is. Sound: equally loud songs
// (#109), the music's level during announcements (#108), a lost output (#60). Game: what feeds the match (#77, #191). Venues: a venue's songs, saved for
// planning at home (#177) and read there (#178). Then the Stream Deck, the Spotify login through the server, and the look. Admin (#232): only on an admin's screen.
Item {
    id: v
    objectName: "view-settings"
    readonly property var sp: OvcpViews.spotify
    Connections {
        target: OvcpViews
        function onChanged() { if (v.sp.state !== "login") paste.text = "" }
    }
    // the tabs, and what is wrong in each: a dot. What only the server knows is not guessed at while it is away.
    readonly property bool up: Ovcp.connected
    readonly property var tabs: [
        { is: "server", name: qsTr("Server"), wrong: !up || Ovcp.access === "none" },
        { is: "sound", name: qsTr("Sound"), wrong: up && (!!OvcpGame.sound.bad || OvcpGame.headphones.ok === false || DeskSound.error !== "" || DeskSound.voiceError !== "") },
        { is: "game", name: qsTr("Game"), wrong: up && (!!OvcpViews.ovr.gametimeWarn || !!OvcpViews.ovr.matchdataWarn) },
        { is: "venues", name: qsTr("Venues"), wrong: up && !!Venues.planned.old },
        { is: "deck", name: qsTr("Stream Deck"), wrong: AppSettings.deck && (!!StreamDeck.error || !StreamDeck.deckConnected) },
        { is: "controller", name: qsTr("Controller"), wrong: AppSettings.controller && !Controller.plugged },
        { is: "shuttle", name: qsTr("ShuttlePRO"), wrong: AppSettings.shuttle && !Shuttle.plugged },
        { is: "spotify", name: qsTr("Spotify"), wrong: up && sp.state === "error" },
        { is: "look", name: qsTr("Look"), wrong: false }]
        // only on an admin's screen, and no other says that there is one (#232); the dot: a private session
        .concat(Admin.on ? [{ is: "admin", name: qsTr("Admin"), wrong: Admin.closed }] : [])
    readonly property string tab: AppSettings.setupTab === "admin" && !Admin.on ? "server" : AppSettings.setupTab
    onTabChanged: flick.contentY = 0
    function step(by) {
        const to = tabs[tabs.findIndex(t => t.is === tab) + by]
        if (to) { AppSettings.setupTab = to.is; names.itemAt(tabs.indexOf(to)).forceActiveFocus() }
    }
    Rectangle { y: 43; width: parent.width; height: 1; color: Rink.line }
    Row {
        id: bar
        spacing: 4
        Repeater {
            id: names
            model: v.tabs.map(t => t.is)
            Item {
                id: one
                required property string modelData
                required property int index
                readonly property var t: v.tabs[index]
                readonly property bool on: v.tab === modelData
                property string text: t.name
                objectName: "setup-tab-" + modelData
                width: word.implicitWidth + 40; height: 44
                activeFocusOnTab: true
                Keys.onRightPressed: v.step(1)
                Keys.onLeftPressed: v.step(-1)
                Keys.onReturnPressed: AppSettings.setupTab = modelData
                Keys.onSpacePressed: AppSettings.setupTab = modelData
                Rectangle { anchors.fill: parent; anchors.margins: 3; radius: 6; color: "transparent"; border.width: 2; border.color: Rink.acc; visible: one.activeFocus }
                Txt { id: word; x: 20; height: 42; text: one.text; px: 15; font.weight: Font.DemiBold; color: one.on || over.containsMouse ? Rink.strong : Rink.mute }
                Rectangle { objectName: "setup-wrong-" + one.modelData; visible: one.t.wrong; anchors.left: word.right; anchors.leftMargin: 6; y: 17; width: 8; height: 8; radius: 4
                            color: one.modelData === "server" || one.modelData === "sound" ? Rink.danger : Rink.warn }
                Rectangle { visible: one.on; y: 41; width: parent.width; height: 3; radius: 1.5; color: Rink.acc }
                MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: AppSettings.setupTab = one.modelData }
            }
        }
    }
    // a tab's panels; the others stay as they are, with what is typed in them
    component Tab: Column {
        property string is
        objectName: "setup-" + is
        visible: v.tab === is
        width: parent.width
        spacing: 14
    }
    Flickable {
    id: flick
    anchors.fill: parent
    anchors.topMargin: 60
    contentHeight: col.height
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    Column {
        id: col
        width: Math.min(parent.width, 820)
        spacing: 14
        Tab { is: "server"
        Panel {
            width: parent.width; height: serverCol.height + 60
            title: qsTr("Server")
            accent: Rink.blue
            Column {
                id: serverCol
                width: parent.width; spacing: 10
                Row { width: parent.width; spacing: 8
                    Field { id: url; objectName: "server-url"; width: parent.width - connectBtn.width - 8; text: Ovcp.address; onAccepted: connectBtn.clicked() }
                    Btn { id: connectBtn; objectName: "btn-connect"; height: 40; kind: "acc"; text: qsTr("Connect")
                          onClicked: {
                              if (!AppSettings.ovcpValid(url.text)) { OvcpViews.toast(qsTr("Not a server address: a host, or host:port")); return }
                              const before = Ovcp.address
                              AppSettings.ovcpAddress = url.text
                              if (Ovcp.address === before && !Ovcp.connected) OvcpViews.toast(qsTr("Trying again…"))
                              url.text = Ovcp.address
                          } } }
                Txt { objectName: "server-status"; px: 13; color: Ovcp.connected && Ovcp.access !== "none" ? Rink.ok : Rink.warn
                      text: Ovcp.connected ? (Ovcp.access === "none" ? qsTr("Reached %1, which does not know this computer yet") : Ovcp.access === "readonly" ? qsTr("Connected to %1, to look only") : qsTr("Connected to %1")).arg(Ovcp.address) : qsTr("Connecting to %1 …").arg(Ovcp.address) }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("The computer that plays the music. A host name such as nuc.local is enough; the port 5270 is added.") }
            }
        }
        // a server on another computer lets this one in once it is paired (#208)
        Panel {
            objectName: "pair-panel"
            visible: Ovcp.access !== ""
            width: parent.width; height: pairCol.height + 60
            title: Ovcp.access === "none" ? qsTr("Pair this computer") : qsTr("Paired computers")
            accent: Ovcp.access === "none" ? Rink.warn : Rink.blue
            Column {
                id: pairCol
                width: parent.width; spacing: 10
                Row { visible: Ovcp.access === "none"; spacing: 8
                    Field { id: pin; objectName: "pair-pin"; width: 160; placeholderText: qsTr("PIN, 6 digits"); inputMethodHints: Qt.ImhDigitsOnly; maximumLength: 7
                            onAccepted: pairBtn.clicked()
                            Connections { target: Ovcp; function onAccessChanged() { if (Ovcp.access !== "none") pin.text = "" } } }
                    Btn { id: pairBtn; objectName: "pair-go"; height: 40; kind: "acc"; text: qsTr("Pair"); onClicked: Ovcp.pair(pin.text) } }
                Txt { objectName: "pair-error"; visible: Ovcp.access === "none" && text !== ""; px: 13; color: Rink.danger; text: Ovcp.pairError }
                Txt { visible: Ovcp.access === "none"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("The PIN is on a screen that is paired already: here in %1, or on the web screen's menu under Pair another screen. It is also in the server's log. This is done once.").arg(Names.desktop) }
                Row { visible: Ovcp.access !== "none"; spacing: 8
                    Btn { objectName: "pair-show"; visible: Ovcp.access === "full"; height: 32; text: Ovcp.pin.minutes ? qsTr("Hide the PIN") : qsTr("Pair another screen")
                          onClicked: Ovcp.pin.minutes ? Ovcp.hidePin() : Ovcp.askPin() }
                    Btn { objectName: "pair-forget"; visible: Ovcp.paired; height: 32; text: qsTr("Forget this computer"); onClicked: Ovcp.unpair() } }
                Txt { objectName: "pair-shown"; visible: !!Ovcp.pin.pin; px: 30; num: true; font.weight: Font.Bold; color: Rink.strong; text: Ovcp.pin.pin || "" }
                Txt { visible: !!Ovcp.pin.minutes; px: 13; color: Rink.ink; elide: Text.ElideNone
                      text: Ovcp.pin.pin ? qsTr("Type it on the new screen within %1 min. It is good for one screen.").arg(Ovcp.pin.minutes)
                                        : qsTr("Pairing is closed after wrong PINs. A new PIN in %1 min.").arg(Ovcp.pin.minutes) }
                Txt { visible: Ovcp.access !== "none"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("A computer, tablet or phone other than the server's own is let in once it has given the PIN.") }
            }
        }
        }
        Tab { is: "admin"
        AdminPanels { width: parent.width; open: v.visible && v.tab === "admin" }
        }
        Tab { is: "shuttle"
        ShuttlePanels { width: parent.width; open: v.visible && v.tab === "shuttle" }
        }
        Tab { is: "controller"
        ControllerPanels { width: parent.width; open: v.visible && v.tab === "controller" }
        }
        Tab { is: "game"
        OvrGamePanel { width: parent.width }
        }
        Tab { is: "venues"
        // the songs this venue holds, saved for a DJ who plans at home (#177)
        Panel {
            objectName: "venue-panel"
            width: parent.width; height: venueCol.height + 60
            title: qsTr("At the venue: songs for planning at home")
            accent: Rink.acc
            Column {
                id: venueCol
                property string done: ""
                width: parent.width; spacing: 10
                // sticks are looked for while the tab is open
                readonly property bool open: v.tab === "venues"
                onOpenChanged: Venues.looking = open
                Component.onCompleted: Venues.looking = open
                Component.onDestruction: Venues.looking = false
                Connections {
                    target: Venues
                    function onSaved(path, songs) {
                        const stick = Venues.sticks.find(s => path.startsWith(s.path + "/"))
                        venueCol.done = stick ? qsTr("Saved %1 songs to %2. Eject it before you pull it out.").arg(songs).arg(stick.name) : qsTr("Saved %1 songs: %2").arg(songs).arg(path)
                    }
                }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute
                      text: qsTr("Saves a list of the songs on the server to a USB stick, so that a DJ can plan a game at home with them. The songs themselves are not copied, and nothing from Spotify is in the list.") }
                Field { id: venueName; objectName: "venue-name"; width: Math.min(420, parent.width); maximumLength: 60; text: Venues.venue; placeholderText: qsTr("The venue's name") }
                Flow { width: parent.width; spacing: 8
                    Repeater {
                        model: Venues.sticks
                        Btn { required property var modelData
                              required property int index
                              objectName: "venue-save-" + index; kind: "acc"; text: qsTr("Save to %1").arg(modelData.name)
                              enabled: Ovcp.connected && venueName.text.trim() !== ""
                              onClicked: { venueCol.done = ""; Venues.save(venueName.text, modelData.path) } } }
                    Btn { objectName: "venue-save-as"; text: qsTr("Save somewhere else…"); enabled: Ovcp.connected && venueName.text.trim() !== ""
                          onClicked: { venueCol.done = ""; saveDlg.selectedFile = Util.fileUrl(GameTypes.folder + "/" + Venues.fileName(venueName.text)); saveDlg.open() } } }
                Txt { objectName: "venue-note"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: venueCol.done ? Rink.ok : Rink.mute
                      text: venueCol.done || (Venues.sticks.length ? "" : qsTr("Plug in a USB stick and it shows here.")); visible: text !== "" }
            }
            FileDialog {
                id: saveDlg
                title: qsTr("Save the list of songs")
                fileMode: FileDialog.SaveFile
                defaultSuffix: "json"
                nameFilters: [qsTr("Song lists (*.json)")]
                onAccepted: Venues.save(venueName.text, selectedFile)
            }
        }
        // the venues planned for: their lists, read at home (#178)
        Panel {
            objectName: "venues-panel"
            width: parent.width; height: venuesCol.height + 60
            title: qsTr("Venues you plan for")
            accent: Rink.acc
            Column {
                id: venuesCol
                property string sure: "" // the venue whose list goes at the next press
                width: parent.width; spacing: 10
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute
                      text: qsTr("Read the list a venue saved for you: its songs then show in Media and the Set list, and songs it does not have are marked. A new list takes the place of the venue's old one.") }
                Repeater {
                    model: Venues.lists
                    Rectangle {
                        id: at
                        required property var modelData
                        required property int index
                        objectName: "venue-at-" + index
                        property string text: modelData.venue
                        width: venuesCol.width; height: 52; radius: Rink.radius; color: Rink.panel2; border.width: 1; border.color: modelData.using ? Rink.acc : Rink.line
                        Column { x: 12; width: parent.width - acts.width - 36; anchors.verticalCenter: parent.verticalCenter
                            Txt { width: parent.width; text: at.modelData.venue; px: 15; font.weight: Font.DemiBold; color: Rink.strong }
                            Txt { objectName: at.objectName + "-age"; width: parent.width; px: 12; color: at.modelData.old ? Rink.warn : Rink.mute
                                  text: (at.modelData.songs === 1 ? qsTr("1 song") : qsTr("%1 songs").arg(at.modelData.songs)) + " · " + at.modelData.age + (at.modelData.old ? " · " + qsTr("ask for a new one") : "") } }
                        Row { id: acts; anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; spacing: 8
                            Btn { objectName: at.objectName + "-use"; height: 32; size: 13; kind: at.modelData.using ? "acc" : ""; text: at.modelData.using ? qsTr("Planning for it") : qsTr("Plan for it")
                                  onClicked: Venues.use(at.modelData.using ? "" : at.modelData.venue) }
                            Btn { objectName: at.objectName + "-remove"; height: 32; size: 13; kind: venuesCol.sure === at.modelData.venue ? "red" : ""; text: venuesCol.sure === at.modelData.venue ? qsTr("Take it away?") : qsTr("Remove")
                                  onClicked: { if (venuesCol.sure === at.modelData.venue) { venuesCol.sure = ""; Venues.remove(at.modelData.venue) } else venuesCol.sure = at.modelData.venue } } }
                    }
                }
                Flow { width: parent.width; spacing: 8
                    Repeater {
                        model: Venues.files
                        Btn { required property var modelData
                              required property int index
                              objectName: "venue-read-" + index; kind: "acc"; text: qsTr("Read %1").arg(modelData.name); enabled: Ovcp.connected
                              onClicked: Venues.read(modelData.path) } }
                    Btn { objectName: "venue-read-other"; text: qsTr("Read another file…"); enabled: Ovcp.connected; onClicked: { readDlg.currentFolder = Util.fileUrl(GameTypes.folder); readDlg.open() } } }
            }
            FileDialog {
                id: readDlg
                title: qsTr("Read a venue's list of songs")
                nameFilters: [qsTr("Song lists (*.json)")]
                onAccepted: Venues.read(selectedFile)
            }
        }
        }
        Tab { is: "sound"
        // the songs made equally loud (DC-63)
        Panel {
            width: parent.width; height: loudCol.height + 60
            title: qsTr("Equally loud songs")
            accent: Rink.acc
            Column {
                id: loudCol
                readonly property var got: OvcpGame.loudnessMeasured
                readonly property bool measuring: got.of !== undefined && got.measured < got.of
                width: parent.width; spacing: 10
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute
                      text: qsTr("Loud songs are lowered and quiet ones raised, so that you need not touch the volume between them. It holds from the next song that starts. Only for your own files: Spotify's rules do not let its songs be measured.") }
                Row { spacing: 18
                    Toggle { objectName: "toggle-loudness"; on: OvcpGame.loudnessOn; text: on ? qsTr("On") : qsTr("Off"); onToggled: OvcpGame.loudnessOn = !OvcpGame.loudnessOn }
                    Slider {
                        id: loud
                        objectName: "loudness-level"
                        height: 30; width: 260; opacity: OvcpGame.loudnessOn ? 1 : .5
                        from: -24; to: -10; stepSize: 1; snapMode: Slider.SnapAlways
                        value: OvcpGame.loudness
                        onMoved: OvcpGame.loudness = value
                        background: Rectangle {
                            x: loud.leftPadding; y: loud.topPadding + loud.availableHeight / 2 - 1
                            width: loud.availableWidth; height: 2; radius: 1; color: Rink.mix(Rink.mute, Rink.panel, .5)
                            Rectangle { width: loud.visualPosition * parent.width; height: 2; color: Rink.acc }
                        }
                        handle: Rectangle {
                            x: loud.leftPadding + loud.visualPosition * (loud.availableWidth - width)
                            y: loud.topPadding + loud.availableHeight / 2 - height / 2
                            width: 16; height: 16; radius: 8; color: Rink.acc
                        }
                    }
                    Txt { objectName: "loudness-text"; height: 30; px: 15; num: true; font.weight: Font.Bold; color: Rink.strong; text: qsTr("%1 LUFS").arg(OvcpGame.loudness) }
                }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("−18 suits most songs: turn the amplifier up instead. Higher is louder, but quiet songs may then not reach it, since they are never raised so far that they distort.") }
                Column { width: parent.width; spacing: 6; visible: loudCol.got.of !== undefined
                    Txt { objectName: "loudness-measured"; px: 13; color: loudCol.measuring ? Rink.ink : Rink.ok
                          text: loudCol.measuring ? qsTr("Measuring your songs: %1 of %2 ready").arg(loudCol.got.measured).arg(loudCol.got.of)
                              : loudCol.got.of ? qsTr("All %1 songs are measured").arg(loudCol.got.of) : qsTr("No songs in the music folder yet") }
                    Rectangle { objectName: "loudness-progress"; visible: loudCol.measuring; width: Math.min(400, parent.width); height: 6; radius: 3; color: Rink.mix(Rink.mute, Rink.panel, .3)
                        Rectangle { width: parent.width * loudCol.got.measured / Math.max(1, loudCol.got.of || 1); height: parent.height; radius: 3; color: Rink.acc } }
                }
            }
        }
        // how far Announce lowers the music, here and on the deck
        Panel {
            width: parent.width; height: annCol.height + 60
            title: qsTr("Announcements")
            accent: Rink.acc
            Column {
                id: annCol
                width: parent.width; spacing: 8
                Row { width: parent.width; spacing: 14
                    Txt { id: says; height: 30; px: 14; text: qsTr("Music during announcements") }
                    Slider {
                        id: duck
                        objectName: "announce-level"
                        height: 30; width: Math.min(320, parent.width - says.width - 90)
                        from: 0; to: 60; stepSize: 5; snapMode: Slider.SnapAlways
                        value: OvcpGame.duck
                        onMoved: OvcpGame.duck = value
                        background: Rectangle {
                            x: duck.leftPadding; y: duck.topPadding + duck.availableHeight / 2 - 1
                            width: duck.availableWidth; height: 2; radius: 1; color: Rink.mix(Rink.mute, Rink.panel, .5)
                            Rectangle { width: duck.visualPosition * parent.width; height: 2; color: Rink.acc }
                        }
                        handle: Rectangle {
                            x: duck.leftPadding + duck.visualPosition * (duck.availableWidth - width)
                            y: duck.topPadding + duck.availableHeight / 2 - height / 2
                            width: 16; height: 16; radius: 8; color: Rink.acc
                        }
                    }
                    Txt { objectName: "announce-level-text"; height: 30; px: 15; num: true; font.weight: Font.Bold; color: Rink.strong; text: OvcpGame.duck + " %" } }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("How loud the music stays while Announce is on, in In-game and on the Stream Deck.") }
            }
        }
        // this computer's microphone, to the arena (#158)
        Panel {
            objectName: "mic-panel"
            width: parent.width; height: micCol.height + 60
            title: qsTr("Microphone")
            accent: Rink.acc
            Column {
                id: micCol
                readonly property bool on: DeskSound.voiceOffered && AppSettings.micOn
                readonly property var arenas: OvcpGame.arenaChannels
                width: parent.width; spacing: 8
                Row { spacing: 14
                    visible: DeskSound.voiceOffered
                    Toggle { objectName: "toggle-mic"; anchors.verticalCenter: parent.verticalCenter; on: AppSettings.micOn; text: qsTr("Talk to the arena from this computer")
                             onToggled: { AppSettings.micOn = !AppSettings.micOn; DeskSound.lookUp() } }
                    Txt { objectName: "mic-state"; anchors.verticalCenter: parent.verticalCenter; visible: micCol.on; px: 13
                          color: DeskSound.voiceError ? Rink.danger : DeskSound.voiceState === "connecting" ? Rink.warn : Rink.ok
                          text: DeskSound.voiceError || (DeskSound.voiceState === "connecting" ? qsTr("Connecting …") : DeskSound.voiceState === "talking" ? qsTr("The arena hears you") : qsTr("Ready")) } }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: !v.up ? qsTr("Not connected to the server") : !DeskSound.voiceOffered ? qsTr("This server plays no sound of its own, so it takes no voice either.")
                          : qsTr("Hold Announce, here or on the Stream Deck, and speak: the music goes down and the arena hears you until you let go. The microphone is off otherwise.") }
                Column {
                    visible: micCol.on
                    width: parent.width; spacing: 8
                    onVisibleChanged: if (visible) DeskSound.lookUp()
                    Flow { width: parent.width; spacing: 8
                        Repeater {
                            model: DeskSound.microphones
                            Btn { required property var modelData; required property int index
                                  objectName: "mic-input-" + index; height: 32; text: modelData.name
                                  kind: AppSettings.micInput === modelData.id ? "acc" : ""
                                  onClicked: AppSettings.setMicInput(modelData.id, modelData.name) }
                        }
                    }
                    Flow { visible: micCol.arenas.length > 1; width: parent.width; spacing: 8
                        Txt { height: 32; px: 14; text: qsTr("Heard on") }
                        Repeater {
                            model: micCol.arenas
                            Btn { required property string modelData; required property int index
                                  objectName: "mic-channel-" + modelData; height: 32; text: qsTr("Bus %1").arg(modelData)
                                  kind: (AppSettings.micChannel || Number(micCol.arenas[0])) === Number(modelData) ? "acc" : ""
                                  onClicked: AppSettings.micChannel = Number(modelData) }
                        }
                    }
                    Row { spacing: 14
                        Btn { objectName: "mic-try"; text: qsTr("Hold to try"); height: 38
                              property bool down: false
                              MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                          onPressedChanged: { parent.down = pressed; DeskSound.tryMic(pressed) } } }
                        // -60 to 0 dB, with the mark of what is sent
                        Rectangle { id: meter; objectName: "mic-level"; property real level: DeskSound.micLevel; property bool open: DeskSound.micOpen
                                    anchors.verticalCenter: parent.verticalCenter; width: 260; height: 8; radius: 4; color: Rink.line
                                    function at(db) { return Math.max(0, Math.min(1, (db + 60) / 60)) * width }
                                    Rectangle { height: 8; radius: 4; color: meter.open ? Rink.ok : Rink.mute; width: meter.at(meter.level) }
                                    Rectangle { x: meter.at(AppSettings.micGate) - 1; y: -5; width: 2; height: 18; color: Rink.strong } }
                        Txt { anchors.verticalCenter: parent.verticalCenter; px: 12; color: Rink.mute; text: qsTr("Only what passes the mark is sent. The arena does not hear this.") } }
                    Grid { columns: 3; columnSpacing: 12; verticalItemAlignment: Grid.AlignVCenter
                        Txt { px: 14; text: qsTr("Louder") }
                        Slide { name: "mic-gain"; span: 220; step: .02; at: (AppSettings.micGain + 20) / 50; onTo: x => AppSettings.micGain = Math.round(x * 50 - 20) }
                        Txt { objectName: "mic-gain-text"; px: 14; num: true; text: (AppSettings.micGain > 0 ? "+" : "") + AppSettings.micGain + " dB" }
                        Txt { px: 14; text: qsTr("Sent from") }
                        Slide { name: "mic-gate"; span: 220; step: .02; at: (AppSettings.micGate + 70) / 60; onTo: x => AppSettings.micGate = Math.round(x * 60 - 70) }
                        Txt { objectName: "mic-gate-text"; px: 14; num: true; text: AppSettings.micGate + " dB" }
                    }
                }
            }
        }
        // the operator's own output (#90): set up on the server
        Panel {
            width: parent.width; height: earCol.height + 60
            title: qsTr("Headphones")
            accent: Rink.acc
            Column {
                id: earCol
                readonly property var hp: OvcpGame.headphones
                width: parent.width; spacing: 8
                Txt { objectName: "headphones-status"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14
                      color: !v.up || !earCol.hp.lane ? Rink.ink : !earCol.hp.ok ? Rink.danger : earCol.hp.heard ? Rink.ok : Rink.warn
                      text: !v.up ? qsTr("Not connected to the server") : !earCol.hp.lane ? qsTr("None set up") : earCol.hp.ok ? (earCol.hp.heard ? qsTr("Ready") : qsTr("Nobody hears them yet: turn them on here")) : qsTr("No sound: %1").arg(earCol.hp.error || qsTr("the output does not open")) }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: earCol.hp.lane ? qsTr("Turn on the headphones button at the top, or hold Headphones on the Stream Deck: what you press then is heard here, and not in the arena. PFL on a lane lets you hear what it plays before its fader.")
                                           : qsTr("You can listen to songs before the arena hears them, on this computer or on a second sound output of the server. Give the headphones outputs of their own in default.toml, under [pfl].") }
                // on this computer, over the network
                Column {
                    objectName: "listen-panel"
                    visible: DeskSound.offered
                    width: parent.width; spacing: 8
                    onVisibleChanged: if (visible) DeskSound.lookUp()
                    Row { spacing: 14
                        Toggle { objectName: "toggle-listen"; anchors.verticalCenter: parent.verticalCenter; on: AppSettings.listenHere; text: qsTr("On this computer")
                                 onToggled: AppSettings.listenHere = !AppSettings.listenHere }
                        Txt { objectName: "listen-state"; anchors.verticalCenter: parent.verticalCenter; visible: DeskSound.state !== "off"; px: 13
                              color: DeskSound.error ? Rink.danger : DeskSound.state === "on" ? Rink.ok : Rink.warn
                              text: DeskSound.error || (DeskSound.state === "on" ? qsTr("Connected") : qsTr("Connecting …")) }
                        // what comes, so that a silent song is not taken for a fault
                        Rectangle { objectName: "listen-level"; property real level: DeskSound.level; anchors.verticalCenter: parent.verticalCenter
                                    visible: DeskSound.state === "on" && !DeskSound.error; width: 120; height: 6; radius: 3; color: Rink.line
                                    Rectangle { height: 6; radius: 3; color: Rink.acc; width: parent.width * Math.min(1, Math.sqrt(parent.level)) } } }
                    Flow { visible: AppSettings.listenHere; width: parent.width; spacing: 8
                        Repeater {
                            model: DeskSound.outputs
                            Btn { required property var modelData; required property int index
                                  objectName: "listen-output-" + index; height: 32; text: modelData.name
                                  kind: AppSettings.listenOutput === modelData.id ? "acc" : ""
                                  onClicked: AppSettings.setListenOutput(modelData.id, modelData.name) } } }
                    Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                          text: (DeskSound.hears === "PFL" ? qsTr("The server mixes the headphones and sends them here, about a tenth of a second late.")
                                                              : qsTr("You hear what bus %1 plays in the arena, about a tenth of a second late.").arg(DeskSound.hears))
                                + " " + qsTr("Spotify is not sent: its rules do not allow it.") }
                }
            }
        }
        // a few songs of this computer's own (#404)
        Panel {
            id: local
            objectName: "local-panel"
            width: parent.width; height: localCol.height + 60
            title: qsTr("If the box is gone")
            accent: Rink.acc
            Column {
                id: localCol
                width: parent.width; spacing: 10
                onVisibleChanged: if (visible) DeskSound.lookUp()
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("Choose a few break songs and a goal song on this computer. When the box has been gone for a few seconds, this app offers to play them on this computer's own sound. For the arena to hear them, this computer must be connected to its loudspeakers.") }
                Flow { width: parent.width; spacing: 8
                    Txt { text: qsTr("Break songs"); width: 100; height: 32; verticalAlignment: Text.AlignVCenter }
                    Repeater {
                        model: LocalPlay.breaks
                        Btn { required property var modelData; required property int index
                              objectName: "local-song-" + index; height: 32
                              text: (modelData.missing ? qsTr("%1 (not there)").arg(modelData.name) : modelData.name) + "  ✕"
                              kind: modelData.missing ? "red" : ""
                              onClicked: LocalPlay.removeBreak(index) } }
                    Btn { objectName: "local-add"; height: 32; text: qsTr("Add songs…"); onClicked: breakDlg.open() } }
                Flow { width: parent.width; spacing: 8
                    Txt { text: qsTr("Goal song"); width: 100; height: 32; verticalAlignment: Text.AlignVCenter }
                    Btn { objectName: "local-goal-song"; visible: !!LocalPlay.goal.name; height: 32
                          text: (LocalPlay.goal.missing ? qsTr("%1 (not there)").arg(LocalPlay.goal.name) : LocalPlay.goal.name || "") + "  ✕"
                          kind: LocalPlay.goal.missing ? "red" : ""
                          onClicked: LocalPlay.setGoal("") }
                    Btn { objectName: "local-goal-choose"; height: 32; text: qsTr("Choose…"); onClicked: goalDlg.open() } }
                Flow { width: parent.width; spacing: 8; visible: LocalPlay.breaks.length > 0 || !!LocalPlay.goal.name
                    Txt { text: qsTr("Played on"); width: 100; height: 32; verticalAlignment: Text.AlignVCenter }
                    Repeater {
                        model: DeskSound.outputs
                        Btn { required property var modelData; required property int index
                              objectName: "local-output-" + index; height: 32; text: modelData.name
                              kind: AppSettings.localOutput === modelData.id ? "acc" : ""
                              onClicked: AppSettings.setLocalOutput(modelData.id, modelData.name) } }
                    Btn { objectName: "local-try"; height: 32; text: LocalPlay.plays ? qsTr("Stop") : qsTr("Try it")
                          onClicked: LocalPlay.plays ? LocalPlay.stop() : LocalPlay.breaks.length ? LocalPlay.playBreak() : LocalPlay.playGoal() } }
                Txt { objectName: "local-error"; visible: LocalPlay.error !== ""; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.danger; text: LocalPlay.error }
            }
            readonly property var kinds: [qsTr("Songs (%1)").arg("*.mp3 *.flac *.ogg *.oga *.wav *.m4a *.MP3 *.FLAC *.WAV *.M4A")]
            FileDialog { id: breakDlg; title: qsTr("Songs for the breaks"); fileMode: FileDialog.OpenFiles; nameFilters: local.kinds; onAccepted: LocalPlay.addBreaks(selectedFiles) }
            FileDialog { id: goalDlg; title: qsTr("The goal song"); nameFilters: local.kinds; onAccepted: LocalPlay.setGoal(selectedFile) }
        }
        Panel {
            width: parent.width; height: lostCol.height + 60
            title: qsTr("If the sound is lost")
            accent: Rink.acc
            Column {
                id: lostCol
                width: parent.width; spacing: 10
                // when the sound is lost and a standby output is ready (#60), with an OVCP server
                Row { spacing: 8
                    Txt { text: qsTr("When the sound is lost"); anchors.verticalCenter: parent.verticalCenter; width: 170 }
                    Repeater {
                        model: [["ask", qsTr("Ask")], ["auto", qsTr("Switch at once")]]
                        Btn { required property var modelData
                              objectName: "standby-" + modelData[0]; text: modelData[1]; height: 32
                              kind: OvcpGame.standbyMode === modelData[0] ? "acc" : ""
                              onClicked: OvcpGame.standbyMode = modelData[0] } } }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("If the sound output stops and a standby output is ready (set in default.toml on the server), In-game asks first or switches to the standby at once. Switching back is always yours, with one button. A Bluetooth standby is about 0.2 s behind a wired output, so the music jumps a little when switching.") }
            }
        }
        }
        Tab { is: "spotify"
        Panel {
            width: parent.width; height: spCol.height + 60
            title: qsTr("Spotify")
            accent: Rink.ok
            Column {
                id: spCol
                width: parent.width; spacing: 10
                Txt { objectName: "spotify-status"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14
                      color: v.sp.state === "ready" ? Rink.ok : v.sp.state === "error" ? Rink.warn : Rink.ink
                      text: {
                          const sim = v.sp.sim ? " " + qsTr("(simulated)") : ""
                          switch (v.sp.state) {
                          case "ready": return qsTr("Logged in as %1").arg(v.sp.user || "?") + sim
                          case "login": return qsTr("Sign in to Spotify in the browser that opened.") + sim
                          case "connecting": return qsTr("Connecting to Spotify …") + sim
                          case "error": return (v.sp.text || qsTr("Spotify failed")) + sim
                          case "off": return v.sp.text || qsTr("The server is built without Spotify")
                          case "out": return qsTr("Not logged in. The server plays Spotify itself and needs Spotify Premium.") + sim
                          default: return Ovcp.connected ? qsTr("The server does not say how Spotify is") : qsTr("Not connected to the server")
                          } } }
                // what Spotify allows, said before it is turned on; one line of it stays (SP-14)
                Rectangle {
                    objectName: "spotify-rules"
                    readonly property bool on: v.sp.state === "ready"
                    property string text: head.text
                    visible: v.sp.state !== undefined && v.sp.state !== "off"
                    width: parent.width; height: rules.height + 24; radius: 8
                    color: Rink.mix(Rink.warn, Rink.panel, .1); border.width: 1; border.color: Rink.mix(Rink.warn, Rink.panel, .5)
                    Column {
                        id: rules
                        x: 14; y: 12; width: parent.width - 28; spacing: 6
                        Txt { id: head; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; font.weight: Font.Bold; color: Rink.strong
                              text: parent.parent.on ? qsTr("Spotify is for private listening. Use your own files at games.") : qsTr("Before you turn Spotify on: it is for private listening, not for games") }
                        Repeater {
                            model: parent.parent.on ? [] : [
                                qsTr("Spotify allows personal, non-commercial use. It is not licensed for playing in public, such as in an arena."),
                                qsTr("Its rules do not let an app mix or overlap its songs with other sound. %1's crossfades and sound effects do that.").arg(Names.product),
                                qsTr("Its rules do not let an app analyse its songs. %1's picture of the sound may count as that.").arg(Names.product),
                                qsTr("Spotify can shut off an app or an account that breaks its rules, also in the middle of a game.")]
                            Txt { required property string modelData; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; maximumLineCount: 3; px: 13; color: Rink.ink; text: "•  " + modelData }
                        }
                        Txt { objectName: "spotify-rules-link"; text: qsTr("Spotify's own rules (developer.spotify.com/policy)"); px: 12; color: Rink.acc; font.underline: lk.containsMouse
                              MouseArea { id: lk; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Util.openUrl("https://developer.spotify.com/policy") } }
                    }
                }
                Row { spacing: 8
                    visible: v.sp.state !== undefined && v.sp.state !== "off"
                    Btn { objectName: "spotify-login"; kind: "acc"; icon: "play"
                          visible: v.sp.state !== "ready"
                          text: v.sp.state === "login" ? qsTr("Open the sign-in page again") : qsTr("I understand, log in")
                          onClicked: { if (v.sp.state === "login" && v.sp.url) Util.openUrl(v.sp.url); else OvcpViews.spotifyLogin() } }
                    Btn { objectName: "spotify-logout"; visible: v.sp.state === "ready"; text: qsTr("Log out"); onClicked: OvcpViews.spotifyLogout() } }
                Column {
                    width: parent.width; spacing: 6
                    visible: v.sp.state === "login"
                    Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                          text: qsTr("When the browser runs on another computer than both %2 and the server, it ends up at a page that does not load. Copy its address (it starts with %1) and paste it here.").arg(v.sp.redirect || "http://127.0.0.1:8898/login").arg(Names.desktop) }
                    Row { width: parent.width; spacing: 8
                        Field { id: paste; objectName: "spotify-paste"; width: parent.width - pasteBtn.width - 8; placeholderText: (v.sp.redirect || "") + "?code=…"; onAccepted: pasteBtn.clicked() }
                        Btn { id: pasteBtn; objectName: "spotify-paste-done"; height: 40; text: qsTr("Done"); enabled: paste.text.trim() !== ""
                              onClicked: OvcpViews.spotifyCode(paste.text) } } }
            }
        }
        }
        Tab { is: "deck"
        Panel {
            width: parent.width; height: deckCol.height + 60
            title: qsTr("Stream Deck")
            accent: Rink.home
            Column {
                id: deckCol
                width: parent.width; spacing: 10
                Toggle { objectName: "toggle-deck"; on: AppSettings.deck; text: qsTr("Stream Deck"); onToggled: AppSettings.deck = !AppSettings.deck }
                Txt { objectName: "deck-status"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13
                      color: !AppSettings.deck ? Rink.mute : StreamDeck.error || !StreamDeck.deckConnected ? Rink.warn : Rink.ok
                      text: {
                          if (!AppSettings.deck) return qsTr("Off")
                          if (StreamDeck.error) return StreamDeck.error
                          if (!StreamDeck.deckConnected) return qsTr("No deck found. Check that its cable is in, and that no other program uses it, such as Elgato's Stream Deck app or Companion.")
                          const is = qsTr("%1 connected").arg(StreamDeck.plugged.name)
                          return StreamDeck.ovcpConnected ? is : is + " · " + qsTr("not connected to the server")
                      } }
                Row { spacing: 8
                    visible: AppSettings.deck
                    Repeater {
                        model: [["lcars", qsTr("LCARS")], ["solarized-dark", qsTr("Solarized Dark")], ["solarized-light", qsTr("Solarized Light")]]
                        Btn { required property var modelData
                              objectName: "deck-skin-" + modelData[0]; text: modelData[1]; height: 32
                              kind: AppSettings.deckSkin === modelData[0] ? "acc" : ""
                              onClicked: AppSettings.deckSkin = modelData[0] } } }
                Row { spacing: 8
                    visible: AppSettings.deck
                    Repeater {
                        model: [30, 50, 70, 100]
                        Btn { required property var modelData
                              objectName: "deck-bright-" + modelData; text: modelData + " %"; height: 32
                              kind: AppSettings.deckBrightness === modelData ? "acc" : ""
                              onClicked: AppSettings.deckBrightness = modelData } } }
                Row { spacing: 8
                    visible: AppSettings.deck
                    Txt { text: qsTr("Announce key"); anchors.verticalCenter: parent.verticalCenter; width: 110 }
                    Repeater {
                        model: [["hold", qsTr("While held")], ["toggle", qsTr("On and off")]]
                        Btn { required property var modelData
                              objectName: "deck-announce-" + modelData[0]; text: modelData[1]; height: 32
                              kind: AppSettings.deckAnnounce === modelData[0] ? "acc" : ""
                              onClicked: AppSettings.deckAnnounce = modelData[0] } } }
                Toggle { objectName: "toggle-deck-greet"; visible: AppSettings.deck; on: AppSettings.deckGreet; text: qsTr("Greet when connected")
                         onToggled: AppSettings.deckGreet = !AppSettings.deckGreet }
                // how loud the arena is, on a row that nothing else uses (#406)
                Row { spacing: 8
                    visible: AppSettings.deck && StreamDeck.meterRows.length > 0
                    Txt { text: qsTr("Level meter"); anchors.verticalCenter: parent.verticalCenter; width: 110 }
                    Btn { objectName: "deck-meter-0"; text: qsTr("Off"); height: 32; kind: AppSettings.deckMeter === 0 ? "acc" : ""; onClicked: AppSettings.deckMeter = 0 }
                    Repeater {
                        model: StreamDeck.meterRows.length
                        Btn { required property int index
                              readonly property var r: StreamDeck.meterRows[index] || ({ row: 0, free: false })
                              objectName: "deck-meter-" + r.row; text: qsTr("Row %1").arg(r.row); height: 32
                              enabled: r.free || AppSettings.deckMeter === r.row
                              kind: AppSettings.deckMeter === r.row ? "acc" : ""
                              onClicked: AppSettings.deckMeter = r.row } } }
                Txt { objectName: "deck-meter-note"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: waits ? OvcpLook.yellow : Rink.mute
                      readonly property bool waits: AppSettings.deckMeter > 0 && StreamDeck.meterRows.some(r => r.row === AppSettings.deckMeter && !r.free)
                      visible: AppSettings.deck && StreamDeck.meterRows.length > 0
                      text: waits ? qsTr("Row %1 has keys in use. The meter comes back when they are taken away.").arg(AppSettings.deckMeter)
                                  : qsTr("A row of keys that nothing uses can show how loud the arena is, from green to red.") }
                DeckEditor { width: parent.width; visible: AppSettings.deck }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("Drives a Stream Deck plugged into this computer while the app runs: the XL, the 15-key one, the Neo, the Mini or the Pedal. Only one program can use the deck: switch this off to use it with another one.") }
            }
        }
        }
        Tab { is: "look"
        Panel {
            width: parent.width; height: lookCol.height + 60
            title: qsTr("Look")
            accent: Rink.pause
            Column {
                id: lookCol
                spacing: 14
                Row { spacing: 8
                    Repeater {
                        model: [["dark", qsTr("Dark")], ["light", qsTr("Light")]]
                        Btn { required property var modelData
                              objectName: "skin-" + modelData[0]; text: modelData[1]
                              kind: AppSettings.skin === modelData[0] ? "acc" : ""
                              onClicked: AppSettings.skin = modelData[0] } } }
                Row { spacing: 8
                    Txt { text: qsTr("Language"); anchors.verticalCenter: parent.verticalCenter; width: 90 }
                    Repeater {
                        // a language is written in itself, so that who chose the wrong one finds back
                        model: [["", qsTr("As the computer")], ["sv", "Svenska"], ["en", "English"]]
                        Btn { required property var modelData
                              objectName: "language-" + (modelData[0] || "computer"); text: modelData[1]; height: 32
                              kind: AppSettings.language === modelData[0] ? "acc" : ""
                              onClicked: AppSettings.language = modelData[0] } } }
                Toggle { objectName: "toggle-fullscreen"; on: AppSettings.fullScreen; text: qsTr("Full screen (F11)"); onToggled: AppSettings.fullScreen = !AppSettings.fullScreen }
                Toggle { objectName: "toggle-beat"; on: AppSettings.beat; text: qsTr("Move to the beat"); onToggled: AppSettings.beat = !AppSettings.beat }
                Txt { width: 760; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute; topPadding: -8
                      text: qsTr("The shortcut that plays and the level meter move softly with the song, here and on the Stream Deck. Not with Spotify's songs, whose beat is never measured.") }
                Toggle { objectName: "toggle-covers"; on: AppSettings.covers; text: qsTr("Cover art"); onToggled: AppSettings.covers = !AppSettings.covers }
                // the size of the names and songs on In-game's pads (DC-32), with an OVCP server
                Row { spacing: 8; visible: true
                    Txt { text: qsTr("Shortcut text"); anchors.verticalCenter: parent.verticalCenter; width: 90 }
                    Repeater {
                        model: [["small", qsTr("Small")], ["medium", qsTr("Medium")], ["large", qsTr("Large")]]
                        Btn { required property var modelData
                              objectName: "padtext-" + modelData[0]; text: modelData[1]; height: 32
                              kind: OvcpGame.padText === modelData[0] ? "acc" : ""
                              onClicked: OvcpGame.padText = modelData[0] } } }
                // the first-time tour (#295); never while a lane plays
                Row { spacing: 12
                    Btn { objectName: "btn-tour"; text: qsTr("Show the tour again"); enabled: !OvcpViews.playing; onClicked: Util.showTour() }
                    Txt { visible: OvcpViews.playing; text: qsTr("Stop the music first"); px: 12; color: Rink.mute; anchors.verticalCenter: parent.verticalCenter } }
            }
        }
        }
        Txt { text: qsTr("%1 %2 · GPL-3.0").arg(Names.desktop).arg(Qt.application.version); px: 12; color: Rink.mute }
    }
    }
}
