import QtQuick
import RinkDJ.Core

// Click a score for +1, right-click for −1; click the clock to start or stop it, the period for the next one (DC-05).
Row {
    id: sb
    spacing: 10
    component Led: Rectangle {
        id: led
        property alias text: v.text
        property int px: 30
        signal clicked(var mouse)
        width: Math.max(v.implicitWidth + 18, height * 1.15)
        height: px + 12
        radius: Rink.lcars ? 0 : 6
        color: Rink.sb
        border.color: Rink.lcars ? "transparent" : Rink.line
        Rectangle { visible: Rink.lcars; width: 6; height: parent.height; color: Rink.led }
        Txt { id: v; anchors.centerIn: parent; num: true; color: Rink.led; px: led.px; font.weight: Font.Bold }
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.LeftButton | Qt.RightButton; cursorShape: Qt.PointingHandCursor; onClicked: (m) => led.clicked(m) }
    }
    component Dot: Rectangle { width: 9; height: 9; radius: 5 }

    Dot { color: Rink.home; anchors.verticalCenter: parent.verticalCenter }
    Txt { objectName: "sb-home-short"; text: Engine.teams.home.short; u: true; color: Rink.strong; px: 19; font.weight: Font.Bold; anchors.verticalCenter: parent.verticalCenter }
    Led { objectName: "sb-home-score"; text: Engine.homeScore; anchors.verticalCenter: parent.verticalCenter
          onClicked: (m) => Engine.score("home", m.button === Qt.RightButton ? -1 : 1) }
    Column {
        anchors.verticalCenter: parent.verticalCenter
        spacing: 2
        Txt {
            objectName: "sb-period"
            anchors.horizontalCenter: parent.horizontalCenter
            text: Engine.period > 3 ? qsTr("Overtime") : qsTr("Period %1").arg(Engine.period)
            u: true; px: 11; color: Rink.mute
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Engine.periodNext() }
        }
        Led { objectName: "sb-clock"; px: 18; text: Util.fmt(Engine.clock); anchors.horizontalCenter: parent.horizontalCenter
              onClicked: Engine.clockToggle() }
    }
    Led { objectName: "sb-away-score"; text: Engine.awayScore; anchors.verticalCenter: parent.verticalCenter
          onClicked: (m) => Engine.score("away", m.button === Qt.RightButton ? -1 : 1) }
    Txt { objectName: "sb-away-short"; text: Engine.teams.away.short; u: true; color: Rink.strong; px: 19; font.weight: Font.Bold; anchors.verticalCenter: parent.verticalCenter }
    Dot { color: Rink.away; anchors.verticalCenter: parent.verticalCenter }
}
