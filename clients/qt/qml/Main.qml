import QtQuick
import QtQuick.Window
import RinkDJ.Core

Window {
    id: win
    width: 1280
    height: 800
    minimumWidth: 1100
    minimumHeight: 720
    visible: true
    color: Rink.bg
    // On RCP (#23) every view talks to the RCP server; without one (`--rcp off`) to the engine.
    readonly property bool rcp: RcpGame.enabled
    readonly property string sessionName: rcp ? RcpViews.session.name : Engine.session
    readonly property bool dirty: rcp ? RcpViews.session.modified : Engine.dirty
    readonly property bool up: rcp ? Rcp.connected : Engine.connected
    title: "RinkDJ" + (sessionName ? " · " + sessionName + (dirty ? " •" : "") : "")

    property string view: "in-game"
    // on RCP the Stream Deck is the helper's, set in Settings: no Deck view
    readonly property var views: [
        ["in-game", qsTr("In-game"), "--acc"],
        ["planning", qsTr("Planning"), "--away"],
        ["tracks", qsTr("Tracks"), "--pause"],
        ["deck", qsTr("Deck"), "--home"],
        ["sessions", qsTr("Sessions"), "--warn"],
        ["settings", qsTr("Settings"), "--blue"]
    ].filter(v => !rcp || v[0] !== "deck")
    function go(v) { view = v; root.forceActiveFocus() }

    // The hidden RCP terminal (DC-17): Ctrl+Shift+T or --rcp-terminal opens it in a window of its own; nothing on
    // the operator screens shows or hints at it.
    function toggleTerminal() {
        if (!terminal.active) { terminal.active = true; return }
        const t = terminal.item
        t.visible = !t.visible
        if (t.visible) { t.raise(); t.requestActivate() }
    }
    Shortcut { sequence: "Ctrl+Shift+T"; context: Qt.ApplicationShortcut; onActivated: win.toggleTerminal() }
    // closing the main window ends the app, also with the terminal open
    onClosing: terminal.active = false
    Loader { id: terminal; active: false; sourceComponent: Component { RcpTerminal { } } }

    // In-game on RCP (#14): with an RCP server configured, In-game is the RCP screen in the reference look, over the
    // whole window; the other views keep their look and talk RCP too (#23).
    Loader {
        id: rcpScreen
        anchors.fill: parent; z: 100
        active: RcpGame.enabled && win.view === "in-game"
        sourceComponent: Component { RcpInGame { onGo: (v) => win.go(v) } }
        onLoaded: item.forceActiveFocus()
    }

    Connections {
        target: Engine
        enabled: !win.rcp
        function onToast(text) { toast.show(text) }
        function onEngineError(text, code, name) { toast.show(text) }
    }
    Connections { target: RcpViews; enabled: win.rcp; function onToast(text) { toast.show(text) } }
    Connections { target: GameTypes; enabled: win.rcp; function onToast(text) { toast.show(text) } }
    Connections { target: RcpGame; enabled: win.rcp && win.view !== "in-game"; function onToast(text) { toast.show(text) } }

    Item {
        id: root
        anchors.fill: parent
        focus: true
        // F1–F8, Space, Esc (DC-06); not while typing
        Keys.onPressed: (e) => {
            const f = win.activeFocusItem
            if (f && f.hasOwnProperty("echoMode")) return
            if (e.key >= Qt.Key_F1 && e.key <= Qt.Key_F8) {
                if (win.rcp) RcpGame.tapSlot(e.key - Qt.Key_F1)
                else {
                    const s = Engine.slotList[e.key - Qt.Key_F1]
                    if (s) Engine.playSlot(s.id)
                }
                e.accepted = true
            } else if (e.key === Qt.Key_Escape) { if (win.rcp) RcpGame.stopMusic(); else Engine.fade(); e.accepted = true }
            else if (e.key === Qt.Key_Space) { if (win.rcp) RcpGame.pauseResume(); else Engine.pause(); e.accepted = true }
        }

        // ---------- header ----------
        Item {
            id: head
            width: parent.width; height: 74
            Rectangle { visible: Rink.lcars; width: 168; height: parent.height; color: Rink.acc; bottomLeftRadius: 0; topLeftRadius: 34
                Txt { x: 16; y: 12; text: "RINK-DJ 2.0"; color: Rink.onAcc; px: 13; font.weight: Font.Bold; font.letterSpacing: 1 } }
            Rectangle { visible: Rink.lcars; x: 168; width: 36; height: 30; color: Rink.acc
                Rectangle { anchors.fill: parent; color: Rink.bg; topLeftRadius: 18 } }
            Row {
                visible: Rink.lcars
                x: 204; width: parent.width - 204; height: 14; spacing: 6
                Rectangle { width: parent.width * 0.38; height: 14; color: Rink.acc }
                Rectangle { width: parent.width * 0.07; height: 14; color: Rink.pause }
                Rectangle { width: parent.width * 0.12; height: 14; color: Rink.away }
                Rectangle { width: parent.width * 0.43 - 18; height: 14; color: Rink.home; topRightRadius: 7; bottomRightRadius: 7 }
            }
            Row {
                x: Rink.lcars ? 186 : 20
                y: Rink.lcars ? 22 : 0
                height: Rink.lcars ? 52 : parent.height
                spacing: 10
                Image { visible: !Rink.lcars; source: "qrc:/assets/rinkdj-64.png"; width: 34; height: 34; anchors.verticalCenter: parent.verticalCenter }
                Txt { text: "RinkDJ"; u: true; color: Rink.lcars ? Rink.acc : Rink.strong; px: Rink.lcars ? 30 : 22; font.weight: Font.Bold; anchors.verticalCenter: parent.verticalCenter }
            }
            Loader { active: !win.rcp; anchors.horizontalCenter: parent.horizontalCenter; y: Rink.lcars ? 22 : 12; sourceComponent: Component { Scoreboard { } } }
            Loader { active: win.rcp; anchors.horizontalCenter: parent.horizontalCenter; y: Rink.lcars ? 22 : 12; sourceComponent: Component { RcpScoreboard { } } }
            Row {
                anchors.right: parent.right; anchors.rightMargin: 20
                y: Rink.lcars ? 22 : 0; height: Rink.lcars ? 52 : parent.height
                spacing: 16
                Row { spacing: 6; anchors.verticalCenter: parent.verticalCenter
                    Rectangle { width: 8; height: 8; radius: 4; color: win.up ? Rink.ok : Rink.danger; anchors.verticalCenter: parent.verticalCenter }
                    Txt { objectName: "status-engine"; u: true; px: 12
                          text: win.rcp ? (win.up ? qsTr("Server") : qsTr("Server offline")) : win.up ? qsTr("Engine") : qsTr("Engine offline") } }
                // Spotify's status, from every controller (SP-05)
                Row { spacing: 6; anchors.verticalCenter: parent.verticalCenter
                    readonly property string st: (win.rcp ? RcpViews.spotify.state : Engine.spotify.state) || ""
                    Rectangle { width: 8; height: 8; radius: 4; anchors.verticalCenter: parent.verticalCenter
                                color: parent.st === "ready" ? Rink.ok : parent.st === "error" ? Rink.danger : parent.st === "login" || parent.st === "connecting" ? Rink.warn : Rink.mute }
                    Txt { objectName: "status-spotify"; u: true; px: 12
                          color: parent.st === "ready" ? Rink.ink : Rink.mute
                          text: parent.st === "ready" ? qsTr("Spotify") : parent.st === "off" || parent.st === "" ? qsTr("No Spotify")
                              : parent.st === "error" ? qsTr("Spotify failed") : parent.st === "out" ? qsTr("Spotify: log in") : qsTr("Spotify …") } }
                Row { spacing: 6; anchors.verticalCenter: parent.verticalCenter
                    readonly property bool deck: win.rcp ? AppSettings.deck && DeckHelper.deckConnected : Engine.deckConnected
                    Rectangle { width: 8; height: 8; radius: 4; color: parent.deck ? Rink.ok : Rink.mute; anchors.verticalCenter: parent.verticalCenter }
                    Txt { objectName: "status-deck"; text: parent.deck ? qsTr("Deck") : qsTr("No deck"); u: true; px: 12
                          color: parent.deck ? Rink.ink : Rink.mute } }
            }
            Rectangle { visible: !Rink.lcars; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Rink.line }
        }

        // ---------- navigation ----------
        Column {
            id: nav
            y: head.height + (Rink.lcars ? 6 : 8)
            width: 168
            spacing: Rink.lcars ? 6 : 4
            leftPadding: Rink.lcars ? 0 : 8
            Repeater {
                model: win.views
                Rectangle {
                    required property var modelData
                    required property int index
                    readonly property bool on: win.view === modelData[0]
                    objectName: "nav-" + modelData[0]
                    property string text: modelData[1]
                    width: Rink.lcars ? 168 : 152
                    height: Rink.lcars ? 40 : 42
                    radius: Rink.lcars ? 0 : Rink.radius
                    color: Rink.lcars ? (on ? Rink.strong : Rink.tok(modelData[2])) : (on ? Rink.panel2 : "transparent")
                    Txt { visible: Rink.lcars; x: 10; anchors.bottom: parent.bottom; anchors.bottomMargin: 4; text: "0" + (index + 1); px: 11; color: Rink.onAcc }
                    Txt {
                        anchors.verticalCenter: parent.verticalCenter
                        x: Rink.lcars ? parent.width - width - 12 : 14
                        text: modelData[1]; u: true; px: Rink.lcars ? 16 : 15
                        font.weight: on || Rink.lcars ? Font.DemiBold : Font.Normal
                        color: Rink.lcars ? Rink.onAcc : on ? Rink.strong : Rink.ink
                    }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: win.go(modelData[0]) }
                }
            }
        }
        Rectangle { visible: Rink.lcars; x: 0; y: nav.y + nav.height + 6; width: 168; height: foot.y - y - 6; color: Rink.boards }

        // ---------- the view ----------
        Item {
            id: main
            x: nav.width + 20; y: head.height + 16
            width: parent.width - x - 20
            height: foot.y - y - 14
            Rectangle {
                id: offline
                objectName: "offline-banner"
                visible: !win.up
                width: parent.width; height: visible ? 40 : 0
                radius: Rink.radius
                color: Rink.mix(Rink.danger, Rink.panel, 0.25)
                Txt { anchors.centerIn: parent; color: Rink.strong; px: 14
                      text: win.rcp ? qsTr("Connecting to the server at %1 …").arg(Rcp.address) : qsTr("Connecting to the engine at %1 …").arg(Engine.url) }
            }
            // No sound comes out, though the engine runs: every screen must show it (#1).
            Rectangle {
                id: silent
                objectName: "sound-banner"
                visible: win.rcp ? !!RcpGame.sound.bad : Engine.silent
                anchors.top: offline.bottom; anchors.topMargin: offline.visible && visible ? 12 : 0
                width: parent.width; height: visible ? 40 : 0
                radius: Rink.radius
                color: Rink.danger
                Txt {
                    anchors.centerIn: parent; width: parent.width - 32; elide: Text.ElideRight; horizontalAlignment: Text.AlignHCenter
                    text: win.rcp ? qsTr("NO SOUND: ") + (RcpGame.sound.banner || RcpGame.sound.state || "")
                                  : (Engine.audio.output === "lost" ? qsTr("NO SOUND: the output was lost. ") : qsTr("NO SOUND: no output device. ")) + (Engine.audio.error || "")
                    color: Rink.bg; px: 14
                }
            }
            // on RCP In-game is the screen over the whole window; this stands for it under it
            Item { objectName: "view-in-game"; visible: win.rcp && win.view === "in-game"; anchors.fill: page }
            Loader {
                id: page
                anchors.top: silent.bottom; anchors.topMargin: offline.visible || silent.visible ? 12 : 0
                width: parent.width; anchors.bottom: parent.bottom
                source: win.rcp ? ({ "in-game": "", planning: "RcpPlanningView.qml", tracks: "RcpTracksView.qml",
                                     sessions: "RcpSessionsView.qml", settings: "RcpSettingsView.qml" })[win.view] || ""
                                : ({ "in-game": "InGameView.qml", planning: "PlanningView.qml", tracks: "TracksView.qml",
                                     deck: "DeckView.qml", sessions: "SessionsView.qml", settings: "SettingsView.qml" })[win.view]
            }
        }

        // ---------- footer ----------
        Item {
            id: foot
            anchors.bottom: parent.bottom
            width: parent.width; height: 32
            Rectangle { visible: !Rink.lcars; width: parent.width; height: 1; color: Rink.line }
            Rectangle { visible: Rink.lcars; anchors.bottom: parent.bottom; anchors.bottomMargin: 4; width: 168; height: 30; color: Rink.pause; bottomLeftRadius: 30 }
            Row {
                visible: Rink.lcars
                x: 174; anchors.bottom: parent.bottom; anchors.bottomMargin: 4; width: parent.width - 174; height: 12; spacing: 6
                Rectangle { width: parent.width * 0.2; height: 12; color: Rink.pause }
                Rectangle { width: parent.width * 0.09; height: 12; color: Rink.blue }
                Rectangle { width: parent.width * 0.71 - 12; height: 12; color: Rink.acc; topRightRadius: 6; bottomRightRadius: 6 }
            }
            Row {
                x: Rink.lcars ? 186 : 20
                anchors.top: parent.top; anchors.topMargin: Rink.lcars ? -6 : 0
                height: Rink.lcars ? 20 : parent.height
                spacing: 22
                Txt { objectName: "footer-session"; anchors.verticalCenter: parent.verticalCenter; u: true; px: 12; color: Rink.mute
                      text: qsTr("Session %1").arg(win.sessionName || qsTr("not saved")) + (win.dirty ? qsTr(" · unsaved changes") : "")
                      MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: win.go("sessions") } }
                Txt { objectName: "footer-engine"; anchors.verticalCenter: parent.verticalCenter; u: true; px: 12; color: win.up ? Rink.mute : Rink.warn
                      text: win.rcp ? (win.up ? qsTr("Server %1").arg(Rcp.address) : qsTr("Connecting to the server…"))
                                    : Engine.connected ? qsTr("Engine %1").arg(Engine.url.toString().replace(/^wss?:\/\//, "").replace(/\/ws$/, "")) : qsTr("Connecting to the engine…") }
            }
            Txt { anchors.right: parent.right; anchors.rightMargin: 20; anchors.top: parent.top; anchors.topMargin: Rink.lcars ? -6 : 0
                  height: Rink.lcars ? 20 : parent.height; u: true; px: 12; color: Rink.mute
                  text: win.rcp ? qsTr("F1–F8 pads · Space pause · Esc stop music") : qsTr("F1–F8 slots · Space pause · Esc fade") }
        }

        Toast { id: toast; anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; anchors.bottomMargin: 54 }
    }
}
