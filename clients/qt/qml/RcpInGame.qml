import QtQuick
import QtQuick.Controls
import Ovdj.Core

// In-game on RCP (issue #14, DC-21 to DC-33): the reference look of the approved mockups (design/ux/14-*.png), the
// behaviour of the web screen (clients/rcp-web). It draws only from the server (RcpGame); no layer numbers, channels
// or RCP terms show (DC-22).
Rectangle {
    id: screen
    objectName: "rcp-ingame"
    color: RcpLook.light ? "#eee8d5" : "#0b1a20"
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
        if (was) RcpGame.closeScoreEditor()
        return was
    }
    Component.onDestruction: GameTypes.arrangeDone(true) // to another page: what was dragged is kept, as with Done
    readonly property bool small: height < 800
    readonly property bool offline: !RcpGame.up

    // F1–F8 play the shortcuts, Space does what a press of the playing one does (#152), Esc stops the music
    Keys.onPressed: (e) => {
        if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier)) return
        if (e.key >= Qt.Key_F1 && e.key <= Qt.Key_F8) { RcpGame.tapSlot(e.key - Qt.Key_F1); e.accepted = true }
        else if (e.key === Qt.Key_Space) { RcpGame.space(); e.accepted = true }
        else if (e.key === Qt.Key_Escape) { if (!screen.escaped()) RcpGame.stopMusic(); e.accepted = true }
    }

    RcpBackdrop { anchors.fill: parent }
    RcpTopBar { id: top; width: parent.width; z: 6; open: true }
    RcpNav { id: nav; y: top.height; height: parent.height - y; z: 5; view: "in-game"; onGo: (v) => screen.go(v) }

    // ---------- what the arena hears, from Now playing up behind the bar ----------
    Item {
        visible: play.visible
        x: nav.width; width: parent.width - x; height: top.height + play.padT + np.height
        opacity: screen.offline ? .35 : 1
        Rectangle { x: -nav.width; width: screen.width; height: parent.height + 30
                    gradient: Gradient { GradientStop { position: 0; color: RcpLook.bar } GradientStop { position: .6; color: RcpLook.bar } GradientStop { position: 1; color: "transparent" } } }
        SoundLandscape { objectName: "rcp-landscape"; source: Rcp; light: RcpLook.light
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
                objectName: "rcp-np"
                x: play.padL; y: play.padT; width: play.width - 2 * play.padL; height: 108
                color: "transparent"
                readonly property var n: RcpGame.now
                RcpFadeCover {
                    id: npCover
                    objectName: "rcp-np-cover"
                    fade: () => np.n.fade || 0
                    anchors.verticalCenter: parent.verticalCenter; width: 96; height: 96; radius: 10; side: 96
                    song: np.n.has ? np.n.clip : ""
                    Rectangle { anchors.fill: parent; radius: 10; visible: !np.n.has; color: RcpLook.light ? "#e6dfc8" : Qt.rgba(26 / 255, 49 / 255, 56 / 255, .8) }
                }
                // how loud the arena is (#109): not for Spotify, whose sound is never measured
                LevelMeter {
                    id: meter
                    objectName: "rcp-meter"
                    source: Rcp; channel: RcpGame.music; light: RcpLook.light
                    target: RcpGame.loudnessOn ? RcpGame.loudness : 0
                    width: 118; height: 118; anchors.right: parent.right; anchors.verticalCenter: npCover.verticalCenter
                    visible: !(np.n.has && (np.n.clip || "").match(/^(spotify|venue):/))
                }
                Item {
                    anchors.left: npCover.right; anchors.leftMargin: 18; anchors.right: meter.left; anchors.rightMargin: 14
                    anchors.top: parent.top; anchors.topMargin: 6; height: parent.height - 28
                    Row {
                        id: npTop
                        width: parent.width; spacing: 12
                        Text { id: npTitle; style: Text.Outline; styleColor: RcpLook.bg; objectName: "rcp-np-title"; text: np.n.title || qsTr("Nothing playing"); textFormat: Text.PlainText; elide: Text.ElideRight
                               width: Math.min(implicitWidth, parent.width - npLane.width - npRight.width - 40)
                               color: np.n.has ? RcpLook.text : RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 25; font.weight: np.n.has ? Font.Bold : Font.Medium }
                        Text { id: npLane; objectName: "rcp-np-lane"; style: Text.Outline; styleColor: RcpLook.bg; text: np.n.lane || ""; textFormat: Text.PlainText; color: RcpLook.home; font.family: RcpLook.font; font.pixelSize: 16
                               font.weight: Font.DemiBold; anchors.baseline: npTitle.baseline }
                    }
                    Row {
                        id: npRight
                        anchors.right: parent.right; spacing: 12
                        Text { objectName: "rcp-np-time"; style: Text.Outline; styleColor: RcpLook.bg; text: np.n.time || ""; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 20; font.weight: Font.DemiBold
                               anchors.verticalCenter: parent.verticalCenter }
                        RcpPress {
                            id: pz
                            objectName: "rcp-pause"
                            key: "pause"; radius: 9
                            visible: !!np.n.has
                            property string text: np.n.paused ? "▶ " + qsTr("Resume") : "❚❚ " + qsTr("Pause")
                            width: pzt.implicitWidth + 26; height: 28
                            onTapped: RcpGame.pauseResume()
                            Rectangle { anchors.fill: parent; radius: 9; color: RcpLook.panel; border.color: RcpLook.line; border.width: 1.5 }
                            Text { id: pzt; anchors.centerIn: parent; text: pz.text; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 15; font.weight: Font.Bold }
                        }
                    }
                }
            }

            // the pads: slot pads, and one row of sound-effect pads when there is room
            Item {
                id: padcol
                x: play.padL; y: np.y + np.height + 10
                width: play.leftW; height: play.height - y - play.padB
                // again whenever the pads or sound-effect pads come or go
                readonly property var lay: (RcpGame.presets.count, RcpGame.slotCount, RcpGame.padLayout(height, width))
                readonly property int rows: lay.rows
                readonly property real cellW: (width - 3 * 12) / 4
                readonly property real cellH: (lay.slotH - (rows - 1) * 12) / rows
                Item {
                    id: pads
                    objectName: "rcp-pads"
                    width: parent.width; height: padcol.lay.slotH
                    Repeater {
                        model: RcpGame.pads
                        RcpPad {
                            required property int index
                            required property bool wide
                            readonly property int cell: index === 0 ? 0 : index + 1
                            readonly property rect at: play.spot(addr, Qt.rect((cell % 4) * (padcol.cellW + 12), Math.floor(cell / 4) * (padcol.cellH + 12),
                                                                                wide ? 2 * padcol.cellW + 12 : padcol.cellW, padcol.cellH))
                            x: at.x; y: at.y; width: at.width; height: at.height
                            readonly property real came: screen.came(index, RcpGame.pads.count)
                            opacity: came; transform: Translate { y: (1 - came) * 26 }
                        }
                    }
                }
                // a server with no pads (or no channels) says so; with channels, the standard game type in one click (#49)
                Rectangle {
                    objectName: "rcp-nosetup"
                    visible: RcpGame.setupNote !== ""
                    width: parent.width; height: 120; radius: 14
                    color: RcpLook.panel; border.color: RcpLook.line; border.width: 1.5
                    Column {
                        anchors.centerIn: parent; spacing: 14
                        Text { objectName: "rcp-nosetup-text"; text: RcpGame.setupNote; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 19
                               anchors.horizontalCenter: parent.horizontalCenter }
                        RcpPress {
                            objectName: "rcp-loadstd"
                            visible: RcpGame.empty
                            key: "loadstd"; radius: 10
                            width: std.implicitWidth + 40; height: 44
                            anchors.horizontalCenter: parent.horizontalCenter
                            property string text: std.text
                            onTapped: GameTypes.loadStandard()
                            Rectangle { anchors.fill: parent; radius: 10; color: RcpLook.acc }
                            Text { id: std; anchors.centerIn: parent; text: qsTr("Load the standard game type"); color: RcpLook.onacc
                                   font.family: RcpLook.font; font.pixelSize: 17; font.weight: Font.DemiBold }
                        }
                    }
                }
                Item {
                    id: presets
                    objectName: "rcp-presets"
                    readonly property bool own: !!play.arranged["sounds"]
                    readonly property rect at: play.spot("sounds", Qt.rect(0, pads.height + 12, padcol.width, 54))
                    visible: own || padcol.lay.show
                    x: at.x; y: at.y; width: at.width; height: at.height
                    // arranged: as many rows as there is room for
                    readonly property int across: own ? Math.max(1, Math.floor((width + 10) / 160)) : padcol.lay.across
                    readonly property int high: Math.min(54, height)
                    readonly property int lines: Math.max(1, Math.floor((height + 10) / (high + 10)))
                    readonly property real w: (width - (across - 1) * 10) / across
                    Repeater {
                        model: RcpGame.presets
                        RcpPreset {
                            required property int index
                            visible: index < presets.across * presets.lines
                            x: index % presets.across * (presets.w + 10); y: Math.floor(index / presets.across) * (presets.high + 10); width: presets.w; height: presets.high
                            readonly property real came: screen.came(RcpGame.pads.count + index, RcpGame.pads.count + presets.across * presets.lines)
                            opacity: (empty ? .55 : 1) * came; transform: Translate { y: (1 - came) * 26 }
                        }
                    }
                }
            }

            // the right column, level with the pads: Announce (never taller than the slot pads), Stop music, Stop now
            Item {
                id: side
                objectName: "rcp-side"
                x: play.width - play.padL - play.sideW; y: padcol.y
                width: play.sideW; height: play.height - y - play.padB
                // where the Game sheet leaves little room these give way, then Announce: Stop now is always whole and free (#261)
                readonly property int buttonH: Math.max(44, Math.min(screen.small ? 64 : 80, Math.floor((height - 110 - lastH - 3 * 14) / 2)))
                readonly property int lastH: screen.small ? 48 : 54
                readonly property int restH: 2 * buttonH + lastH + 3 * 14
                RcpPress {
                    id: ann
                    objectName: "rcp-announce"
                    key: "ann"; radius: 14
                    readonly property int standardH: Math.max(60, Math.min(Math.max(110, padcol.lay.slotH + 0), side.height - side.restH))
                    readonly property rect at: play.sideSpot("announce", 0, standardH)
                    x: at.x; y: at.y; width: at.width; height: at.height
                    readonly property bool on: !!RcpGame.announce.on
                    property string text: RcpGame.announce.title || qsTr("Announce")
                    // with a microphone (#158) it is held; then what is let go is no tap
                    property bool held: false
                    onPressedChanged: pressed ? held = RcpGame.talk(true) : held && RcpGame.talk(false)
                    onTapped: if (!held) RcpGame.announcePress()
                    Rectangle {
                        anchors.fill: parent; radius: 14
                        border.color: ann.on ? RcpLook.alert : RcpLook.acc; border.width: 2
                        gradient: Gradient {
                            GradientStop { position: 0; color: ann.on ? RcpLook.alert : RcpLook.annTop }
                            GradientStop { position: 1; color: ann.on ? RcpLook.alert : RcpLook.annBottom }
                        }
                    }
                    Column {
                        anchors.centerIn: parent; spacing: 4
                        RcpIcon { visible: ann.height >= 130; name: "mic"; size: 46; stroke: 1.6; color: ann.on ? RcpLook.onalert : RcpLook.text; anchors.horizontalCenter: parent.horizontalCenter }
                        Text { text: ann.text; color: ann.on ? RcpLook.onalert : RcpLook.text; font.family: RcpLook.font; font.pixelSize: screen.small ? 28 : 31
                               font.weight: Font.Bold; anchors.horizontalCenter: parent.horizontalCenter }
                        Text { text: RcpGame.announce.sub || ""; color: ann.on ? RcpLook.onalert : RcpLook.annsub; font.family: RcpLook.font; font.pixelSize: 16
                               objectName: "rcp-announce-sub"; width: Math.min(implicitWidth, ann.width - 20); wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignHCenter
                               anchors.horizontalCenter: parent.horizontalCenter }
                        // how late the arena hears it: from about 50 ms on it is hard to talk
                        Text { objectName: "rcp-voice-delay"; visible: !!RcpGame.announce.talks && DeskSound.voiceDelay > 0
                               text: DeskSound.voiceDelay > 55 ? qsTr("Heard %1 ms late").arg(DeskSound.voiceDelay) : qsTr("Heard after %1 ms").arg(DeskSound.voiceDelay)
                               color: RcpLook.onalert; font.family: RcpLook.font; font.pixelSize: 14; font.weight: DeskSound.voiceDelay > 55 ? Font.Bold : Font.Normal
                               anchors.horizontalCenter: parent.horizontalCenter }
                    }
                    // the voice, so that a silent microphone is seen
                    Rectangle {
                        objectName: "rcp-voice-level"
                        visible: !!RcpGame.announce.talks
                        x: 14; width: parent.width - 28; height: 5; radius: 3; anchors.bottom: parent.bottom; anchors.bottomMargin: 10; color: Qt.alpha(RcpLook.onalert, .25)
                        Rectangle { height: 5; radius: 3; color: RcpLook.onalert; opacity: DeskSound.micOpen ? 1 : .4; width: parent.width * Math.max(0, Math.min(1, (DeskSound.micLevel + 60) / 60)) }
                    }
                }
                // the song that plays goes over to another shortcut's (#220): gray without one set
                RcpPress {
                    id: over
                    objectName: "rcp-handover"
                    key: "handover"
                    readonly property var h: RcpGame.handover
                    property string text: h.says
                    enabled: h.can
                    readonly property rect at: play.sideSpot("handover", ann.standardH + 14, side.buttonH)
                    x: at.x; y: at.y; width: at.width; height: at.height
                    onTapped: RcpGame.handOver()
                    Rectangle { anchors.fill: parent; radius: 13; color: over.h.can ? RcpLook.annBottom : RcpLook.panel; border.color: over.h.can ? RcpLook.acc : RcpLook.line; border.width: 1.5 }
                    Column {
                        anchors.centerIn: parent; spacing: 2; opacity: over.h.can ? 1 : .5
                        Row { spacing: 11; anchors.horizontalCenter: parent.horizontalCenter
                            RcpIcon { objectName: "rcp-handover-icon"; name: over.h.onBeat ? "beat" : "handover"; size: 23; color: RcpLook.text; anchors.verticalCenter: parent.verticalCenter }
                            Text { text: qsTr("Hand over"); color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 20; font.weight: Font.Bold } }
                        Text { visible: over.height >= 50; text: over.text; textFormat: Text.PlainText; color: over.h.can ? RcpLook.annsub : RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 14
                               width: over.width - 20; wrapMode: Text.WordWrap; maximumLineCount: 2; lineHeight: .9; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; anchors.horizontalCenter: parent.horizontalCenter }
                    }
                }
                RcpPress {
                    id: stop
                    objectName: "rcp-stop"
                    key: "stop"
                    property string text: qsTr("Stop music")
                    readonly property rect at: play.sideSpot("stop", ann.standardH + side.buttonH + 28, side.buttonH)
                    x: at.x; y: at.y; width: at.width; height: at.height
                    onTapped: RcpGame.stopMusic()
                    Rectangle { anchors.fill: parent; radius: 13; color: RcpLook.panel; border.color: RcpLook.line; border.width: 1.5 }
                    Column {
                        anchors.centerIn: parent; spacing: 2
                        Row { spacing: 11; anchors.horizontalCenter: parent.horizontalCenter
                            Rectangle { width: 15; height: 15; radius: 2; color: RcpLook.text; anchors.verticalCenter: parent.verticalCenter }
                            Text { text: qsTr("Stop music"); color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 20; font.weight: Font.Bold } }
                        Text { visible: stop.height >= 50; text: qsTr("Fades out"); color: RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 14; anchors.horizontalCenter: parent.horizontalCenter }
                    }
                }
                RcpPress {
                    id: stopNow
                    objectName: "rcp-stopnow"
                    key: "stopnow"; radius: 11
                    property string text: qsTr("Stop now")
                    readonly property rect at: play.sideSpot("stopnow", ann.standardH + 2 * side.buttonH + 42, side.lastH)
                    x: at.x; y: at.y; width: at.width; height: at.height
                    onTapped: RcpGame.stopNow()
                    Rectangle { anchors.fill: parent; radius: 11; color: snh.hovered ? Qt.rgba(224 / 255, 96 / 255, 90 / 255, .12) : "transparent"
                                border.color: Qt.rgba(224 / 255, 96 / 255, 90 / 255, .75); border.width: 1.5 }
                    HoverHandler { id: snh }
                    Row {
                        anchors.centerIn: parent; spacing: 10
                        Text { text: qsTr("Stop now"); color: RcpLook.stopnow; font.family: RcpLook.font; font.pixelSize: 16; font.weight: Font.Bold }
                        Text { visible: stopNow.width > 270; text: qsTr("Cuts all sound at once, no fade"); color: RcpLook.stopnow2; font.family: RcpLook.font; font.pixelSize: 13
                               anchors.baseline: parent.children[0].baseline }
                    }
                }
            }

            Loader {
                active: GameTypes.arranging
                x: play.padL; y: np.y; z: 20; width: play.width - 2 * play.padL; height: play.height - y - play.padB
                onLoaded: if (sheet.mode === "max") RcpGame.setSheetMode("open") // else it is all behind the Game sheet
                sourceComponent: Component { ArrangeInGame { under: padcol.y - np.y; cellW: play.cellW; cellH: play.cellH; blocks: play.arranged } }
            }
        }

        RcpSheet {
            id: sheet
            visible: !!RcpGame.sheet.show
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
        Loader { active: !sheet.visible; anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; sourceComponent: Component { RcpScoreTab { } } }
    }
    RcpScoreEditor { id: score; z: 12; x: nav.width + (parent.width - nav.width - width) / 2
                     y: sheet.visible && sheet.mode === "max" ? top.height + 46 : stage.y + (sheet.visible ? sheet.y : stage.height - 38) - height - 8 }

    // ---------- banners ----------
    Rectangle {
        id: down
        objectName: "rcp-offline"
        visible: screen.offline
        readonly property bool stranger: Rcp.access === "none"
        property string text: stranger ? qsTr("This computer is not paired with the server yet. Press here to pair it.") : RcpGame.wasUp ? qsTr("Offline — reconnecting… The screen shows what it last knew.") : qsTr("Connecting to %1… The screen shows what it last knew.").arg(Names.product)
        anchors.horizontalCenter: parent.horizontalCenter; y: 84; z: 20
        width: dt.implicitWidth + 56; height: dt.implicitHeight + 28; radius: 8; color: "#e8dcb3"
        Text { id: dt; anchors.centerIn: parent; text: down.text; color: "#2e2717"; font.family: RcpLook.font; font.pixelSize: 18; font.weight: Font.Bold }
        MouseArea { anchors.fill: parent; enabled: down.stranger; cursorShape: Qt.PointingHandCursor; onClicked: { AppSettings.setupTab = "server"; screen.go("settings") } }
    }
    // The sound output: red while it is lost (with the standby's button, #60), calm while on standby (with the
    // button to switch back once the main output is back).
    Rectangle {
        id: sb
        objectName: "rcp-sound-banner"
        visible: !screen.offline && (RcpGame.sound.banner || "") !== ""
        property string text: RcpGame.sound.banner || ""
        readonly property bool calm: RcpGame.sound.kind === "standby"
        readonly property bool hasButton: (RcpGame.sound.button || "") !== ""
        anchors.horizontalCenter: parent.horizontalCenter; y: 84; z: 20
        width: Math.min(sbt.implicitWidth + 40 + (hasButton ? sbb.width + 18 : 0), screen.width * .7)
        height: Math.max(sbt.implicitHeight, hasButton ? sbb.height : 0) + 18; radius: 8; color: calm ? "#e8dcb3" : RcpLook.danger
        Text { id: sbt; anchors.left: parent.left; anchors.leftMargin: 20; anchors.verticalCenter: parent.verticalCenter
               width: Math.min(implicitWidth, sb.width - 40 - (sb.hasButton ? sbb.width + 18 : 0)); elide: Text.ElideRight; textFormat: Text.PlainText
               text: sb.text; color: sb.calm ? "#2e2717" : "white"; font.family: RcpLook.font; font.pixelSize: 16; font.weight: Font.Bold }
        RcpPress {
            id: sbb
            objectName: "rcp-sound-button"
            visible: sb.hasButton
            key: RcpGame.sound.press === "back" ? "standby-back" : "standby"; radius: 8
            property string text: RcpGame.sound.button || ""
            anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
            width: sbbt.implicitWidth + 32; height: 40
            onTapped: RcpGame.standbyPress(RcpGame.sound.press)
            Rectangle { anchors.fill: parent; radius: 8; color: sb.calm ? "transparent" : "white"; border.color: sb.calm ? "#2e2717" : "white"; border.width: 1.5 }
            Text { id: sbbt; anchors.centerIn: parent; text: sbb.text; textFormat: Text.PlainText; color: sb.calm ? "#2e2717" : "#8a2420"
                   font.family: RcpLook.font; font.pixelSize: 16; font.weight: Font.Bold }
        }
    }

    RcpRing { id: ring; z: 50 }

    Toast { id: toast; objectName: "rcp-toast"; anchors.centerIn: parent; z: 60 }
    Connections { target: RcpGame; function onToast(t) { toast.show(t) } }
}
