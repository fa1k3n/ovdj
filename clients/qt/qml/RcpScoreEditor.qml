import QtQuick
import Ovdj.Core

// The score and the period by hand, under the bar. It always works; while OVR feeds the game time a change holds until its
// next report, and one press keeps it by hand (#191).
Rectangle {
    id: editor
    objectName: "rcp-score-editor"
    visible: Object.keys(RcpGame.edit).length > 0
    width: 280; height: edCol.implicitHeight + 24; radius: 10
    color: RcpLook.menu; border.color: RcpLook.line
    Column {
        id: edCol
        x: 16; y: 12; width: parent.width - 32; spacing: 10
        Text { visible: !!RcpGame.score.ovr; width: parent.width; wrapMode: Text.WordWrap; color: RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 15
               text: qsTr("The score comes from OVR: a change here holds until its next report.") }
        Rectangle {
            objectName: "rcp-score-byhand"
            visible: !!RcpGame.score.ovr
            property string text: qsTr("Keep it by hand")
            width: 130; height: 30; radius: 6; color: "transparent"; border.color: RcpLook.line
            Text { anchors.centerIn: parent; text: parent.text; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 15 }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: RcpGame.scoreByHand() }
        }
        Repeater {
            model: ["home", "away"]
            Row {
                required property string modelData
                spacing: 8
                Text { width: 80; text: RcpGame.score[modelData + "Code"]; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 18; font.weight: Font.Bold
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
            objectName: "rcp-period-next"
            property string text: RcpViews.nextPeriod // of this game's format (#289)
            visible: text !== ""
            width: 110; height: 30; radius: 6; color: "transparent"; border.color: RcpLook.line
            Text { anchors.centerIn: parent; text: parent.text; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 15 }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: RcpViews.periodNext() }
        }
        Rectangle {
            anchors.right: parent.right; width: 70; height: 30; radius: 6; color: "transparent"; border.color: RcpLook.line
            Text { anchors.centerIn: parent; text: qsTr("Done"); color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 15 }
            MouseArea { anchors.fill: parent; onClicked: RcpGame.closeScoreEditor() }
        }
    }
}
