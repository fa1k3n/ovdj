import QtQuick
import QtQuick.Controls
import Ovdj.Core

// The check before a game (#401), from the card on In-game: what to look at, with what to do, and what is in order. Nothing on it
// changes anything; the test sound is only heard at a press.
Item {
    id: v
    objectName: "view-check"
    property bool here: false
    signal go(string view)
    readonly property bool up: Ovcp.connected
    function setup(tab) { AppSettings.setupTab = tab; go("settings") }
    /// What helps, for a line that is not in order: [name, words, main, what it does].
    function helps(id) {
        switch (id) {
        case "songs": return GameCheck.missing.length ? [["show", qsTr("Show them"), false, () => GameCheck.open = "songs"], ["planning", qsTr("Open Set list"), true, () => go("planning")]]
                                                      : [["planning", qsTr("Open Set list"), true, () => go("planning")]]
        case "sound": return [["test", qsTr("Test sound"), false, () => GameCheck.open = "sound"], ["mixer", qsTr("Open Mixer"), true, () => go("mixer")]]
        case "spotify": return [["setup", qsTr("Open Setup"), true, () => setup("spotify")]]
        case "ovr": return [["game", qsTr("Choose the game"), true, () => setup("game")]]
        case "scoreboard": return [["setup", qsTr("Open Setup"), true, () => setup("game")]]
        case "automations": return [["automation", qsTr("Open Automation"), true, () => go("automation")]]
        case "engine": return [["setup", qsTr("Open Setup"), true, () => setup("server")]]
        case "mic": return [["setup", qsTr("Open Setup"), false, () => setup("sound")]]
        case "deck": case "midi": case "shuttle": return [["setup", qsTr("Open Setup"), false, () => setup("controllers")]]
        }
        return []
    }
    // the microphone shows its level while this page does; nothing of it is sent
    readonly property bool hears: here && AppSettings.micOn && DeskSound.voiceOffered
    onHearsChanged: DeskSound.tryMic(hears)

    Rectangle {
        id: top
        width: parent.width; height: 82; radius: 12
        readonly property color tone: mark.tone(GameCheck.is)
        color: Rink.mix(tone, OvcpLook.bg, .11); border.width: 1.5; border.color: tone
        CheckMark { id: mark; x: 20; anchors.verticalCenter: parent.verticalCenter; is: GameCheck.is; size: 38 }
        Column {
            anchors.left: mark.right; anchors.leftMargin: 14; anchors.right: keys.left; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter; spacing: 2
            Txt { objectName: "check-title"; width: parent.width; px: 25; font.weight: Font.Bold; color: Rink.strong; text: GameCheck.title }
            Txt { objectName: "check-note"; width: parent.width; px: 15; text: GameCheck.note }
        }
        Row {
            id: keys
            anchors.right: parent.right; anchors.rightMargin: 20; anchors.verticalCenter: parent.verticalCenter; spacing: 8
            Btn { objectName: "check-again"; mark: "again"; tint: Rink.strong; text: qsTr("Check again"); enabled: v.up; onClicked: GameCheck.again() }
            Btn { objectName: "check-close"; kind: GameCheck.is === "ok" ? "acc" : ""; text: GameCheck.is === "ok" ? qsTr("To In-game") : qsTr("Close"); onClicked: v.go("in-game") }
        }
    }
    Flickable {
        id: flick
        y: top.height + 10; width: parent.width; height: parent.height - y
        contentHeight: col.height; clip: true; boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: flick.contentHeight > flick.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
        Column {
            id: col
            width: parent.width - (flick.contentHeight > flick.height ? 14 : 0)
            spacing: 8
            Txt { visible: GameCheck.trouble.length > 0; x: 2; px: 12; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("Look at this") }
            Repeater {
                model: GameCheck.trouble
                Rectangle {
                    id: bad
                    required property var modelData
                    objectName: "check-" + modelData.id
                    property string text: modelData.says
                    width: col.width; height: Math.max(70, words.height + 20); radius: 10; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
                    Rectangle { x: 1; y: 6; width: 5; height: parent.height - 12; radius: 2; color: sign.color }
                    CheckMark { id: sign; x: 18; anchors.verticalCenter: parent.verticalCenter; size: 28; is: bad.modelData.is }
                    Column {
                        id: words
                        anchors.left: sign.right; anchors.leftMargin: 14; anchors.right: acts.left; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter
                        Txt { width: parent.width; px: 18; font.weight: Font.DemiBold; color: Rink.strong; text: bad.modelData.name }
                        Txt { width: parent.width; px: 15; wrapMode: Text.WordWrap; elide: Text.ElideNone; text: bad.modelData.says }
                    }
                    Row {
                        id: acts
                        anchors.right: parent.right; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter; spacing: 8
                        Repeater {
                            model: v.helps(bad.modelData.id)
                            Btn { required property var modelData
                                  objectName: "check-" + bad.modelData.id + "-" + modelData[0]; height: 34; size: 13; text: modelData[1]; kind: modelData[2] ? "acc" : ""; onClicked: modelData[3]() }
                        }
                    }
                }
            }
            Txt { objectName: "check-fine"; x: 2; height: 24; verticalAlignment: Text.AlignBottom; px: 12; font.weight: Font.DemiBold; color: Rink.mute
                  text: v.up ? qsTr("In order") : qsTr("Not known until Engine answers") }
            Grid {
                width: parent.width; columns: 2; spacing: 8
                Repeater {
                    model: GameCheck.fine
                    Rectangle {
                        id: good
                        required property var modelData
                        readonly property bool dim: !["ok", "wait"].includes(modelData.is)
                        objectName: "check-" + modelData.id
                        property string text: modelData.says
                        width: (col.width - 8) / 2; height: 54; radius: 10; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
                        CheckMark { id: tick; x: 14; anchors.verticalCenter: parent.verticalCenter; size: 21; is: good.modelData.is; opacity: good.dim ? .6 : 1 }
                        Column {
                            opacity: good.dim ? .75 : 1
                            anchors.left: tick.right; anchors.leftMargin: 14; anchors.right: more.left; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                            Txt { width: parent.width; px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: good.modelData.name }
                            Txt { width: parent.width; px: 13; text: good.modelData.says }
                        }
                        Item {
                            id: more
                            anchors.right: parent.right; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter
                            readonly property bool test: good.modelData.id === "sound" && good.modelData.is === "ok"
                            readonly property bool mic: good.modelData.id === "mic" && good.modelData.is === "ok"
                            width: test ? test_.width : mic ? 92 : 0; height: 34
                            Btn { id: test_; objectName: "check-sound-test"; visible: more.test; height: 34; size: 13; icon: "play"; text: qsTr("Test sound"); onClicked: GameCheck.open = "sound" }
                            Rectangle { objectName: "check-mic-level"; visible: more.mic; width: 92; height: 8; radius: 4; anchors.verticalCenter: parent.verticalCenter; color: OvcpLook.sw
                                Rectangle { height: 8; radius: 4; color: OvcpLook.ok; width: parent.width * Math.max(0, Math.min(1, (DeskSound.micLevel + 70) / 70)) } }
                        }
                    }
                }
            }
        }
    }
    CheckSongs { anchors.fill: parent; z: 5; visible: GameCheck.open === "songs" && GameCheck.missing.length > 0; onClosed: GameCheck.open = ""; onShows: lane => { GameCheck.open = ""; OvcpViews.chosenLane = lane; v.go("planning") } }
    CheckSound { anchors.fill: parent; z: 5; visible: GameCheck.open === "sound" && v.up; onClosed: GameCheck.open = "" }
    onHereChanged: if (!here) GameCheck.open = ""
}
