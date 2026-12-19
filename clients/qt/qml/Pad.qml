import QtQuick
import RinkDJ.Core

// One slot on the In-game view (DC-03): pressing it plays the slot.
Rectangle {
    id: pad
    property var slot
    property string teamName: ""
    readonly property color c: Rink.tok(slot.c)
    readonly property var n: Engine.now
    readonly property bool live: !!n && n.kind === "slot" && n.id === slot.id && !n.preview
    readonly property var playing: live ? slot.tracks[n.i] : null
    readonly property var nextTrack: slot.next !== undefined && slot.next !== null ? slot.tracks[slot.next] : null
    readonly property bool done: !playing && !nextTrack
    readonly property int played: Util.playedCount(slot)
    readonly property string photo: Util.photoFor(slot)
    readonly property color ink: done ? Rink.mute : Rink.padInk(c)
    readonly property color sub: done ? Rink.mute : (Rink.lcars ? Rink.onAcc : Rink.strong)

    objectName: "pad-" + slot.id
    radius: Rink.lcars ? 0 : Rink.radius
    color: done ? (Rink.lcars ? Rink.panel2 : Rink.panel) : Rink.padBg(c)
    border.width: live ? 3 : (Rink.lcars ? 0 : 1)
    border.color: live ? (Rink.lcars ? Rink.onAcc : c) : Rink.mix(c, Rink.bg, 0.45)
    clip: true

    Image {
        anchors.fill: parent
        visible: pad.photo !== ""
        source: Util.photoUrl(pad.photo, pad.c)
        sourceSize.width: 480
        fillMode: Image.PreserveAspectCrop
        verticalAlignment: Image.AlignTop
        opacity: pad.done ? 0.12 : Rink.lcars ? 0.32 : Rink.skin === "solarized-light" ? 0.22 : 0.3
    }
    Rectangle {
        visible: pad.photo !== ""
        anchors.fill: parent
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.15; color: "transparent" }
            GradientStop { position: 1.0; color: Qt.rgba(pad.color.r, pad.color.g, pad.color.b, 0.75) }
        }
    }

    Row {
        id: head
        x: 12; y: 12
        spacing: 8
        Icon { name: pad.slot.ic; size: 24; color: pad.ink; anchors.verticalCenter: parent.verticalCenter }
        Txt { id: nameTxt; objectName: "pad-" + pad.slot.id + "-name"; text: pad.slot.name; u: true; color: pad.ink; px: 24; font.weight: Font.ExtraBold
              width: Math.min(implicitWidth, pad.width - 60) }
    }
    Row {
        anchors.left: parent.left; anchors.leftMargin: 12
        anchors.right: parent.right; anchors.rightMargin: 12
        anchors.bottom: pips.top; anchors.bottomMargin: 6
        spacing: 10
        Cover { id: cv; title: pad.playing ? pad.playing.t : pad.nextTrack ? pad.nextTrack.t : ""; size: 36; anchors.verticalCenter: parent.verticalCenter }
        Column {
            width: parent.width - (cv.visible ? 46 : 0)
            anchors.verticalCenter: parent.verticalCenter
            Txt { visible: !!pad.playing; width: parent.width; text: pad.playing ? "▶ " + pad.playing.t : ""; color: pad.sub; px: 15; font.weight: Font.Bold }
            Txt {
                objectName: "pad-" + pad.slot.id + "-next"
                width: parent.width
                text: pad.done ? qsTr("All played · press to start over") : pad.nextTrack ? qsTr("Next: %1").arg(pad.nextTrack.t) : qsTr("Last one")
                color: pad.sub; px: 15
            }
        }
    }
    Txt {
        id: keys
        objectName: "pad-" + pad.slot.id + "-keys"
        anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 14
        width: Math.max(0, Math.min(implicitWidth, pad.width - head.width - 40))
        text: (pad.teamName ? pad.teamName + " · " : "") + pad.slot.keys
        num: true; px: 11; color: Rink.lcars ? pad.ink : Rink.mute; horizontalAlignment: Text.AlignRight
    }
    Row {
        id: pips
        anchors.left: parent.left; anchors.bottom: parent.bottom; anchors.margins: 12
        height: 12
        spacing: 4
        visible: pad.slot.tracks.length <= 12
        Repeater {
            model: pad.slot.tracks.length
            Rectangle {
                readonly property string st: Util.trackState(pad.slot, index, Engine.now)
                width: st === "p" || st === "n" ? 12 : 8; height: width; radius: width / 2
                anchors.verticalCenter: parent.verticalCenter
                color: st === "x" ? Rink.mix(pad.ink, pad.color, 0.55) : pad.ink
                opacity: st === "x" ? 0.7 : 1
                border.width: st === "n" ? 2 : 0
                border.color: pad.color
            }
        }
    }
    Txt {
        objectName: "pad-" + pad.slot.id + "-count"
        anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 12
        text: qsTr("%1 / %2 played").arg(pad.played).arg(pad.slot.tracks.length)
        u: true; px: 11; color: Rink.lcars ? pad.ink : Rink.mute
    }
    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Engine.playSlot(pad.slot.id) }
}
