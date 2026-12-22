import QtQuick
import Puckspin.Core

// Small moving bars and a word: this plays for the arena (#138). They stand still while it is paused.
Row {
    id: mark
    property bool moving: true
    property color tint
    property string text
    property int px: 12
    spacing: 6
    Row {
        height: mark.px + 1; spacing: 2
        anchors.verticalCenter: parent.verticalCenter
        Repeater {
            model: [[.45, 420], [1, 560], [.65, 350]]
            Rectangle {
                id: one
                required property var modelData
                property real at: modelData[0]
                anchors.bottom: parent.bottom
                width: 3; height: Math.max(2, Math.round(parent.height * at)); radius: 1
                color: mark.tint
                SequentialAnimation on at {
                    running: mark.visible && mark.moving
                    loops: Animation.Infinite
                    NumberAnimation { to: .2; duration: one.modelData[1]; easing.type: Easing.InOutSine }
                    NumberAnimation { to: 1; duration: one.modelData[1]; easing.type: Easing.InOutSine }
                }
            }
        }
    }
    Txt { text: mark.text; px: mark.px; font.weight: Font.Bold; color: mark.tint; anchors.verticalCenter: parent.verticalCenter }
}
