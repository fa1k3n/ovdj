import QtQuick
import Puckspin.Core

// The colour at the left end of a lane in the Set list; it glows while the lane plays for the arena (#138).
Item {
    id: bar
    property color tint
    property bool lit: false
    width: 4
    Rectangle {
        visible: bar.lit
        y: -8; width: 26; height: parent.height + 16; radius: 8
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0; color: Qt.alpha(bar.tint, .65) }
            GradientStop { position: 1; color: Qt.alpha(bar.tint, 0) }
        }
    }
    Rectangle { y: bar.lit ? -4 : 0; width: bar.lit ? 6 : 4; height: parent.height - 2 * y; radius: 3; color: bar.tint }
}
