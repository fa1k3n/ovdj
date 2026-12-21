import QtQuick
import RinkDJ.Core

// The header's scoreboard on RCP, in the look of the engine's (DC-05): the match from the server. Click a score for
// +1, right-click for −1, the period for the next one; the clock comes from OVR or the match as set.
Row {
    id: sb
    spacing: 10
    readonly property var s: RcpViews.score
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
    Txt { objectName: "sb-home-short"; text: sb.s.homeCode || ""; u: true; color: Rink.strong; px: 19; font.weight: Font.Bold; anchors.verticalCenter: parent.verticalCenter }
    Led { objectName: "sb-home-score"; text: sb.s.home === undefined ? "0" : String(sb.s.home); anchors.verticalCenter: parent.verticalCenter
          onClicked: (m) => RcpViews.changeScore("home", m.button === Qt.RightButton ? -1 : 1) }
    Column {
        anchors.verticalCenter: parent.verticalCenter
        spacing: 2
        Txt {
            objectName: "sb-period"
            anchors.horizontalCenter: parent.horizontalCenter
            text: sb.s.top || ""
            u: true; px: 11; color: Rink.mute
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: RcpViews.periodNext() }
        }
        Led { objectName: "sb-clock"; px: 18; text: sb.s.clock || "––:––"; anchors.horizontalCenter: parent.horizontalCenter }
    }
    Led { objectName: "sb-away-score"; text: sb.s.away === undefined ? "0" : String(sb.s.away); anchors.verticalCenter: parent.verticalCenter
          onClicked: (m) => RcpViews.changeScore("away", m.button === Qt.RightButton ? -1 : 1) }
    Txt { objectName: "sb-away-short"; text: sb.s.awayCode || ""; u: true; color: Rink.strong; px: 19; font.weight: Font.Bold; anchors.verticalCenter: parent.verticalCenter }
    Dot { color: Rink.away; anchors.verticalCenter: parent.verticalCenter }
}
