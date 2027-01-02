import QtQuick
import QtQuick.Window
import Ovdj.Core

Window {
    id: win
    width: 1280
    height: 800
    minimumWidth: 1100
    minimumHeight: 720
    // the splash first, in a window of its own (#131, #167); this one when it is over
    property bool opened: !Util.splash
    visible: opened
    color: Rink.bg
    // Every view talks to the OVCP server (#23).
    readonly property string sessionName: OvcpViews.session.name
    readonly property bool dirty: OvcpViews.session.modified
    readonly property bool up: Ovcp.connected
    title: Names.desktop + (sessionName ? " · " + sessionName + (dirty ? " •" : "") : "")

    property string view: "in-game"
    function go(v) { view = Ovcp.limited && v !== "in-game" && v !== "settings" ? "in-game" : v; root.forceActiveFocus() }
    Connections { target: Ovcp; function onAccessChanged() { if (Ovcp.limited && win.view !== "in-game" && win.view !== "settings") win.go("in-game") } }
    // a DJ controller's knob and load buttons work in Media, which opens first: nothing is added that was not seen (#273)
    Connections {
        target: Controls
        function onBrowsed() { if (win.view !== "tracks") win.go("tracks") }
        function onLoadPressed() { if (win.view !== "tracks") win.go("tracks") }
    }
    readonly property bool ownSpace: view === "tracks" || view === "planning"
    function space() { if (ownSpace) page.item.space(); else OvcpGame.space() }
    // a ShuttlePRO's buttons for the page (#384)
    Connections {
        target: Controls
        function onPressed(fn) {
            if (fn === "play") return win.space()
            if (page.item && page.item.shuttleKey && page.item.shuttleKey(fn)) return
            if (win.view === "settings") return // the buttons are tried there
            toast.show(fn === "in" || fn === "out" ? qsTr("In and Out are set in Media") : qsTr("The songs before and after are chosen in Media and in the Set list"))
        }
    }
    // The page chosen is there and takes presses at once; what moves (#236) is only seen. In-game goes out over it.
    property bool leaving: false
    property string was: "in-game"
    onViewChanged: {
        const from = was
        was = view
        leaving = Util.animate && from === "in-game" && view !== "in-game"
        if (leaving) leave.restart(); else { leave.stop(); ovcpScreen.opacity = 1 }
        if (view === "in-game") ovcpScreen.item.forceActiveFocus()
    }
    NumberAnimation { id: leave; target: ovcpScreen; property: "opacity"; from: 1; to: 0; duration: 110; onFinished: { win.leaving = false; ovcpScreen.opacity = 1 } }

    // Full screen (DC-57): F11 or the button in the bar, on every view and at the next start. Esc stops the music, always.
    property int windowed: Window.Windowed
    function showAsSet() {
        if (AppSettings.fullScreen) { if (visibility !== Window.FullScreen) { windowed = visibility === Window.Maximized ? Window.Maximized : Window.Windowed; visibility = Window.FullScreen } }
        else if (visibility === Window.FullScreen) visibility = windowed
    }
    Component.onCompleted: if (opened) showAsSet()
    Connections { target: AppSettings; function onFullScreenChanged() { if (win.opened) win.showAsSet() } }
    Shortcut { sequence: "F11"; context: Qt.ApplicationShortcut; autoRepeat: false; onActivated: AppSettings.fullScreen = !AppSettings.fullScreen }

    // The hidden OVCP terminal (DC-17): Ctrl+Shift+T or --ovcp-terminal opens it in a window of its own; nothing on
    // the operator screens shows or hints at it.
    function toggleTerminal() {
        if (!terminal.active) { terminal.active = true; return }
        const t = terminal.item
        t.visible = !t.visible
        if (t.visible) { t.raise(); t.requestActivate() }
    }
    Shortcut { sequence: "Ctrl+Shift+T"; context: Qt.ApplicationShortcut; autoRepeat: false; onActivated: win.toggleTerminal() }
    // closing the main window ends the app, also with the terminal open
    onClosing: { terminal.active = false; mixerOut = false }
    Loader { id: terminal; active: false; sourceComponent: Component { OvcpTerminal { } } }

    // The mixer in a window of its own, for a second screen (#322); closed, it is the page again.
    property bool mixerOut: false
    Loader {
        active: win.mixerOut
        sourceComponent: Component {
            Window {
                objectName: "mixer-window"
                title: Names.desktop + " · " + qsTr("Mixer")
                width: 760; height: 620; minimumWidth: 420; minimumHeight: 420
                visible: true; transientParent: null; color: Rink.bg
                onClosing: Qt.callLater(() => win.mixerOut = false)
                Item {
                    anchors.fill: parent; focus: true
                    // the keys of every page
                    Keys.onPressed: e => {
                        if (e.key >= Qt.Key_F1 && e.key <= Qt.Key_F8) OvcpGame.tapSlot(e.key - Qt.Key_F1)
                        else if (e.key === Qt.Key_Escape) OvcpGame.stopMusic()
                        else if (e.key === Qt.Key_Space) { if (!e.isAutoRepeat) OvcpGame.space() }
                        else return
                        e.accepted = true
                    }
                    OvcpMixerView { anchors.fill: parent; anchors.margins: 16; apart: true; onMoved: win.mixerOut = false }
                }
            }
        }
    }

    // In-game (#14) is the screen in the reference look, over the whole window; the other views keep the app's look.
    Loader {
        id: ovcpScreen
        anchors.fill: parent; z: 100
        visible: win.view === "in-game" || win.leaving
        enabled: win.view === "in-game"
        sourceComponent: Component { OvcpInGame { barRoom: nowBar.room; here: win.view === "in-game"; onGo: (v) => win.go(v) } }
        onLoaded: item.forceActiveFocus()
    }

    // what had the keys is gone, as a button that was pressed by Return: F1–F8, Space and Esc work on
    onActiveFocusItemChanged: if (active && (!activeFocusItem || activeFocusItem === contentItem)) Qt.callLater(keysBack)
    function keysBack() {
        if (!active || activeFocusItem && activeFocusItem !== contentItem) return
        keysHome()
    }
    function keysHome() {
        if (pinDialog.visible) pinDialog.take()
        else if (whoScored.visible) whoScored.forceActiveFocus()
        else if (view === "in-game" && ovcpScreen.item) ovcpScreen.item.forceActiveFocus()
        else root.forceActiveFocus()
    }

    // a goal shortcut asks who scored (#402), whatever page is shown; the keys are its own as long
    WhoScored {
        id: whoScored
        anchors.fill: parent; z: 150
        property Item had: null
        onVisibleChanged: {
            if (visible) { had = win.activeFocusItem; forceActiveFocus() }
            else if (activeFocus || !win.activeFocusItem) { if (had && had.visible) had.forceActiveFocus(); else if (win.view === "in-game" && ovcpScreen.item) ovcpScreen.item.forceActiveFocus(); else root.forceActiveFocus() }
        }
    }

    // in In-game under its banners, however high they are, else in their place, clear of the shortcuts; elsewhere at the bottom
    LocalPlayBar { z: 103; anchors.horizontalCenter: parent.horizontalCenter
                   y: win.view !== "in-game" ? parent.height - height - 46 - nowBar.room : ovcpScreen.item && ovcpScreen.item.bannersEnd ? ovcpScreen.item.bannersEnd + 8 : 76 }

    // what is heard, and what stops it, on every page (#419): above the strip at the bottom, or at the very bottom under an open Game sheet
    NowBar {
        id: nowBar
        z: 101; x: 92; width: parent.width - x
        readonly property bool sheet: win.view === "in-game" && !!OvcpGame.sheet.show && OvcpGame.sheet.mode !== "collapsed"
        y: parent.height - height - (sheet ? 0 : 32)
    }

    // while the headphones button is on (#215): over every view, and it takes no press
    Rectangle {
        objectName: "listening-tint"
        visible: OvcpGame.listening
        anchors.fill: parent; z: 102
        color: Qt.alpha(OvcpLook.pfl, .13); border.width: 6; border.color: OvcpLook.pfl
    }

    // sticks and venues are looked for while a page that lists them is shown
    Binding { target: Venues; property: "looking"; value: win.view === "sessions" || win.view === "settings" && AppSettings.setupTab === "venues" }
    Connections { target: OvcpViews; function onToast(text) { toast.show(text) } }
    Connections { target: GameTypes; function onToast(text) { toast.show(text) } }
    Connections { target: ShowCard; function onMediaAsked(clip) { OvcpViews.mediaSong = clip; win.go("tracks") } }
    Connections { target: Automations; function onAsked() { win.go("automation") } }
    Connections { target: GameCheck; function onToast(text) { toast.show(text) } }
    // the check before a game (#401) follows what changes while it is seen
    Binding { target: GameCheck; property: "watched"; value: win.view === "check" || win.view === "in-game" && !OvcpGame.now.has && !GameCheck.playing }
    Connections { target: Venues; function onToast(text) { toast.show(text) } }
    Connections { target: OvcpGame; enabled: win.view !== "in-game"; function onToast(text) { toast.show(text) } }

    Item {
        id: root
        anchors.fill: parent
        focus: true
        // F1–F8, Space, Esc (DC-06); not while typing
        Keys.onPressed: (e) => {
            const f = win.activeFocusItem
            if (f && f.hasOwnProperty("cursorPosition")) return // a field, or lines of text
            if (e.key >= Qt.Key_F1 && e.key <= Qt.Key_F8) { OvcpGame.tapSlot(e.key - Qt.Key_F1); e.accepted = true }
            else if (e.key === Qt.Key_Escape && Controls.learning) Controls.stopLearning() // and the music plays on (#273)
            else if (e.key === Qt.Key_Escape) { const shows = win.view === "in-game" ? ovcpScreen.item : frame.item; if (!shows || !(shows.escaped ? shows.escaped() : shows.bar.escaped())) OvcpGame.stopMusic(); e.accepted = true }
            // in Tracks it is CUE, and never stops the music (#94); in the set list it plays the chosen lane (#120, #164)
            else if (e.key === Qt.Key_Space) { if (!e.isAutoRepeat || !win.ownSpace) win.space(); e.accepted = true }
        }

        // the same frame as In-game's, which brings its own
        OvcpBackdrop { anchors.fill: parent; visible: win.view !== "in-game" }
        Loader {
            id: frame
            anchors.fill: parent; z: 5
            visible: win.view !== "in-game"
            sourceComponent: Component {
                Item {
                    property alias bar: top
                    OvcpTopBar { id: top; width: parent.width }
                    OvcpNav { y: top.height; height: parent.height - y; view: under ? "in-game" : win.view; under: win.view === "check"; onGo: (v) => win.go(v) }
                }
            }
        }

        // ---------- the view ----------
        Item {
            id: main
            objectName: "main"
            x: 92 + 20; y: 70 + 16
            width: parent.width - x - 20
            // the bar's room is free always: nothing moves under the hand when a song starts or ends (#419)
            height: foot.y - y - 14 - nowBar.room
            Rectangle {
                id: offline
                objectName: "offline-banner"
                readonly property bool stranger: Ovcp.access === "none"
                visible: !win.up || stranger || away.on
                width: parent.width; height: !visible ? 0 : away.on ? away.implicitHeight + 28 : 40
                radius: Rink.radius
                color: away.again ? Rink.panel2 : Rink.mix(Rink.danger, Rink.panel, 0.25)
                EngineAway { id: away; named: "away"; visible: on; anchors.centerIn: parent; width: parent.width - 32 }
                Txt { objectName: "offline-text"; visible: !away.on; anchors.centerIn: parent; color: Rink.strong; px: 14
                      text: offline.stranger ? qsTr("%1 at %2 does not know this computer yet. Press here to enter the PIN.").arg(Names.engine).arg(Ovcp.address)
                                             : Ovcp.stranger ? qsTr("%1 at %2 is not the one this computer paired with. Press here.").arg(Names.engine).arg(Ovcp.address)
                                             : qsTr("Connecting to %1 at %2 …").arg(Names.engine).arg(Ovcp.address) }
                Hit { enabled: (offline.stranger || Ovcp.stranger) && !away.on; onClicked: Ovcp.pinWanted() }
            }
            // No sound comes out, though the server runs: every screen must show it (#1).
            Rectangle {
                id: silent
                objectName: "sound-banner"
                visible: !!OvcpGame.sound.bad
                anchors.top: offline.bottom; anchors.topMargin: offline.visible && visible ? 12 : 0
                width: parent.width; height: visible ? 40 : 0
                radius: Rink.radius
                color: Rink.danger
                Txt {
                    objectName: "sound-banner-text"
                    anchors.centerIn: parent; width: parent.width - 32; elide: Text.ElideRight; horizontalAlignment: Text.AlignHCenter
                    // what to do says it itself (#915); the standby's question does not
                    text: (OvcpGame.sound.banner && OvcpGame.sound.press === "look" ? "" : qsTr("NO SOUND: ")) + (OvcpGame.sound.banner || OvcpGame.sound.state || "")
                    color: Rink.bg; px: 14
                }
            }
            // In-game is the screen over the whole window; this stands for it under it
            Item { objectName: "view-in-game"; visible: win.view === "in-game"; anchors.fill: page }
            // Built anew, a page took up to 2 s on a slow computer (#416): each is built once, at its first visit or before it, and kept.
            Item {
                id: page
                anchors.top: silent.bottom; anchors.topMargin: offline.visible || silent.visible ? 12 : 0
                width: parent.width; anchors.bottom: parent.bottom
                readonly property var files: ({ planning: "OvcpPlanningView.qml", tracks: "OvcpMediaView.qml", settings: "OvcpSettingsView.qml", sessions: "OvcpSessionsView.qml",
                                                automation: "AutomationView.qml", mixer: "OvcpMixerView.qml", check: "CheckView.qml" })
                readonly property Item item: { const l = book.count ? book.itemAt(Object.keys(files).indexOf(win.view)) : null; return l ? l.item : null }
                Repeater {
                    id: book
                    model: Object.keys(page.files)
                    Loader {
                        id: leaf
                        required property string modelData
                        readonly property bool here: win.view === modelData
                        anchors.fill: parent
                        visible: here
                        asynchronous: !here // before it is asked for: a little at a time, and what is pressed meanwhile goes first
                        onHereChanged: if (here) { build(); if (Util.animate) come.restart() }
                        Component.onCompleted: if (here) build()
                        function build() { if (source == "") setSource(page.files[modelData], { here: false }) }
                        onLoaded: {
                            if (modelData === "mixer") { item.elsewhere = Qt.binding(() => win.mixerOut); item.moved.connect(() => win.mixerOut = !win.mixerOut) }
                            if (modelData === "check") item.go.connect(view => win.go(view))
                            item.here = Qt.binding(() => leaf.here)
                            ahead.restart()
                        }
                    }
                }
                // the pages not visited yet, one after the other, when the first one is up
                Timer {
                    id: ahead
                    interval: 400; running: win.opened
                    onTriggered: { for (let i = 0; i < book.count; ++i) { const l = book.itemAt(i); if (l.status === Loader.Loading) return; if (l.source == "") return l.build() } }
                }
                NumberAnimation { id: come; target: page; property: "opacity"; from: .4; to: 1; duration: 150 } // never an empty frame
            }
        }

        // ---------- footer ----------
        Item {
            id: foot
            x: 92; width: parent.width - x
            anchors.bottom: parent.bottom; height: 32
            Rectangle { width: parent.width; height: 1; color: Rink.line }
            Row {
                x: 20; height: parent.height
                spacing: 22
                Txt { objectName: "footer-session"; anchors.verticalCenter: parent.verticalCenter; u: true; px: 12
                      // in the words and the colour of the Sessions page (#346)
                      color: win.dirty ? Rink.warn : Rink.mute
                      text: qsTr("Session %1").arg(win.sessionName || qsTr("not saved")) + (win.dirty && win.sessionName ? qsTr(" · unsaved changes") : "")
                      Hit { onClicked: win.go("sessions") } }
                Txt { objectName: "footer-server"; anchors.verticalCenter: parent.verticalCenter; u: true; px: 12; color: win.up ? Rink.mute : Rink.warn
                      text: win.up ? qsTr("Engine %1").arg(Ovcp.address) + (OvcpGame.reading ? " · " + OvcpGame.reading : "") : qsTr("Connecting to %1…").arg(Names.engine) }
                // the venue planned for, and how old its list is (#178)
                Txt { objectName: "footer-venue"; visible: !!Venues.planned.venue; anchors.verticalCenter: parent.verticalCenter; u: true; px: 12; color: Venues.planned.old ? Rink.warn : Rink.mute
                      text: Venues.planned.venue ? qsTr("Planning for %1 · songs %2").arg(Venues.planned.venue).arg(Venues.planned.age) : ""
                      Hit { onClicked: { AppSettings.setupTab = "venues"; win.go("settings") } } }
                // Spotify's status, from every controller (SP-05)
                Row { spacing: 6; anchors.verticalCenter: parent.verticalCenter
                    readonly property string st: OvcpViews.spotify.state || ""
                    Rectangle { width: 8; height: 8; radius: 4; anchors.verticalCenter: parent.verticalCenter
                                color: parent.st === "ready" ? Rink.ok : parent.st === "error" ? Rink.danger : ["login", "connecting", "fetching"].includes(parent.st) ? Rink.warn : Rink.mute }
                    Txt { objectName: "status-spotify"; u: true; px: 12; color: Rink.mute
                          text: parent.st === "ready" ? qsTr("Spotify") : ["off", "", "module"].includes(parent.st) ? qsTr("No Spotify")
                              : parent.st === "error" ? qsTr("Spotify failed") : parent.st === "out" ? qsTr("Spotify: log in") : qsTr("Spotify …") } }
                Row { spacing: 6; anchors.verticalCenter: parent.verticalCenter
                    readonly property bool deck: Controls.deckThere
                    Rectangle { width: 8; height: 8; radius: 4; color: parent.deck ? Rink.ok : Rink.mute; anchors.verticalCenter: parent.verticalCenter }
                    Txt { objectName: "status-deck"; text: parent.deck ? qsTr("Deck") : qsTr("No deck"); u: true; px: 12; color: Rink.mute } }
            }
            Txt { anchors.right: parent.right; anchors.rightMargin: 20; height: parent.height; u: true; px: 12; color: Rink.mute
                  objectName: "footer-keys"
                  text: win.view === "tracks" ? qsTr("F1–F8 shortcuts · Space plays the song · Esc fades out") : win.view === "planning" && !(page.item && page.item.byCard) ? qsTr("F1–F8 shortcuts · Space plays the lane · Esc fades out") : qsTr("F1–F8 shortcuts · Space stop/play · Esc fades out") }
        }

        // an update for a kit (#490): never on In-game, nor over the Mixer's faders
        EngineUpdateNote { visible: said && win.view !== "in-game" && win.view !== "mixer"; z: 15
                           anchors.right: parent.right; anchors.rightMargin: 20; y: foot.y - height - 14 - nowBar.room }

        Toast { id: toast; anchors.centerIn: parent; z: 20 }
    }
    // The guide of a portable kit's first start (#641). It comes by itself, but never over music, a game, the splash or the tour.
    Binding { target: KitNetwork; property: "may"; value: win.opened && !tour.active && !tourStart.running && !OvcpViews.playing && !GameCheck.playing && !win.leaving }
    NetworkGuide {
        id: guide
        anchors.fill: parent; z: 100; visible: KitNetwork.guide !== "" && !tour.active
        // closed, whichever way: F1–F8, Space and Esc are the page's again (#698)
        onVisibleChanged: if (!visible) Qt.callLater(() => { if (!guide.visible && !tour.active) win.keysHome() })
    }
    // Engine asks for its PIN (#732): over the tour too, which may just have led to it.
    PinDialog {
        id: pinDialog
        anchors.fill: parent; z: tour.active ? 210 : 100; may: win.opened
        onClosed: had => Qt.callLater(() => {
            if (pinDialog.visible) return
            if (had && had.visible) had.forceActiveFocus(); else if (tour.item) tour.item.forceActiveFocus(); else win.keysHome()
        })
    }
    // Another key than the Engine this computer paired with (#664)
    StrangerDialog {
        id: strangerDialog
        anchors.fill: parent; z: pinDialog.z; may: win.opened
        onClosed: had => Qt.callLater(() => {
            if (strangerDialog.visible || pinDialog.visible) return
            if (had && had.visible) had.forceActiveFocus(); else if (tour.item) tour.item.forceActiveFocus(); else win.keysHome()
        })
    }
    // The first-time tour (#295), once: when the server is read, or after 3 s without one. Not at all in a run where a lane
    // played then, so that it never comes up in the middle of a game.
    Timer {
        id: tourStart
        property int waited: 0
        interval: 250; repeat: true
        running: win.opened && Util.tour && !AppSettings.tourSeen
        onTriggered: {
            if (pinDialog.visible) { waited = 0; return } // first the PIN, in peace
            waited += interval
            if (!OvcpGame.up && waited < 3000) return
            repeat = false
            if (!OvcpViews.playing) tour.active = true
        }
    }
    Connections { target: Util; function onShowTour() { if (!OvcpViews.playing) tour.active = true } }
    Loader {
        id: tour
        anchors.fill: parent; z: 200
        active: false
        sourceComponent: Component {
            Tour {
                onGo: (v) => { if (v === "settings") AppSettings.setupTab = "server"; if (win.view !== v) win.go(v) }
                onSays: (text) => toast.show(text)
                onClosed: { win.go("in-game"); Qt.callLater(() => tour.active = false) }
            }
        }
    }
    Loader {
        id: splash
        active: Util.splash
        sourceComponent: Component {
            Splash {
                onClosed: {
                    win.opened = true // before the splash goes: the app ends with its last window
                    win.showAsSet()
                    win.requestActivate()
                    Qt.callLater(() => splash.active = false)
                }
            }
        }
    }
}
