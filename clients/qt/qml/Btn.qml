import QtQuick

Rectangle {
    id: b
    property string text
    property string kind: ""      // "", "acc" or "red"
    property string sub: ""       // a second, smaller line
    property string icon: ""
    property string mark: ""      // a lane's icon, in its colour until the button is lit
    property color tint: lab.color
    property int size: 14
    readonly property bool hovered: ma.containsMouse
    signal clicked()

    implicitWidth: Math.max(row.implicitWidth, under.implicitWidth) + 28
    implicitHeight: sub ? 44 : 38
    radius: Rink.pillRadius(height)
    opacity: enabled ? 1 : 0.45
    color: kind === "acc" ? Rink.acc : kind === "red" ? Rink.danger : ma.containsMouse ? Rink.line : Rink.panel2
    border.width: kind ? 0 : 1
    border.color: Rink.line
    activeFocusOnTab: true
    Keys.onReturnPressed: if (enabled) clicked()
    Keys.onSpacePressed: (e) => { if (enabled) clicked(); e.accepted = true }

    Row {
        id: row
        anchors.centerIn: parent
        anchors.verticalCenterOffset: b.sub ? -8 : 0
        spacing: 6
        Icon { name: b.icon; size: b.size + 2; visible: b.icon !== ""; color: lab.color; anchors.verticalCenter: parent.verticalCenter }
        OvcpIcon { name: b.mark || "music"; size: b.size + 3; visible: b.mark !== ""; color: b.kind ? lab.color : b.tint; anchors.verticalCenter: parent.verticalCenter }
        Txt {
            id: lab
            text: b.text
            u: true
            px: b.size
            font.weight: Font.DemiBold
            color: b.kind ? Rink.accInk : Rink.strong
            anchors.verticalCenter: parent.verticalCenter
        }
    }
    Txt { id: under; visible: b.sub !== ""; text: b.sub; px: 12; color: b.kind ? Rink.accInk : Rink.mute
          anchors.horizontalCenter: parent.horizontalCenter; anchors.verticalCenter: parent.verticalCenter; anchors.verticalCenterOffset: 10 }
    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: b.clicked() }
    Rectangle { anchors.fill: parent; anchors.margins: -3; radius: b.radius + 3; color: "transparent"; border.color: Rink.acc; border.width: 2; visible: b.activeFocus }
}
