import QtQuick

Item {
    id: tg
    property bool on: false
    property alias text: lab.text
    signal toggled()
    implicitWidth: row.implicitWidth
    implicitHeight: 28
    Row {
        id: row
        anchors.verticalCenter: parent.verticalCenter
        spacing: 8
        Rectangle {
            width: 34; height: 18; radius: 9
            anchors.verticalCenter: parent.verticalCenter
            color: tg.on ? Rink.acc : Rink.line
            Rectangle { width: 14; height: 14; radius: 7; y: 2; x: tg.on ? 18 : 2; color: tg.on ? Rink.accInk : Rink.mute }
        }
        Txt { id: lab; u: true; px: 12; color: Rink.ink; anchors.verticalCenter: parent.verticalCenter }
    }
    // 44 px high for a finger
    Hit { anchors.margins: 0; anchors.topMargin: -8; anchors.bottomMargin: -8; onClicked: tg.toggled() }
}
