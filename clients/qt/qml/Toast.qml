import QtQuick
import Ovdj.Core

// A notice (#235): what was done or refused, in the middle of the window for a moment, in the look of the app's menus and the
// same on every view. It takes no press. One of these in In-game and one for the other views, centred by who holds it.
Rectangle {
    id: t
    objectName: "toast"
    property alias text: lab.text
    function show(msg) { lab.text = msg; opacity = 1; hide.interval = Math.max(2600, msg.length * 60); hide.restart() }
    width: Math.min((parent ? parent.width : 600) - 48, 560, lab.implicitWidth + 48)
    height: lab.height + 28
    radius: 13
    color: OvcpLook.menu
    border.width: 1.5; border.color: OvcpLook.acc
    opacity: 0
    visible: opacity > 0
    Behavior on opacity { NumberAnimation { duration: 150 } }
    // off the page behind it, on the light look too
    Rectangle { z: -1; anchors.fill: parent; anchors.margins: -5; radius: 18; color: Qt.alpha("#000000", OvcpLook.light ? .12 : .35) }
    Text { id: lab; anchors.centerIn: parent; width: Math.min(implicitWidth, t.width - 48); wrapMode: Text.WordWrap; horizontalAlignment: Text.AlignHCenter
           textFormat: Text.PlainText; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 17; font.weight: Font.DemiBold }
    Timer { id: hide; onTriggered: t.opacity = 0 }
}
