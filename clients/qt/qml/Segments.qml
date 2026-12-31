import QtQuick

// A choice between a few things that are seen one at a time (#737): `all` is [{is, name}]. By key as the tabs: the arrows.
Rectangle {
    id: s
    property string named
    property var all: []
    property string on
    signal chosen(string is)
    implicitWidth: Math.ceil(row.width) + 6; implicitHeight: 40
    radius: Math.min(9, Rink.pillRadius(40))
    color: Rink.panel; border.width: 1; border.color: Rink.line
    function step(by) {
        const i = all.findIndex(a => a.is === on) + by
        if (all[i]) { s.chosen(all[i].is); parts.itemAt(i).forceActiveFocus() }
    }
    Row {
        id: row
        x: 3; y: 3
        Repeater {
            id: parts
            model: s.all
            Rectangle {
                id: one
                required property var modelData
                readonly property bool on: s.on === modelData.is
                property string text: modelData.name
                objectName: s.named + "-" + modelData.is
                width: word.implicitWidth + 32; height: s.height - 6
                radius: s.radius - 2
                color: on ? Rink.acc : over.containsMouse ? Rink.panel2 : "transparent"
                border.width: activeFocus ? 2 : 0; border.color: Rink.strong
                activeFocusOnTab: true
                Keys.onRightPressed: s.step(1)
                Keys.onLeftPressed: s.step(-1)
                Keys.onReturnPressed: s.chosen(modelData.is)
                Keys.onSpacePressed: s.chosen(modelData.is)
                Txt { id: word; anchors.centerIn: parent; text: one.text; px: 14; font.weight: Font.DemiBold; color: one.on ? Rink.accInk : Rink.strong }
                MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: s.chosen(one.modelData.is) }
            }
        }
    }
}
