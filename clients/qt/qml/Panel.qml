import QtQuick

Rectangle {
    id: p
    property string title
    property color accent: Rink.acc
    default property alias content: inner.data
    property real pad: 16
    color: Rink.panel
    radius: Rink.radius
    border.width: 1
    border.color: Rink.line
    Txt {
        id: head
        visible: p.title !== ""
        x: p.pad; y: 12
        text: p.title
        u: true
        px: 12
        font.weight: Font.DemiBold
        color: Rink.mute
    }
    Item {
        id: inner
        anchors.fill: parent
        anchors.leftMargin: p.pad
        anchors.rightMargin: p.pad
        anchors.topMargin: p.title !== "" ? 38 : p.pad
        anchors.bottomMargin: p.pad
    }
}
