import QtQuick
import Puckspin.Core

// The blurred arena under a dark teal tint, behind every view; in Light a faint gray hint.
Item {
    Image {
        id: arena
        anchors.fill: parent
        source: RcpLook.light ? "image://rcpbg/light" : "image://rcpbg/dark"
        fillMode: Image.PreserveAspectCrop
        opacity: RcpLook.light ? .10 : 1
    }
    Rectangle {
        anchors.fill: parent; visible: !RcpLook.light
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.rgba(9 / 255, 24 / 255, 30 / 255, .58) }
            GradientStop { position: 1; color: Qt.rgba(8 / 255, 20 / 255, 25 / 255, .72) }
        }
    }
}
