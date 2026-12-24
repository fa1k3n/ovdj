import QtQuick
import Ovdj.Core

// The blurred arena under a dark teal tint, behind every view; in Light a faint gray hint.
Item {
    Image {
        id: arena
        anchors.fill: parent
        source: OvcpLook.light ? "image://ovcpbg/light" : "image://ovcpbg/dark"
        fillMode: Image.PreserveAspectCrop
        opacity: OvcpLook.light ? .10 : 1
    }
    Rectangle {
        anchors.fill: parent; visible: !OvcpLook.light
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.rgba(9 / 255, 24 / 255, 30 / 255, .58) }
            GradientStop { position: 1; color: Qt.rgba(8 / 255, 20 / 255, 25 / 255, .72) }
        }
    }
}
