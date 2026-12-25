import QtQuick
import Ovdj.Core

// One strip of the mixer (#322): the name, the fader with the level meter beside it, PFL and the mute. Large enough for a finger, and
// two faders go at once with two. The knob follows the hand from where it is: a touch beside it moves nothing.
Rectangle {
    id: strip
    property int ch: 0 // 0: the master
    property string name
    property real level: 1
    property bool muted: false
    property bool can: true      // the server has this fader
    property bool mutes: false   // … and this mute
    property bool unmeasured: false
    property var hears: []       // the channels in its meter
    readonly property bool master: ch === 0
    readonly property string named: "mixer-" + (master ? "master" : ch)
    readonly property bool low: muted || level === 0
    // the knob glides to a level set from somewhere else (#406); under the hand it is where the hand is
    property real glide: Math.min(1, level)
    Behavior on glide { enabled: Util.animate && !hand.held; NumberAnimation { duration: 160; easing.type: Easing.OutCubic } }
    objectName: named
    width: 150; radius: 12
    color: master ? Rink.mix(Rink.acc, OvcpLook.menu, .1) : OvcpLook.menu
    border.width: low && can ? 2 : 1; border.color: low && can ? OvcpLook.danger : OvcpLook.line
    enabled: Ovcp.connected && can
    opacity: enabled ? 1 : .5

    Txt { objectName: strip.named + "-name"; x: 10; y: 14; width: parent.width - 20; horizontalAlignment: Text.AlignHCenter; text: strip.name; px: 17; font.weight: Font.Bold; color: Rink.strong }
    Txt { id: says; objectName: strip.named + "-level"; x: 10; y: 40; width: parent.width - 20; horizontalAlignment: Text.AlignHCenter; num: true; px: 15
          color: strip.level > 1 ? OvcpLook.yellow : Rink.ink; text: Math.round(strip.level * 100) + " %" }
    Item {
        id: way
        objectName: strip.named + "-fader"
        property real level: strip.level
        x: 12; width: 86; y: 72; height: (strip.master ? parent.height - 20 : pfl.y - 14) - y
        readonly property int cap: 38
        readonly property real run: height - cap
        Rectangle { x: (parent.width - width) / 2; y: way.cap / 2; width: 6; height: way.run; radius: 3; color: Rink.mix(Rink.mute, Rink.panel, .35) }
        Repeater {
            model: [1, .75, .5, .25, 0]
            Rectangle { required property real modelData; x: 8; width: 10; height: 1; y: way.cap / 2 + (1 - modelData) * way.run; color: Rink.mute; opacity: .6 }
        }
        Rectangle {
            objectName: strip.named + "-knob"
            x: 18; width: parent.width - 24; height: way.cap; radius: 8
            y: (1 - strip.glide) * way.run
            color: hand.held ? Rink.strong : Rink.mix(strip.low ? OvcpLook.danger : Rink.acc, Rink.panel, hover.hovered ? .85 : .7)
            Rectangle { anchors.centerIn: parent; width: parent.width - 16; height: 2; radius: 1; color: OvcpLook.menu }
        }
        HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
        MultiPointTouchArea {
            id: hand
            anchors.fill: parent; maximumTouchPoints: 1; mouseEnabled: true
            property bool held: false
            property real from: 0
            property real at: 0
            onPressed: p => { held = true; from = p[0].y; at = Math.min(1, strip.level) }
            onUpdated: p => { if (held) { const to = Math.max(0, Math.min(1, at - (p[0].y - from) / way.run)); if (Math.round(to * 100) !== Math.round(strip.level * 100)) OvcpGame.setFader(strip.ch, to) } }
            onReleased: held = false
            onCanceled: held = false
        }
        WheelHandler { onWheel: e => OvcpGame.setFader(strip.ch, Math.min(1, strip.level) + (e.angleDelta.y > 0 ? .02 : -.02)) }
    }
    LevelMeter {
        objectName: strip.named + "-meter"
        x: 110; y: way.y + way.cap / 2; width: 22; height: way.run
        bar: true; glides: Util.animate; source: Ovcp; light: OvcpLook.light; channels: strip.hears
        HoverHandler { id: over }
        HoverTip { shown: over.hovered && strip.unmeasured; text: qsTr("Spotify's sound is not measured: the meter stands still") }
    }
    // the whole bus in the headphones, before its fader and its mute: heard first, as a lane's PFL (#215)
    Rectangle {
        id: pfl
        objectName: strip.named + "-pfl"
        readonly property var hp: OvcpGame.headphones
        readonly property bool on: !!hp.lane && hp.buses.includes(strip.ch)
        readonly property bool can: !!hp.lane && hp.takesBuses && (hp.heard || on)
        readonly property string says: !hp.lane ? qsTr("PFL: no headphones are set up") : !hp.takesBuses ? qsTr("PFL: the server is too old for a whole bus")
            : !can ? qsTr("PFL: nobody hears the headphones (Setup › Sound)") : on ? qsTr("PFL is on: this bus is in the headphones")
            : qsTr("PFL: hear this bus in the headphones, before its fader and its mute")
        property string text: on ? "on" : can ? "off" : "dead"
        visible: !strip.master
        x: 12; width: parent.width - 24; height: 44; radius: 9; y: mute.y - height - 8
        opacity: can ? 1 : .45
        color: on ? OvcpLook.pfl : can && ear.containsMouse ? Rink.line : Rink.panel2
        border.width: on ? 0 : 1; border.color: Rink.line
        Row {
            anchors.centerIn: parent; spacing: 8
            OvcpIcon { anchors.verticalCenter: parent.verticalCenter; size: 18; name: "headphones"; color: pfl.on ? OvcpLook.onpfl : OvcpLook.pfl }
            Txt { anchors.verticalCenter: parent.verticalCenter; text: "PFL"; px: 16; font.weight: Font.Bold; color: pfl.on ? OvcpLook.onpfl : Rink.strong }
        }
        MouseArea { id: ear; anchors.fill: parent; hoverEnabled: true; cursorShape: pfl.can ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onClicked: if (pfl.can) OvcpGame.setBusPfl(strip.ch, !pfl.on) }
        HoverTip { shown: ear.containsMouse; text: pfl.says }
    }
    Rectangle {
        id: mute
        objectName: strip.named + "-mute"
        property string text: strip.muted ? qsTr("Muted") : qsTr("Mute")
        property bool on: strip.muted
        visible: !strip.master
        x: 12; width: parent.width - 24; height: 56; radius: 9; y: parent.height - height - 14
        enabled: strip.mutes; opacity: enabled ? 1 : .45
        color: strip.muted ? OvcpLook.danger : press.containsMouse ? Rink.line : Rink.panel2
        border.width: strip.muted ? 0 : 1; border.color: Rink.line
        Txt { anchors.centerIn: parent; text: mute.text; px: 16; font.weight: Font.Bold; color: strip.muted ? Rink.accInk : Rink.strong }
        MouseArea { id: press; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: OvcpGame.setMute(strip.ch, !strip.muted) }
    }
}
