import QtQuick
import QtQuick.Controls
import RinkDJ.Core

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
    readonly property bool small: height < 800
    readonly property bool offline: !RcpGame.up

    // F1–F8 play the slot pads, Space pauses or resumes, Esc stops the music
    Keys.onPressed: (e) => {
        if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier)) return
        if (e.key >= Qt.Key_F1 && e.key <= Qt.Key_F8) { RcpGame.tapSlot(e.key - Qt.Key_F1); e.accepted = true }
        else if (e.key === Qt.Key_Space) { RcpGame.pauseResume(); e.accepted = true }
        else if (e.key === Qt.Key_Escape) { RcpGame.stopMusic(); e.accepted = true }
    }

    // ---------- the blurred arena under a dark teal tint; in Solarized light a faint gray hint ----------
    Image {
        id: arena
        anchors.fill: parent
        source: RcpLook.light ? "image://rcpbg/light" : "image://rcpbg/dark"
        fillMode: Image.PreserveAspectCrop
        opacity: RcpLook.light ? .10 : 1
    }
    Rectangle {
        anchors.fill: parent; visible: !RcpLook.light
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.rgba(9 / 255, 24 / 255, 30 / 255, .58) }
            GradientStop { position: 1; color: Qt.rgba(8 / 255, 20 / 255, 25 / 255, .72) }
        }
    }

    // ---------- top bar ----------
    Rectangle {
        id: top
        width: parent.width; height: 70; z: 6
        color: RcpLook.bar
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: RcpLook.line }
        Row {
            x: 22; anchors.verticalCenter: parent.verticalCenter; spacing: 14
            Image { source: "qrc:/assets/rinkdj-256.png"; width: 48; height: 48; smooth: true; mipmap: true }
            Column {
                anchors.verticalCenter: parent.verticalCenter
                Text { text: "RinkDJ"; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 21; font.weight: Font.Bold }
                Text { text: "Hockey music planner"; color: RcpLook.acc; font.family: RcpLook.font; font.pixelSize: 14; font.weight: Font.Medium }
            }
        }
        RcpScore { id: score; anchors.horizontalCenter: parent.horizontalCenter; height: 70; opacity: screen.offline ? .35 : 1; enabled: !screen.offline }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 22; anchors.verticalCenter: parent.verticalCenter
            spacing: screen.width < 1400 ? 14 : 22
            Text { id: today; color: RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 15; anchors.verticalCenter: parent.verticalCenter
                   text: (RcpGame.tick, Qt.formatDateTime(new Date(), "ddd MMM d, HH:mm")) }
            Row {
                spacing: 7; anchors.verticalCenter: parent.verticalCenter
                Rectangle { width: 8; height: 8; radius: 4; anchors.verticalCenter: parent.verticalCenter
                            color: RcpGame.up ? RcpLook.ok : "transparent"; border.color: RcpGame.up ? RcpLook.ok : RcpLook.mute; border.width: 1.5 }
                Text { objectName: "rcp-conn"; text: RcpGame.up ? "Connected" : RcpGame.wasUp ? "Offline" : "Connecting…"
                       color: RcpGame.up ? RcpLook.ok : RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 15; font.weight: Font.DemiBold }
            }
        }
    }

    // ---------- left nav ----------
    Rectangle {
        id: nav
        y: top.height; width: 92; height: parent.height - y; z: 5
        color: RcpLook.navbg
        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: RcpLook.line }
        Column {
            y: 14; anchors.horizontalCenter: parent.horizontalCenter; spacing: 6
            Repeater {
                model: [["in-game", "In-game", "ingame"], ["planning", "Planning", "planning"], ["tracks", "Tracks", "tracks"],
                        ["sessions", "Sessions", "sessions"], ["gametype", "Game type", "flag"], ["settings", "Setup", "setup"]]
                Rectangle {
                    required property var modelData
                    readonly property bool on: modelData[0] === "in-game"
                    objectName: "rcp-nav-" + modelData[0]
                    property string text: modelData[1]
                    width: 72; height: 66; radius: 9
                    color: on ? RcpLook.navon : "transparent"
                    Column {
                        anchors.centerIn: parent; spacing: 6
                        RcpIcon { name: modelData[2]; size: 24; color: parent.parent.on ? RcpLook.acc : RcpLook.navtext; anchors.horizontalCenter: parent.horizontalCenter }
                        Text { text: modelData[1]; color: parent.parent.on ? RcpLook.acc : RcpLook.navtext; font.family: RcpLook.font; font.pixelSize: 14
                               anchors.horizontalCenter: parent.horizontalCenter }
                    }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: if (!parent.on) screen.go(modelData[0]) }
                }
            }
        }
        Column {
            anchors.bottom: parent.bottom; anchors.bottomMargin: 16; anchors.horizontalCenter: parent.horizontalCenter; spacing: 2
            Text { text: "Arena sound"; color: RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 13; anchors.horizontalCenter: parent.horizontalCenter }
            Text { objectName: "rcp-soundstate"; text: RcpGame.sound.state || "–"; anchors.horizontalCenter: parent.horizontalCenter
                   color: RcpGame.sound.bad ? RcpLook.danger : RcpGame.sound.standby ? RcpLook.yellow : RcpGame.sound.ok ? RcpLook.ok : RcpLook.mute
                   font.family: RcpLook.font; font.pixelSize: 13; font.weight: Font.DemiBold }
        }
    }

    // ---------- the stage ----------
    Item {
        id: stage
        x: nav.width; y: top.height
        width: parent.width - x; height: parent.height - y
        Item {
            id: play
            width: parent.width
            height: (sheet.visible && sheet.mode !== "max" ? sheet.y : parent.height)
            opacity: screen.offline ? .35 : 1
            enabled: !screen.offline
            visible: !(sheet.visible && sheet.mode === "max")
            readonly property int padL: 20
            readonly property int padT: screen.small ? 14 : 16
            readonly property int padB: screen.small ? 10 : 12
            readonly property int sideW: 324
            readonly property int leftW: width - 2 * padL - sideW - 16

            // now playing
            Rectangle {
                id: np
                objectName: "rcp-np"
                x: play.padL; y: play.padT; width: play.leftW; height: 108
                radius: 13; color: RcpLook.panel; border.color: RcpLook.line; border.width: 1.5
                readonly property var n: RcpGame.now
                RcpCover {
                    id: npCover
                    x: 16; anchors.verticalCenter: parent.verticalCenter; width: 84; height: 84; radius: 9; side: 84
                    song: np.n.has ? np.n.clip : ""
                    Rectangle { anchors.fill: parent; radius: 9; visible: !np.n.has; color: RcpLook.light ? "#e6dfc8" : Qt.rgba(26 / 255, 49 / 255, 56 / 255, .8) }
                }
                Item {
                    anchors.left: npCover.right; anchors.leftMargin: 18; anchors.right: parent.right; anchors.rightMargin: 16
                    anchors.top: parent.top; anchors.topMargin: 14; height: parent.height - 28
                    Row {
                        id: npTop
                        width: parent.width; spacing: 12
                        Text { id: npTitle; objectName: "rcp-np-title"; text: np.n.title || "Nothing playing"; textFormat: Text.PlainText; elide: Text.ElideRight
                               width: Math.min(implicitWidth, parent.width - npLane.width - npRight.width - 40)
                               color: np.n.has ? RcpLook.text : RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 25; font.weight: np.n.has ? Font.Bold : Font.Medium }
                        Text { id: npLane; text: np.n.lane || ""; textFormat: Text.PlainText; color: RcpLook.home; font.family: RcpLook.font; font.pixelSize: 16
                               font.weight: Font.DemiBold; anchors.baseline: npTitle.baseline }
                    }
                    Row {
                        id: npRight
                        anchors.right: parent.right; spacing: 12
                        Text { objectName: "rcp-np-time"; text: np.n.time || ""; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 20; font.weight: Font.DemiBold
                               anchors.verticalCenter: parent.verticalCenter }
                        RcpPress {
                            id: pz
                            objectName: "rcp-pause"
                            key: "pause"; radius: 9
                            visible: !!np.n.has
                            property string text: np.n.paused ? "▶ Resume" : "❚❚ Pause"
                            width: pzt.implicitWidth + 26; height: 28
                            onTapped: RcpGame.pauseResume()
                            Rectangle { anchors.fill: parent; radius: 9; color: "transparent"; border.color: RcpLook.line; border.width: 1.5 }
                            Text { id: pzt; anchors.centerIn: parent; text: pz.text; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 15; font.weight: Font.Bold }
                        }
                    }
                    // the waveform, filling with the progress
                    Item {
                        id: wave
                        anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
                        height: 50
                        readonly property int n: Math.max(20, Math.floor(width / 13))
                        readonly property var bars: RcpGame.waveBars(np.n.has ? np.n.clip : "idle", n)
                        readonly property real f: np.n.fraction || 0
                        Row {
                            anchors.fill: parent; spacing: 3
                            Repeater {
                                model: wave.bars
                                Rectangle {
                                    required property int index
                                    required property var modelData
                                    width: (wave.width - 3 * (wave.n - 1)) / wave.n
                                    height: wave.height * modelData / 100; radius: 2
                                    anchors.verticalCenter: parent.verticalCenter
                                    color: np.n.has && (index + 0.5) / wave.n < wave.f ? RcpLook.home : RcpLook.wave
                                    opacity: np.n.has ? 1 : .35
                                }
                            }
                        }
                        Rectangle { visible: !!np.n.has; x: wave.f * wave.width - 1; width: 3; height: parent.height; radius: 2; color: RcpLook.text }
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
                            x: (cell % 4) * (padcol.cellW + 12)
                            y: Math.floor(cell / 4) * (padcol.cellH + 12)
                            width: wide ? 2 * padcol.cellW + 12 : padcol.cellW
                            height: padcol.cellH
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
                            visible: RcpGame.setupNote === "No pads set up yet"
                            key: "loadstd"; radius: 10
                            width: std.implicitWidth + 40; height: 44
                            anchors.horizontalCenter: parent.horizontalCenter
                            property string text: std.text
                            onTapped: GameTypes.loadStandard()
                            Rectangle { anchors.fill: parent; radius: 10; color: RcpLook.acc }
                            Text { id: std; anchors.centerIn: parent; text: "Load the standard game type"; color: RcpLook.onacc
                                   font.family: RcpLook.font; font.pixelSize: 17; font.weight: Font.DemiBold }
                        }
                    }
                }
                Item {
                    id: presets
                    objectName: "rcp-presets"
                    visible: padcol.lay.show
                    y: pads.height + 12; width: parent.width; height: 54
                    readonly property real w: (width - (padcol.lay.across - 1) * 10) / padcol.lay.across
                    Repeater {
                        model: RcpGame.presets
                        RcpPreset {
                            required property int index
                            visible: index < padcol.lay.across
                            x: index * (presets.w + 10); width: presets.w; height: 54
                        }
                    }
                }
            }

            // the right column: Announce (never taller than the slot pads), the level, Stop music, Stop now
            Item {
                id: side
                x: play.width - play.padL - play.sideW; y: play.padT
                width: play.sideW; height: play.height - y - play.padB
                readonly property int restH: slider.height + stop.height + stopNow.height + 3 * 14
                RcpPress {
                    id: ann
                    objectName: "rcp-announce"
                    key: "ann"; radius: 14
                    width: parent.width
                    height: Math.max(110, Math.min(Math.max(110, padcol.lay.slotH + 0), side.height - side.restH))
                    readonly property bool on: !!RcpGame.announce.on
                    property string text: RcpGame.announce.title || "Announce"
                    onTapped: RcpGame.announcePress()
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
                        RcpIcon { name: "mic"; size: 46; stroke: 1.6; color: ann.on ? RcpLook.onalert : RcpLook.text; anchors.horizontalCenter: parent.horizontalCenter }
                        Text { text: ann.text; color: ann.on ? RcpLook.onalert : RcpLook.text; font.family: RcpLook.font; font.pixelSize: screen.small ? 28 : 31
                               font.weight: Font.Bold; anchors.horizontalCenter: parent.horizontalCenter }
                        Text { text: RcpGame.announce.sub || ""; color: ann.on ? RcpLook.onalert : RcpLook.annsub; font.family: RcpLook.font; font.pixelSize: 16
                               objectName: "rcp-announce-sub"; width: Math.min(implicitWidth, ann.width - 20); wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignHCenter
                               anchors.horizontalCenter: parent.horizontalCenter }
                    }
                }
                Rectangle {
                    id: slider
                    y: ann.height + 14; width: parent.width; height: 78
                    radius: 13; color: RcpLook.panel; border.color: RcpLook.line; border.width: 1.5
                    Text { x: 16; y: 14; text: "Music during announcements"; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 15 }
                    Text { anchors.right: parent.right; anchors.rightMargin: 16; y: 14; text: RcpGame.duck + "%"; color: RcpLook.text
                           font.family: RcpLook.font; font.pixelSize: 15; font.weight: Font.Bold }
                    Slider {
                        id: duck
                        objectName: "rcp-duck"
                        x: 10; y: 38; width: parent.width - 20
                        from: 0; to: 60; stepSize: 5; snapMode: Slider.SnapAlways
                        value: RcpGame.duck
                        onMoved: RcpGame.duck = value
                        background: Rectangle {
                            x: duck.leftPadding; y: duck.topPadding + duck.availableHeight / 2 - 3
                            width: duck.availableWidth; height: 6; radius: 3; color: RcpLook.light ? "#d6cfb8" : "#3a5158"
                            Rectangle { width: duck.visualPosition * parent.width; height: 6; radius: 3; color: RcpLook.acc2 }
                        }
                        handle: Rectangle {
                            x: duck.leftPadding + duck.visualPosition * (duck.availableWidth - width)
                            y: duck.topPadding + duck.availableHeight / 2 - height / 2
                            width: 20; height: 20; radius: 10; color: RcpLook.acc2
                        }
                    }
                }
                RcpPress {
                    id: stop
                    objectName: "rcp-stop"
                    key: "stop"
                    property string text: "Stop music"
                    y: slider.y + slider.height + 14; width: parent.width; height: screen.small ? 63 : 71
                    onTapped: RcpGame.stopMusic()
                    Rectangle { anchors.fill: parent; radius: 13; color: RcpLook.panel; border.color: RcpLook.line; border.width: 1.5 }
                    Column {
                        anchors.centerIn: parent; spacing: 2
                        Row { spacing: 11; anchors.horizontalCenter: parent.horizontalCenter
                            Rectangle { width: 15; height: 15; radius: 2; color: RcpLook.text; anchors.verticalCenter: parent.verticalCenter }
                            Text { text: "Stop music"; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 20; font.weight: Font.Bold } }
                        Text { text: "Fades out"; color: RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 14; anchors.horizontalCenter: parent.horizontalCenter }
                    }
                }
                RcpPress {
                    id: stopNow
                    objectName: "rcp-stopnow"
                    key: "stopnow"; radius: 11
                    property string text: "Stop now"
                    y: stop.y + stop.height + 14; width: parent.width; height: 38
                    onTapped: RcpGame.stopNow()
                    Rectangle { anchors.fill: parent; radius: 11; color: snh.hovered ? Qt.rgba(224 / 255, 96 / 255, 90 / 255, .12) : "transparent"
                                border.color: Qt.rgba(224 / 255, 96 / 255, 90 / 255, .75); border.width: 1.5 }
                    HoverHandler { id: snh }
                    Row {
                        anchors.centerIn: parent; spacing: 10
                        Text { text: "Stop now"; color: RcpLook.stopnow; font.family: RcpLook.font; font.pixelSize: 16; font.weight: Font.Bold }
                        Text { text: "Cuts all sound at once, no fade"; color: RcpLook.stopnow2; font.family: RcpLook.font; font.pixelSize: 13
                               anchors.baseline: parent.children[0].baseline }
                    }
                }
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

    // ---------- the score by hand (only while OVR is not connected) ----------
    Rectangle {
        id: editor
        objectName: "rcp-score-editor"
        visible: Object.keys(RcpGame.edit).length > 0
        anchors.horizontalCenter: parent.horizontalCenter; y: 66; z: 12
        width: 280; height: edCol.implicitHeight + 24; radius: 10
        color: RcpLook.menu; border.color: RcpLook.line
        Column {
            id: edCol
            x: 16; y: 12; width: parent.width - 32; spacing: 10
            Text { visible: !!RcpGame.score.ovr; width: parent.width; wrapMode: Text.WordWrap; color: RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 15
                   text: "The score comes from OVR while OVR is connected, so it can't be changed here." }
            Repeater {
                model: RcpGame.score.ovr ? [] : ["home", "away"]
                Row {
                    required property string modelData
                    spacing: 8
                    Text { width: 96; text: RcpGame.score[modelData + "Code"]; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 18; font.weight: Font.Bold
                           anchors.verticalCenter: parent.verticalCenter }
                    Repeater {
                        model: [-1, 0, 1]
                        Rectangle {
                            required property int modelData
                            objectName: modelData ? "rcp-score-" + parent.modelData + (modelData > 0 ? "-plus" : "-minus") : ""
                            width: 48; height: 44; radius: 8
                            color: "transparent"; border.color: modelData ? RcpLook.line : "transparent"
                            Text { anchors.centerIn: parent; color: RcpLook.text; font.family: RcpLook.font; font.weight: Font.Bold
                                   font.pixelSize: parent.modelData ? 24 : 26
                                   text: parent.modelData < 0 ? "−" : parent.modelData > 0 ? "+" : (RcpGame.edit[parent.parent.modelData] ?? 0) }
                            MouseArea { enabled: parent.modelData !== 0; anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                        onClicked: RcpGame.editScore(parent.parent.modelData, parent.modelData) }
                        }
                    }
                }
            }
            Rectangle {
                anchors.right: parent.right; width: 70; height: 30; radius: 6; color: "transparent"; border.color: RcpLook.line
                Text { anchors.centerIn: parent; text: RcpGame.score.ovr ? "Close" : "Done"; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 15 }
                MouseArea { anchors.fill: parent; onClicked: RcpGame.closeScoreEditor() }
            }
        }
    }

    // ---------- banners ----------
    Rectangle {
        id: down
        objectName: "rcp-offline"
        visible: screen.offline
        property string text: RcpGame.wasUp ? "Offline — reconnecting… The screen shows what it last knew." : "Connecting to RinkDJ… The screen shows what it last knew."
        anchors.horizontalCenter: parent.horizontalCenter; y: 84; z: 20
        width: dt.implicitWidth + 56; height: dt.implicitHeight + 28; radius: 8; color: "#e8dcb3"
        Text { id: dt; anchors.centerIn: parent; text: down.text; color: "#2e2717"; font.family: RcpLook.font; font.pixelSize: 18; font.weight: Font.Bold }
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

    Rectangle {
        id: toast
        objectName: "rcp-toast"
        property string text: ""
        anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; anchors.bottomMargin: 60; z: 60
        width: tt.implicitWidth + 36; height: tt.implicitHeight + 20; radius: 20
        color: RcpLook.text; opacity: 0
        Behavior on opacity { NumberAnimation { duration: 200 } }
        Text { id: tt; anchors.centerIn: parent; text: toast.text; textFormat: Text.PlainText; color: RcpLook.bg; font.family: RcpLook.font; font.pixelSize: 15; font.weight: Font.DemiBold }
        Timer { id: toastT; interval: 2600; onTriggered: toast.opacity = 0 }
        Connections { target: RcpGame; function onToast(t) { toast.text = t; toast.opacity = 1; toastT.restart() } }
    }
}
