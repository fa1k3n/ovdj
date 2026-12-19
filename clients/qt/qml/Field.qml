import QtQuick
import QtQuick.Controls.Basic

TextField {
    color: Rink.strong
    placeholderTextColor: Rink.mute
    selectByMouse: true
    font.family: Rink.font
    font.pixelSize: 16
    leftPadding: 10
    implicitHeight: 40
    background: Rectangle {
        color: Rink.panel2
        radius: Rink.radius
        border.color: parent.activeFocus ? Rink.acc : Rink.line
        border.width: parent.activeFocus ? 2 : 1
    }
}
