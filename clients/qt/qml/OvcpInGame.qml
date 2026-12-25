import QtQuick
import QtQuick.Controls
import Ovdj.Core

// In-game on OVCP (issue #14, DC-21 to DC-33): the reference look of the approved mockups (design/ux/14-*.png), the
// behaviour of the web screen (clients/ovcp-web). It draws only from the server (OvcpGame); no layer numbers, channels
// or OVCP terms show (DC-22).
Rectangle {
    id: screen
    objectName: "ovcp-ingame"
    color: OvcpLook.light ? "#eee8d5" : "#0b1a20"
    focus: true
    /// Go to another view of the app (Planning, Tracks…), on the same server.
    signal go(string view)
    property alias bar: top
    // the shortcuts come in one after the other (#236); they take presses all the while
    property real entering: 1
    NumberAnimation { id: come; target: screen; property: "entering"; from: 0; to: 1; duration: 250 }
    function enter() { if (Util.animate) come.restart() }
    /// How far shortcut `i` of `n` has come in, 0 to 1: each takes 140 ms.
    function came(i, n) { const q = Math.max(0, Math.min(1, (entering * 250 - i * Math.min(18, 110 / Math.max(1, n))) / 140)); return 1 - Math.pow(1 - q, 3) }
    Component.onCompleted: enter()
    /// Esc closes what is open over the screen first: the arranging, as Cancel does (#255), the headphones' sliders or the
    /// score's editor (#216): true when it did.
    function escaped() {
        if (GameTypes.arranging) { GameTypes.arrangeDone(false); return true }
        if (top.escaped()) return true
        const was = score.visible
        if (was) OvcpGame.closeScoreEditor()
        return was
    }
    Component.onDestruction: GameTypes.arrangeDone(true) // to another page: what was dragged is kept, as with Done
    readonly property bool small: height < 800
    readonly property bool offline: !OvcpGame.up

    // F1–F8 play the shortcuts, Space does what a press of the playing one does (#152), Esc stops the music
    Keys.onPressed: (e) => {
        if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier)) return
        if (e.key >= Qt.Key_F1 && e.key <= Qt.Key_F8) { OvcpGame.tapSlot(e.key - Qt.Key_F1); e.accepted = true }
        else if (e.key === Qt.Key_Space) { OvcpGame.space(); e.accepted = true }
        else if (e.key === Qt.Key_Escape) { if (!screen.escaped()) OvcpGame.stopMusic(); e.accepted = true }
    }

    OvcpBackdrop { anchors.fill: parent }
    OvcpTopBar { id: top; width: parent.width; z: 6; open: true }
    OvcpNav { id: nav; y: top.height; height: parent.height - y; z: 5; view: "in-game"; onGo: (v) => screen.go(v) }

    // ---------- what the arena hears, from Now playing up behind the bar ----------
    Item {
        visible: play.visible
        x: nav.width; width: parent.width - x; height: top.height + play.padT + np.height
        opacity: screen.offline ? .35 : 1
        Rectangle { x: -nav.width; width: screen.width; height: parent.height + 30
                    gradient: Gradient { GradientStop { position: 0; color: OvcpLook.bar } GradientStop { position: .6; color: OvcpLook.bar } GradientStop { position: 1; color: "transparent" } } }
        SoundLandscape { objectName: "ovcp-landscape"; source: Ovcp; light: OvcpLook.light
                         opacity: moving ? 1 : .3; Behavior on opacity { NumberAnimation { duration: 600 } }
                         x: play.padL + np.height; width: np.width - np.height - meter.width - 14; height: parent.height }
    }

    // ---------- the stage ----------
    Item {
        id: stage
        x: nav.width; y: top.height
        width: parent.width - x; height: parent.height - y
        Item {
            id: play
            width: parent.width
            height: (!sheet.visible ? parent.height - 42 : sheet.mode !== "max" ? sheet.y : parent.height)
            opacity: screen.offline ? .35 : 1
            enabled: !screen.offline
            visible: !(sheet.visible && sheet.mode === "max")
            readonly property int padL: 20
            readonly property int padT: screen.small ? 14 : 16
            readonly property int padB: screen.small ? 10 : 12
            readonly property int sideW: 324
            readonly property int leftW: width - 2 * padL - sideW - 16
            // where the operator put it (#123), on a grid over the shortcuts and the right column together; else `standard`
            readonly property var arranged: GameTypes.arranged
            readonly property real cellW: (width - 2 * padL + 12) / 32
            readonly property real cellH: (padcol.height + 12) / 24
            function spot(id, standard) {
                const b = arranged[id]
                return b ? Qt.rect(b.x * cellW, b.y * cellH, b.w * cellW - 12, b.h * cellH - 12) : standard
            }
            /// The same for the right column's, which begins further to the right.
            function sideSpot(id, y, h) {
                const b = arranged[id]
                return b ? Qt.rect(b.x * cellW - (side.x - padcol.x), b.y * cellH, b.w * cellW - 12, b.h * cellH - 12) : Qt.rect(0, y, side.width, h)
            }

            // now playing
            Rectangle {
                id: np
                objectName: "ovcp-np"
                x: play.padL; y: play.padT; width: play.width - 2 * play.padL; height: 108
                color: "transparent"
                readonly property var n: OvcpGame.now
                OvcpFadeCover {
                    id: npCover
                    objectName: "ovcp-np-cover"
                    fade: () => np.n.fade || 0
                    anchors.verticalCenter: parent.verticalCenter; width: 96; height: 96; radius: 10; side: 96
                    song: np.n.has ? np.n.clip : ""
                    Rectangle { anchors.fill: parent; radius: 10; visible: !np.n.has; color: OvcpLook.light ? "#e6dfc8" : Qt.rgba(26 / 255, 49 / 255, 56 / 255, .8) }
                }
                // how loud the arena is (#109): not for Spotify, whose sound is never measured
                LevelMeter {
                    id: meter
                    objectName: "ovcp-meter"
                    source: Ovcp; channel: OvcpGame.music; light: OvcpLook.light
                    target: OvcpGame.loudnessOn ? OvcpGame.loudness : 0
                    width: 118; height: 118; anchors.right: parent.right; anchors.verticalCenter: npCover.verticalCenter
                    visible: !(np.n.has && (np.n.clip || "").match(/^(spotify|venue):/))
                    scale: 1 + .035 * (Pulse.frame, Pulse.at(np.n.addr || "")) // on the beat (#406)
                }
                Item {
                    anchors.left: npCover.right; anchors.leftMargin: 18; anchors.right: meter.left; anchors.rightMargin: 14
                    anchors.top: parent.top; anchors.topMargin: 6; height: parent.height - 28
                    Row {
                        id: npTop
                        width: parent.width; spacing: 12
                        Text { id: npTitle; style: Text.Outline; styleColor: OvcpLook.bg; objectName: "ovcp-np-title"; text: np.n.title || qsTr("Nothing playing"); textFormat: Text.PlainText; elide: Text.ElideRight
                               width: Math.min(implicitWidth, parent.width - npLane.width - npRight.width - 40)
                               color: np.n.has ? OvcpLook.text : OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 25; font.weight: np.n.has ? Font.Bold : Font.Medium }
                        Text { id: npLane; objectName: "ovcp-np-lane"; style: Text.Outline; styleColor: OvcpLook.bg; text: np.n.lane || ""; textFormat: Text.PlainText; color: OvcpLook.home; font.family: OvcpLook.font; font.pixelSize: 16
                               font.weight: Font.DemiBold; anchors.baseline: npTitle.baseline }
                    }
                    // what the scripts tell (#414): it covers no text and no key; a press closes it here, and it goes by itself
                    Row {
                        id: told
                        objectName: "ovcp-alerts"
                        readonly property int count: Math.min(2, Automations.alerts.length)
                        visible: count > 0
                        y: 38; spacing: 12
                        Repeater {
                            model: told.count
                            Rectangle {
                                id: one
                                required property int index
                                readonly property var is: Automations.alerts[index] || ({})
                                property string text: is.text || ""
                                objectName: "ovcp-alert-" + index
                                width: Math.min((told.parent.width - 12 * (told.count - 1)) / told.count, 16 + 34 + alText.implicitWidth + (alTime.visible ? alTime.width + 14 : 0) + 40)
                                height: 46; radius: 10
                                color: shut.containsMouse ? Qt.lighter(OvcpLook.home, 1.08) : OvcpLook.home
                                OvcpIcon { x: 14; anchors.verticalCenter: parent.verticalCenter; size: 22; stroke: 2; name: "bell"; color: OvcpLook.bg }
                                Text { id: alTime; objectName: "ovcp-alert-time-" + one.index; x: 46; anchors.verticalCenter: parent.verticalCenter; visible: text !== ""; text: one.is.time || ""
                                       color: OvcpLook.bg; font.family: OvcpLook.font; font.pixelSize: 26; font.weight: Font.Bold; font.features: ({ "tnum": 1 }) }
                                Text { id: alText; x: alTime.visible ? alTime.x + alTime.width + 14 : 46; width: one.width - x - 38; height: parent.height; verticalAlignment: Text.AlignVCenter
                                       text: one.text; textFormat: Text.PlainText; elide: Text.ElideRight; color: OvcpLook.bg; font.family: OvcpLook.font; font.weight: Font.Bold
                                       font.pixelSize: 19; fontSizeMode: Text.HorizontalFit; minimumPixelSize: 14 }
                                OvcpIcon { anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; size: 15; stroke: 2.6; name: "M6 6l12 12M18 6L6 18"; color: OvcpLook.bg }
                                MouseArea { id: shut; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: Automations.closeAlert(one.is.id) }
                            }
                        }
                    }
                    Row {
                        id: npRight
                        anchors.right: parent.right; spacing: 12
                        Text { objectName: "ovcp-np-time"; style: Text.Outline; styleColor: OvcpLook.bg; text: np.n.time || ""; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 20; font.weight: Font.DemiBold
                               anchors.verticalCenter: parent.verticalCenter }
                        OvcpPress {
                            id: pz
                            objectName: "ovcp-pause"
                            key: "pause"; radius: 9
                            visible: !!np.n.has
                            property string text: np.n.paused ? "▶ " + qsTr("Resume") : "❚❚ " + qsTr("Pause")
                            width: pzt.implicitWidth + 26; height: 28
                            onTapped: OvcpGame.pauseResume()
                            Rectangle { anchors.fill: parent; radius: 9; color: OvcpLook.panel; border.color: OvcpLook.line; border.width: 1.5 }
                            Text { id: pzt; anchors.centerIn: parent; text: pz.text; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15; font.weight: Font.Bold }
                        }
                    }
                }
            }

            // the pads
            Item {
                id: padcol
                x: play.padL; y: np.y + np.height + 10
                width: play.leftW; height: play.height - y - play.padB
                // again whenever the pads come or go
                readonly property var lay: (OvcpGame.slotCount, OvcpGame.padLayout(height))
                readonly property int rows: lay.rows
                readonly property real cellW: (width - 3 * 12) / 4
                readonly property real cellH: (lay.slotH - (rows - 1) * 12) / rows
                Item {
                    id: pads
                    objectName: "ovcp-pads"
                    width: parent.width; height: padcol.lay.slotH
                    Repeater {
                        model: OvcpGame.pads
                        OvcpPad {
                            required property int index
                            required property bool wide
                            readonly property int cell: index === 0 ? 0 : index + 1
                            readonly property rect at: play.spot(addr, Qt.rect((cell % 4) * (padcol.cellW + 12), Math.floor(cell / 4) * (padcol.cellH + 12),
                                                                                wide ? 2 * padcol.cellW + 12 : padcol.cellW, padcol.cellH))
                            x: at.x; y: at.y; width: at.width; height: at.height
                            readonly property real came: screen.came(index, OvcpGame.pads.count)
                            opacity: came; transform: Translate { y: (1 - came) * 26 }
                        }
                    }
                }
                // a server with no pads (or no channels) says so; with channels, the standard game type in one click (#49)
                Rectangle {
                    objectName: "ovcp-nosetup"
                    visible: OvcpGame.setupNote !== ""
                    width: parent.width; height: 120; radius: 14
                    color: OvcpLook.panel; border.color: OvcpLook.line; border.width: 1.5
                    Column {
                        anchors.centerIn: parent; spacing: 14
                        Text { objectName: "ovcp-nosetup-text"; text: OvcpGame.setupNote; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 19
                               anchors.horizontalCenter: parent.horizontalCenter }
                        OvcpPress {
                            objectName: "ovcp-loadstd"
                            visible: OvcpGame.empty
                            key: "loadstd"; radius: 10
                            width: std.implicitWidth + 40; height: 44
                            anchors.horizontalCenter: parent.horizontalCenter
                            property string text: std.text
                            onTapped: GameTypes.loadStandard()
                            Rectangle { anchors.fill: parent; radius: 10; color: OvcpLook.acc }
                            Text { id: std; anchors.centerIn: parent; text: qsTr("Load the standard game type"); color: OvcpLook.onacc
                                   font.family: OvcpLook.font; font.pixelSize: 17; font.weight: Font.DemiBold }
                        }
                    }
                }
            }

            // the right column, level with the pads: Announce (never taller than the slot pads), Stop music, Stop now
            Item {
                id: side
                objectName: "ovcp-side"
                x: play.width - play.padL - play.sideW; y: padcol.y
                width: play.sideW; height: play.height - y - play.padB
                // where the Game sheet leaves little room these give way, then Announce: Stop now is always whole and free (#261)
                readonly property int buttonH: Math.max(44, Math.min(screen.small ? 64 : 80, Math.floor((height - 110 - lastH - 3 * 14) / 2)))
                readonly property int lastH: screen.small ? 48 : 54
                readonly property int restH: 2 * buttonH + lastH + 3 * 14
                OvcpPress {
                    id: ann
                    objectName: "ovcp-announce"
                    key: "ann"; radius: 14
                    readonly property int standardH: Math.max(60, Math.min(Math.max(110, padcol.lay.slotH + 0), side.height - side.restH))
                    readonly property rect at: play.sideSpot("announce", 0, standardH)
                    x: at.x; y: at.y; width: at.width; height: at.height
                    readonly property bool on: !!OvcpGame.announce.on
                    property string text: OvcpGame.announce.title || qsTr("Announce")
                    // with a microphone (#158) it is held; then what is let go is no tap
                    property bool held: false
                    onPressedChanged: pressed ? held = OvcpGame.talk(true) : held && OvcpGame.talk(false)
                    onTapped: if (!held) OvcpGame.announcePress()
                    Rectangle {
                        anchors.fill: parent; radius: 14
                        border.color: ann.on ? OvcpLook.alert : OvcpLook.acc; border.width: 2
                        gradient: Gradient {
                            GradientStop { position: 0; color: ann.on ? OvcpLook.alert : OvcpLook.annTop }
                            GradientStop { position: 1; color: ann.on ? OvcpLook.alert : OvcpLook.annBottom }
                        }
                    }
                    Column {
                        anchors.centerIn: parent; spacing: 4
                        OvcpIcon { visible: ann.height >= 130; name: "mic"; size: 46; stroke: 1.6; color: ann.on ? OvcpLook.onalert : OvcpLook.text; anchors.horizontalCenter: parent.horizontalCenter }
                        Text { text: ann.text; color: ann.on ? OvcpLook.onalert : OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: screen.small ? 28 : 31
                               font.weight: Font.Bold; anchors.horizontalCenter: parent.horizontalCenter }
                        Text { text: OvcpGame.announce.sub || ""; color: ann.on ? OvcpLook.onalert : OvcpLook.annsub; font.family: OvcpLook.font; font.pixelSize: 16
                               objectName: "ovcp-announce-sub"; width: Math.min(implicitWidth, ann.width - 20); wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignHCenter
                               anchors.horizontalCenter: parent.horizontalCenter }
                        // how late the arena hears it: from about 50 ms on it is hard to talk
                        Text { objectName: "ovcp-voice-delay"; visible: !!OvcpGame.announce.talks && DeskSound.voiceDelay > 0
                               text: DeskSound.voiceDelay > 55 ? qsTr("Heard %1 ms late").arg(DeskSound.voiceDelay) : qsTr("Heard after %1 ms").arg(DeskSound.voiceDelay)
                               color: OvcpLook.onalert; font.family: OvcpLook.font; font.pixelSize: 14; font.weight: DeskSound.voiceDelay > 55 ? Font.Bold : Font.Normal
                               anchors.horizontalCenter: parent.horizontalCenter }
                    }
                    // the voice, so that a silent microphone is seen
                    Rectangle {
                        objectName: "ovcp-voice-level"
                        visible: !!OvcpGame.announce.talks
                        x: 14; width: parent.width - 28; height: 5; radius: 3; anchors.bottom: parent.bottom; anchors.bottomMargin: 10; color: Qt.alpha(OvcpLook.onalert, .25)
                        Rectangle { height: 5; radius: 3; color: OvcpLook.onalert; opacity: DeskSound.micOpen ? 1 : .4; width: parent.width * Math.max(0, Math.min(1, (DeskSound.micLevel + 60) / 60)) }
                    }
                }
                // the song that plays goes over to another shortcut's (#220): gray without one set
                OvcpPress {
                    id: over
                    objectName: "ovcp-handover"
                    key: "handover"
                    readonly property var h: OvcpGame.handover
                    property string text: h.says
                    enabled: h.can
                    readonly property rect at: play.sideSpot("handover", ann.standardH + 14, side.buttonH)
                    x: at.x; y: at.y; width: at.width; height: at.height
                    onTapped: OvcpGame.handOver()
                    Rectangle { anchors.fill: parent; radius: 13; color: over.h.can ? OvcpLook.annBottom : OvcpLook.panel; border.color: over.h.can ? OvcpLook.acc : OvcpLook.line; border.width: 1.5 }
                    Column {
                        anchors.centerIn: parent; spacing: 2; opacity: over.h.can ? 1 : .5
                        Row { id: overRow; spacing: 11; anchors.horizontalCenter: parent.horizontalCenter
                            OvcpIcon { objectName: "ovcp-handover-icon"; name: over.h.onBeat ? "beat" : "handover"; size: 23; color: OvcpLook.text; anchors.verticalCenter: parent.verticalCenter }
                            Text { id: overName; text: qsTr("Hand over"); color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 20; font.weight: Font.Bold }
                            // to which, as on the shortcut that plays (#330); without room for it the line under says it
                            LaneThen { id: overTo; objectName: "ovcp-handover-to"; height: 26; most: over.width - overName.width - 23 - 2 * 11 - 20; anchors.verticalCenter: parent.verticalCenter
                                       visible: over.h.can && most >= 100; then: ({name: over.h.to, icon: over.h.icon, color: over.h.color}) } }
                        Text { visible: over.height >= 50; text: overTo.visible ? over.h.how.charAt(0).toUpperCase() + over.h.how.slice(1) : over.text; textFormat: Text.PlainText; color: over.h.can ? OvcpLook.annsub : OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 14
                               width: over.width - 20; wrapMode: Text.WordWrap; maximumLineCount: 2; lineHeight: .9; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; anchors.horizontalCenter: parent.horizontalCenter }
                    }
                }
                OvcpPress {
                    id: stop
                    objectName: "ovcp-stop"
                    key: "stop"
                    property string text: qsTr("Stop music")
                    readonly property rect at: play.sideSpot("stop", ann.standardH + side.buttonH + 28, side.buttonH)
                    x: at.x; y: at.y; width: at.width; height: at.height
                    onTapped: OvcpGame.stopMusic()
                    Rectangle { anchors.fill: parent; radius: 13; color: OvcpLook.panel; border.color: OvcpLook.line; border.width: 1.5 }
                    Column {
                        anchors.centerIn: parent; spacing: 2
                        Row { spacing: 11; anchors.horizontalCenter: parent.horizontalCenter
                            Rectangle { width: 15; height: 15; radius: 2; color: OvcpLook.text; anchors.verticalCenter: parent.verticalCenter }
                            Text { text: qsTr("Stop music"); color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 20; font.weight: Font.Bold } }
                        Text { visible: stop.height >= 50; text: qsTr("Fades out"); color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 14; anchors.horizontalCenter: parent.horizontalCenter }
                    }
                }
                OvcpPress {
                    id: stopNow
                    objectName: "ovcp-stopnow"
                    key: "stopnow"; radius: 11
                    property string text: qsTr("Stop now")
                    readonly property rect at: play.sideSpot("stopnow", ann.standardH + 2 * side.buttonH + 42, side.lastH)
                    x: at.x; y: at.y; width: at.width; height: at.height
                    onTapped: OvcpGame.stopNow()
                    Rectangle { anchors.fill: parent; radius: 11; color: snh.hovered ? Qt.rgba(224 / 255, 96 / 255, 90 / 255, .12) : "transparent"
                                border.color: Qt.rgba(224 / 255, 96 / 255, 90 / 255, .75); border.width: 1.5 }
                    HoverHandler { id: snh }
                    Row {
                        anchors.centerIn: parent; spacing: 10
                        Text { text: qsTr("Stop now"); color: OvcpLook.stopnow; font.family: OvcpLook.font; font.pixelSize: 16; font.weight: Font.Bold }
                        Text { visible: stopNow.width > 270; text: qsTr("Cuts all sound at once, no fade"); color: OvcpLook.stopnow2; font.family: OvcpLook.font; font.pixelSize: 13
                               anchors.baseline: parent.children[0].baseline }
                    }
                }
            }

            Loader {
                active: GameTypes.arranging
                x: play.padL; y: np.y; z: 20; width: play.width - 2 * play.padL; height: play.height - y - play.padB
                onLoaded: if (sheet.mode === "max") OvcpGame.setSheetMode("open") // else it is all behind the Game sheet
                sourceComponent: Component { ArrangeInGame { under: padcol.y - np.y; cellW: play.cellW; cellH: play.cellH; blocks: play.arranged } }
            }
        }

        OvcpSheet {
            id: sheet
            visible: !!OvcpGame.sheet.show
            stage: stage
            ring: ring
            width: parent.width
            y: mode === "max" ? 0 : parent.height - height
            z: 3
            opacity: screen.offline ? .35 : 1
            Rectangle { visible: sheet.mode === "max"; anchors.fill: parent; z: -1
                gradient: Gradient { GradientStop { position: 0; color: Qt.rgba(15 / 255, 36 / 255, 43 / 255, .96) } GradientStop { position: 38 / sheet.height; color: "#0d1f26" } } }
        }
    }

    // no Game sheet: the score alone, where its strip would be
    Item {
        visible: !sheet.visible
        x: nav.width; width: parent.width - x; height: 38; y: parent.height - height; z: 4
        opacity: screen.offline ? .35 : 1; enabled: !screen.offline
        Loader { active: !sheet.visible; anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; sourceComponent: Component { OvcpScoreTab { } } }
    }
    OvcpScoreEditor { id: score; z: 12; x: nav.width + (parent.width - nav.width - width) / 2
                     y: sheet.visible && sheet.mode === "max" ? top.height + 46 : stage.y + (sheet.visible ? sheet.y : stage.height - 38) - height - 8 }

    // ---------- banners ----------
    Rectangle {
        id: down
        objectName: "ovcp-offline"
        visible: screen.offline
        readonly property bool stranger: Ovcp.access === "none"
        property string text: stranger ? qsTr("This computer is not paired with the server yet. Press here to pair it.") : OvcpGame.wasUp ? qsTr("Offline — reconnecting… The screen shows what it last knew.") : qsTr("Connecting to %1… The screen shows what it last knew.").arg(Names.product)
        anchors.horizontalCenter: parent.horizontalCenter; y: 84; z: 20
        width: dt.implicitWidth + 56; height: dt.implicitHeight + 28; radius: 8; color: "#e8dcb3"
        Text { id: dt; anchors.centerIn: parent; text: down.text; color: "#2e2717"; font.family: OvcpLook.font; font.pixelSize: 18; font.weight: Font.Bold }
        MouseArea { anchors.fill: parent; enabled: down.stranger; cursorShape: Qt.PointingHandCursor; onClicked: { AppSettings.setupTab = "server"; screen.go("settings") } }
    }
    // The sound output: red while it is lost (with the standby's button, #60), calm while on standby (with the
    // button to switch back once the main output is back).
    Rectangle {
        id: sb
        objectName: "ovcp-sound-banner"
        visible: !screen.offline && (OvcpGame.sound.banner || "") !== ""
        property string text: OvcpGame.sound.banner || ""
        readonly property bool calm: OvcpGame.sound.kind === "standby"
        readonly property bool hasButton: (OvcpGame.sound.button || "") !== ""
        anchors.horizontalCenter: parent.horizontalCenter; y: 84; z: 20
        width: Math.min(sbt.implicitWidth + 40 + (hasButton ? sbb.width + 18 : 0), screen.width * .7)
        height: Math.max(sbt.implicitHeight, hasButton ? sbb.height : 0) + 18; radius: 8; color: calm ? "#e8dcb3" : OvcpLook.danger
        Text { id: sbt; anchors.left: parent.left; anchors.leftMargin: 20; anchors.verticalCenter: parent.verticalCenter
               width: Math.min(implicitWidth, sb.width - 40 - (sb.hasButton ? sbb.width + 18 : 0)); elide: Text.ElideRight; textFormat: Text.PlainText
               text: sb.text; color: sb.calm ? "#2e2717" : "white"; font.family: OvcpLook.font; font.pixelSize: 16; font.weight: Font.Bold }
        OvcpPress {
            id: sbb
            objectName: "ovcp-sound-button"
            visible: sb.hasButton
            key: OvcpGame.sound.press === "back" ? "standby-back" : "standby"; radius: 8
            property string text: OvcpGame.sound.button || ""
            anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
            width: sbbt.implicitWidth + 32; height: 40
            onTapped: OvcpGame.standbyPress(OvcpGame.sound.press)
            Rectangle { anchors.fill: parent; radius: 8; color: sb.calm ? "transparent" : "white"; border.color: sb.calm ? "#2e2717" : "white"; border.width: 1.5 }
            Text { id: sbbt; anchors.centerIn: parent; text: sbb.text; textFormat: Text.PlainText; color: sb.calm ? "#2e2717" : "#8a2420"
                   font.family: OvcpLook.font; font.pixelSize: 16; font.weight: Font.Bold }
        }
    }

    OvcpRing { id: ring; z: 50 }

    Toast { id: toast; objectName: "ovcp-toast"; anchors.centerIn: parent; z: 60 }
    Connections { target: OvcpGame; function onToast(t) { toast.show(t) } }
}
