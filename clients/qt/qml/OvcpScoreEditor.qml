import QtQuick
import Ovdj.Core

// The score and the period by hand, under the bar. It always works; while OVR feeds the game time a change holds until its
// next report, and one press keeps it by hand (#191).
Rectangle {
    id: editor
    objectName: "ovcp-score-editor"
    signal done() // the keys go back to the page
    visible: Object.keys(OvcpGame.edit).length > 0
    width: 280; height: edCol.implicitHeight + 24; radius: 10
    color: OvcpLook.menu; border.color: OvcpLook.line
    Column {
        id: edCol
        x: 16; y: 12; width: parent.width - 32; spacing: 10
        Text { visible: !!OvcpGame.score.ovr; width: parent.width; wrapMode: Text.WordWrap; color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 15
               text: qsTr("The score and the clock come from %1: a change here holds until its next report.").arg(OvcpViews.ovr.name) }
        Rectangle {
            objectName: "ovcp-score-byhand"
            visible: !!OvcpGame.score.ovr
            property string text: qsTr("Keep it by hand")
            width: 130; height: 30; radius: 6; color: "transparent"; border.color: OvcpLook.line
            Text { anchors.centerIn: parent; text: parent.text; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15 }
            Hit { space: false; onClicked: OvcpGame.scoreByHand() }
        }
        Repeater {
            model: OvcpGame.showsScore ? ["home", "away"] : []
            Row {
                required property string modelData
                spacing: 8
                Text { width: 80; text: OvcpGame.score[modelData + "Code"]; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 18; font.weight: Font.Bold
                       anchors.verticalCenter: parent.verticalCenter }
                Repeater {
                    model: [-1, 0, 1]
                    Rectangle {
                        required property int modelData
                        objectName: modelData ? "ovcp-score-" + parent.modelData + (modelData > 0 ? "-plus" : "-minus") : ""
                        width: 48; height: 44; radius: 8
                        color: "transparent"; border.color: modelData ? OvcpLook.line : "transparent"
                        Text { anchors.centerIn: parent; color: OvcpLook.text; font.family: OvcpLook.font; font.weight: Font.Bold
                               font.pixelSize: parent.modelData ? 24 : 26
                               text: parent.modelData < 0 ? "−" : parent.modelData > 0 ? "+" : (OvcpGame.edit[parent.parent.modelData] ?? 0) }
                        Hit { space: false; enabled: parent.modelData !== 0
                                    onClicked: OvcpGame.editScore(parent.parent.modelData, parent.modelData) }
                    }
                }
            }
        }
        Rectangle {
            objectName: "ovcp-period-next"
            property string text: OvcpViews.nextPeriod // of this game's format (#289)
            visible: OvcpGame.showsClock && text !== ""
            width: 110; height: 30; radius: 6; color: "transparent"; border.color: OvcpLook.line
            Text { anchors.centerIn: parent; text: parent.text; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15 }
            Hit { space: false; onClicked: OvcpViews.periodNext() }
        }
        // the time as the score shows it, within the period (#687): only a press or Return sets it, so it can be ready before the time is
        Row {
            visible: OvcpGame.showsClock
            spacing: 8
            Field {
                id: time
                objectName: "ovcp-clock-time"
                property bool wrong: false
                property bool mine: false // written in: it stays so until it is set or the editor closed
                width: 96; height: 44; maximumLength: 5
                font.pixelSize: 20; font.weight: Font.Bold; font.features: { "tnum": 1 }
                placeholderText: qsTr("mm:ss"); Accessible.name: qsTr("The clock")
                inputMethodHints: Qt.ImhPreferNumbers
                Binding on text { when: !time.activeFocus && !time.mine; value: OvcpGame.score.time || ""; restoreMode: Binding.RestoreNone }
                onActiveFocusChanged: if (activeFocus && !mine) selectAll()
                onVisibleChanged: if (!visible) mine = wrong = false
                onTextEdited: { mine = true; wrong = false }
                onAccepted: set()
                function set() { wrong = !OvcpGame.setClock(text); if (!wrong) { mine = false; editor.done() } }
            }
            Rectangle {
                objectName: "ovcp-clock-set"
                property string text: qsTr("Set the clock")
                width: 144; height: 44; radius: 6; color: "transparent"; border.color: OvcpLook.line
                Text { anchors.centerIn: parent; text: parent.text; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15 }
                Hit { space: false; activeFocusOnTab: false; onClicked: time.set() }
            }
        }
        Text { objectName: "ovcp-clock-wrong"; visible: OvcpGame.showsClock && time.wrong; width: parent.width; wrapMode: Text.WordWrap; color: OvcpLook.danger; font.family: OvcpLook.font; font.pixelSize: 15
               text: OvcpGame.score.length ? qsTr("Write minutes and seconds within the period: 0:00 to %1.").arg(OvcpGame.score.length) : qsTr("Write minutes and seconds, like 2:30.") }
        Text { objectName: "ovcp-clock-board"; visible: OvcpGame.showsClock && !!OvcpGame.score.board; width: parent.width; wrapMode: Text.WordWrap; color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 15
               text: qsTr("The scoreboard starts and stops the clock. A time set here goes on from there.") }
        // without OVR nobody else says how the time goes: the alerts of the period go by this
        Rectangle {
            objectName: "ovcp-clock-run"
            readonly property bool on: !!OvcpGame.score.running
            property string text: on ? qsTr("Stop the clock") : qsTr("Start the clock")
            visible: OvcpGame.showsClock && !OvcpGame.score.ovr
            width: 130; height: 30; radius: 6; color: "transparent"; border.color: on ? OvcpLook.home : OvcpLook.line
            Text { anchors.centerIn: parent; text: parent.text; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15 }
            Hit { space: false; onClicked: OvcpGame.runClock(!parent.on) }
        }
        Rectangle {
            anchors.right: parent.right; width: 70; height: 30; radius: 6; color: "transparent"; border.color: OvcpLook.line
            Text { anchors.centerIn: parent; text: qsTr("Done"); color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15 }
            MouseArea { anchors.fill: parent; onClicked: OvcpGame.closeScoreEditor() }
        }
    }
}
