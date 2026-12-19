import QtQuick
import RinkDJ.Core

// What plays, from where, and how far it has come (DC-04).
Panel {
    id: np
    readonly property var n: Engine.now
    readonly property var t: Engine.nowTrack
    readonly property var from: n && n.kind === "slot" ? Engine.slotById(n.id) : null
    readonly property real end: t ? Util.trackEnd(t) : 0
    title: qsTr("Now playing")
    accent: from ? Rink.tok(from.c) : Rink.acc
    implicitHeight: 168

    Row {
        id: info
        spacing: 14
        width: parent.width - ctrl.width - 20
        Cover { title: np.t ? np.t.t : ""; size: 56 }
        Column {
            width: parent.width - 70
            spacing: 2
            Txt { objectName: "np-title"; width: parent.width; text: np.t ? np.t.t : qsTr("Silence"); u: true; px: 24; font.weight: Font.Bold; color: np.t ? Rink.strong : Rink.mute }
            Txt {
                objectName: "np-artist"; width: parent.width; u: true; px: 14
                text: np.t ? np.t.a + "  ·  " + (np.from ? np.from.name : qsTr("Queue")) + (np.n && np.n.preview ? qsTr(" · preview") : "") + (Engine.fadeLeft > 0 ? qsTr(" · fading") : "")
                           : qsTr("Press a slot, or Next to start the queue")
            }
            Txt { objectName: "np-resume"; visible: !!Engine.resumeTrack; text: Engine.resumeTrack ? qsTr("↩ then back to %1").arg(Engine.resumeTrack.t) : ""; px: 13; color: Rink.warn }
        }
    }
    Row {
        id: ctrl
        anchors.right: parent.right
        spacing: 8
        Btn { objectName: "btn-pause"; enabled: !!np.t; icon: np.n && np.n.paused ? "play" : "pause"; text: np.n && np.n.paused ? qsTr("Play") : qsTr("Pause"); onClicked: Engine.pause() }
        Btn { objectName: "btn-next"; icon: "next"; text: qsTr("Next"); onClicked: Engine.next() }
        Btn { objectName: "btn-fade"; enabled: !!np.t; kind: "red"; text: qsTr("Fade out"); onClicked: Engine.fade() }
    }
    Rectangle {
        id: bar
        anchors.bottom: times.top; anchors.bottomMargin: 8
        width: parent.width; height: 8; radius: 4
        color: Rink.panel2
        Rectangle {
            visible: !!np.t
            x: np.t ? parent.width * np.t.start / np.t.dur : 0
            width: np.t ? parent.width * (np.end - np.t.start) / np.t.dur : 0
            height: parent.height; radius: 4; color: Rink.line
        }
        Rectangle {
            objectName: "np-fill"
            width: np.t ? Math.min(1, Engine.pos / np.t.dur) * parent.width : 0
            height: parent.height; radius: 4; color: np.accent
        }
    }
    Item {
        id: times
        anchors.bottom: parent.bottom
        width: parent.width; height: 18
        Txt { visible: !!np.t; text: np.t ? qsTr("Start %1").arg(Util.fmt1(np.t.start)) : ""; num: true; px: 12; color: Rink.mute }
        Txt { objectName: "np-pos"; anchors.horizontalCenter: parent.horizontalCenter; visible: !!np.t; num: true; px: 12
              text: np.t ? Util.fmt(Engine.pos) + " / " + Util.fmt(np.t.dur) : "" }
        Txt { anchors.right: parent.right; visible: !!np.t; num: true; px: 12; color: Rink.mute
              text: np.t ? qsTr("Remaining −%1").arg(Util.fmt(np.end - Engine.pos)) : "" }
    }
}
