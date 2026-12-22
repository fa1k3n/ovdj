import QtQuick
import Puckspin.Core

// The score and the period by hand, under the bar (only while OVR is not connected).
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
            objectName: "rcp-period-next"
            visible: !RcpGame.score.ovr
            property string text: "Next period"
            width: 110; height: 30; radius: 6; color: "transparent"; border.color: RcpLook.line
            Text { anchors.centerIn: parent; text: parent.text; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 15 }
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: RcpViews.periodNext() }
        }
        Rectangle {
            anchors.right: parent.right; width: 70; height: 30; radius: 6; color: "transparent"; border.color: RcpLook.line
            Text { anchors.centerIn: parent; text: RcpGame.score.ovr ? "Close" : "Done"; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 15 }
            MouseArea { anchors.fill: parent; onClicked: RcpGame.closeScoreEditor() }
        }
    }
}
