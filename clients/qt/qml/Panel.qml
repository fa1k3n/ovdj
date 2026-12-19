import QtQuick

Rectangle {
    id: p
    property string title
    property color accent: Rink.acc
    default property alias content: inner.data
    property real pad: 16
    color: Rink.panel
    radius: Rink.radius
    border.width: Rink.lcars ? 0 : 1
    border.color: Rink.line
    Rectangle { visible: Rink.lcars; width: 6; height: parent.height; color: p.accent }
    Txt {
        id: head
        visible: p.title !== ""
        x: p.pad + (Rink.lcars ? 6 : 0); y: 12
        text: p.title
        u: true
        px: 12
        font.weight: Font.DemiBold
        color: Rink.lcars ? p.accent : Rink.mute
    }
    Item {
        id: inner
        anchors.fill: parent
        anchors.leftMargin: p.pad + (Rink.lcars ? 6 : 0)
        anchors.rightMargin: p.pad
        anchors.topMargin: p.title !== "" ? 38 : p.pad
        anchors.bottomMargin: p.pad
    }
}
