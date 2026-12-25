import QtQuick
import Ovdj.Core

// The score and the period by hand, under the bar. It always works; while OVR feeds the game time a change holds until its
// next report, and one press keeps it by hand (#191).
Rectangle {
    id: editor
    objectName: "ovcp-score-editor"
    visible: Object.keys(OvcpGame.edit).length > 0
    width: 280; height: edCol.implicitHeight + 24; radius: 10
    color: OvcpLook.menu; border.color: OvcpLook.line
    Column {
        id: edCol
        x: 16; y: 12; width: parent.width - 32; spacing: 10
        Text { visible: !!OvcpGame.score.ovr; width: parent.width; wrapMode: Text.WordWrap; color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 15
               text: qsTr("The score comes from OVR: a change here holds until its next report.") }
        Rectangle {
            objectName: "ovcp-score-byhand"
            visible: !!OvcpGame.score.ovr
            property string text: qsTr("Keep it by hand")
            width: 130; height: 30; radius: 6; color: "transparent"; border.color: OvcpLook.line
            Text { anchors.centerIn: parent; text: parent.text; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15 }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: OvcpGame.scoreByHand() }
        }
        Repeater {
            model: ["home", "away"]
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
                        MouseArea { enabled: parent.modelData !== 0; anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                    onClicked: OvcpGame.editScore(parent.parent.modelData, parent.modelData) }
                    }
                }
            }
        }
        Rectangle {
            objectName: "ovcp-period-next"
            property string text: OvcpViews.nextPeriod // of this game's format (#289)
            visible: text !== ""
            width: 110; height: 30; radius: 6; color: "transparent"; border.color: OvcpLook.line
            Text { anchors.centerIn: parent; text: parent.text; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15 }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: OvcpViews.periodNext() }
        }
        // without OVR nobody else says how the time goes: the alerts of the period go by this
        Rectangle {
            objectName: "ovcp-clock-run"
            readonly property bool on: !!OvcpGame.score.running
            property string text: on ? qsTr("Stop the clock") : qsTr("Start the clock")
            visible: !OvcpGame.score.ovr
            width: 130; height: 30; radius: 6; color: "transparent"; border.color: on ? OvcpLook.home : OvcpLook.line
            Text { anchors.centerIn: parent; text: parent.text; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15 }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: OvcpGame.runClock(!parent.on) }
        }
        Rectangle {
            anchors.right: parent.right; width: 70; height: 30; radius: 6; color: "transparent"; border.color: OvcpLook.line
            Text { anchors.centerIn: parent; text: qsTr("Done"); color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 15 }
            MouseArea { anchors.fill: parent; onClicked: OvcpGame.closeScoreEditor() }
        }
    }
}
