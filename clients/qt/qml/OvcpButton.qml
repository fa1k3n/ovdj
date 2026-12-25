import QtQuick
import Ovdj.Core

// A shortcut of In-game that plays no lane (#351): Announce, Hand over, Stop music or Stop now, as an S, an M or an L.
OvcpPress {
    id: b
    required property string sid
    required property string kind
    required property string arg
    required property string name
    required property string icon
    required property string color
    required property var more
    objectName: "ovcp-" + sid
    key: ({ announce: "ann", handover: "handover", stop: "stop", stopnow: "stopnow" })[kind] || "pad:" + sid
    readonly property bool talks: kind === "announce"
    readonly property bool on: talks && !!OvcpGame.announce.on
    readonly property var h: OvcpGame.handover
    readonly property bool gray: kind === "handover" && !h.can
    readonly property bool cuts: kind === "stopnow"
    readonly property bool large: height >= 200
    readonly property color ink: on ? OvcpLook.onalert : cuts ? OvcpLook.stopnow : OvcpLook.text
    readonly property string title: talks ? (on || !name ? OvcpGame.announce.title || qsTr("Announce") : name) : name || (kind === "handover" ? qsTr("Hand over") : cuts ? qsTr("Stop now") : qsTr("Stop music"))
    readonly property string sub: talks ? OvcpGame.announce.sub || "" : kind === "handover" ? (to.visible ? h.how.charAt(0).toUpperCase() + h.how.slice(1) : h.says) : cuts ? qsTr("Cuts all sound at once") : qsTr("Fades out")
    property string text: kind === "handover" ? h.says : title
    enabled: !gray
    // held (Announce while held, or with a microphone, #158): letting go is then no press of the same
    onPressedChanged: OvcpGame.hold(sid, pressed)
    onTapped: OvcpGame.press(sid)

    Rectangle {
        anchors.fill: parent; radius: 13
        border.width: b.talks ? 2 : 1.5
        border.color: b.on ? OvcpLook.alert : b.cuts ? Qt.rgba(224 / 255, 96 / 255, 90 / 255, .75) : b.talks || (b.kind === "handover" && b.h.can) ? OvcpLook.acc : OvcpLook.line
        gradient: Gradient {
            GradientStop { position: 0; color: b.on ? OvcpLook.alert : b.talks ? OvcpLook.annTop : b.cuts && over.hovered ? Qt.rgba(224 / 255, 96 / 255, 90 / 255, .18) : b.kind === "handover" && b.h.can ? OvcpLook.annBottom : OvcpLook.panel }
            GradientStop { position: 1; color: b.on ? OvcpLook.alert : b.talks ? OvcpLook.annBottom : b.cuts && over.hovered ? Qt.rgba(224 / 255, 96 / 255, 90 / 255, .18) : b.kind === "handover" && b.h.can ? OvcpLook.annBottom : OvcpLook.panel }
        }
        HoverHandler { id: over }
    }
    Column {
        anchors.centerIn: parent; spacing: b.large ? 6 : 3; opacity: b.gray ? .5 : 1
        OvcpIcon { objectName: b.objectName + "-icon"; visible: b.height >= 92; anchors.horizontalCenter: parent.horizontalCenter; size: b.large ? 48 : 26; stroke: b.large ? 1.6 : 1.9; color: b.ink
                   name: b.icon || (b.talks ? "mic" : b.kind === "handover" ? (b.h.onBeat ? "beat" : "handover") : b.cuts ? "cut" : "stop") }
        Text { anchors.horizontalCenter: parent.horizontalCenter; width: Math.min(implicitWidth, b.width - 16); elide: Text.ElideRight; textFormat: Text.PlainText
               text: b.title; color: b.ink; font.family: OvcpLook.font; font.pixelSize: b.large ? 30 : b.height < 60 ? 17 : 20; font.weight: Font.Bold }
        // to which lane, as on the shortcut that plays (#330); without room for it the line under says it
        LaneThen { id: to; objectName: b.objectName + "-to"; height: 24; most: b.width - 24; anchors.horizontalCenter: parent.horizontalCenter
                   visible: b.kind === "handover" && b.h.can && most >= 100 && b.height >= 120; then: ({ name: b.h.to, icon: b.h.icon, color: b.h.color }) }
        Text { objectName: b.objectName + "-sub"; visible: b.height >= 60; anchors.horizontalCenter: parent.horizontalCenter; width: Math.min(implicitWidth, b.width - 18)
               text: b.sub; textFormat: Text.PlainText; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight; lineHeight: .95; horizontalAlignment: Text.AlignHCenter
               color: b.on ? OvcpLook.onalert : b.cuts ? OvcpLook.stopnow2 : b.talks ? OvcpLook.annsub : OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: b.large ? 16 : 14 }
        // how late the arena hears it: from about 50 ms on it is hard to talk
        Text { objectName: b.talks ? "ovcp-voice-delay" : ""; visible: b.talks && !!OvcpGame.announce.talks && DeskSound.voiceDelay > 0; anchors.horizontalCenter: parent.horizontalCenter
               text: DeskSound.voiceDelay > 55 ? qsTr("Heard %1 ms late").arg(DeskSound.voiceDelay) : qsTr("Heard after %1 ms").arg(DeskSound.voiceDelay)
               color: OvcpLook.onalert; font.family: OvcpLook.font; font.pixelSize: 14; font.weight: DeskSound.voiceDelay > 55 ? Font.Bold : Font.Normal }
    }
    // what else it does
    Row {
        anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 8; spacing: 5
        Repeater { model: b.more; OvcpIcon { required property var modelData; name: modelData.icon; size: 17; color: OvcpLook.tok(modelData.color) } }
    }
    // the voice, so that a silent microphone is seen
    Rectangle {
        objectName: b.talks ? "ovcp-voice-level" : ""
        visible: b.talks && !!OvcpGame.announce.talks
        x: 14; width: parent.width - 28; height: 5; radius: 3; anchors.bottom: parent.bottom; anchors.bottomMargin: 10; color: Qt.alpha(OvcpLook.onalert, .25)
        Rectangle { height: 5; radius: 3; color: OvcpLook.onalert; opacity: DeskSound.micOpen ? 1 : .4; width: parent.width * Math.max(0, Math.min(1, (DeskSound.micLevel + 60) / 60)) }
    }
}
