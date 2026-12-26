import QtQuick
import Ovdj.Core

// The sport's arena, blurred under a dark teal tint, behind every view; in Light the same arena, lightened (#417). The sport is that
// of the game type loaded (#441): without one, or with one there is no drawing of, the background is plain.
Rectangle {
    id: back
    readonly property var drawn: ["hockey", "bandy", "skating", "wrestling", "handball", "basketball", "hall"]
    readonly property string sport: drawn.includes(OvcpGame.sport) ? OvcpGame.sport : ""
    property string text: sport || "plain"
    color: OvcpLook.bg
    Image {
        anchors.fill: parent
        visible: back.sport !== ""
        source: back.sport === "" ? "" : "image://ovcpbg/" + (OvcpLook.light ? "light/" : "dark/") + back.sport
        fillMode: Image.PreserveAspectCrop
    }
    Rectangle {
        anchors.fill: parent; visible: !OvcpLook.light
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.rgba(9 / 255, 24 / 255, 30 / 255, .58) }
            GradientStop { position: 1; color: Qt.rgba(8 / 255, 20 / 255, 25 / 255, .72) }
        }
    }
}
