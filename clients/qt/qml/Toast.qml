import QtQuick

Rectangle {
    id: t
    property alias text: lab.text
    function show(msg) { lab.text = msg; opacity = 1; hide.restart() }
    objectName: "toast"
    width: lab.implicitWidth + 36
    height: 40
    radius: Rink.pillRadius(height)
    color: Rink.strong
    opacity: 0
    visible: opacity > 0
    Behavior on opacity { NumberAnimation { duration: 150 } }
    Txt { id: lab; anchors.centerIn: parent; color: Rink.bg; px: 15; font.weight: Font.DemiBold }
    Timer { id: hide; interval: 2600; onTriggered: t.opacity = 0 }
}
