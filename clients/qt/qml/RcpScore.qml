import QtQuick
import Puckspin.Core

// The score bar (DC-23): power play, running penalties, team codes with crests, the score, the period and its clock;
// before puck drop "Puck drop" and the start time. A tap opens the score by hand (only while OVR is not connected).
Item {
    id: sb
    objectName: "rcp-score"
    readonly property var s: RcpGame.score
    width: row.implicitWidth
    component Pen: Rectangle {
        property string text
        property bool pp: false
        height: 25; width: pt.implicitWidth + 18; radius: 6
        color: pp ? RcpLook.brownt : RcpLook.pink
        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
        Text { id: pt; anchors.centerIn: parent; text: parent.text; color: parent.pp ? RcpLook.brown : "#2a1220"
               font.family: RcpLook.font; font.pixelSize: 13; font.weight: Font.Bold; font.letterSpacing: .8 }
    }
    Row {
        id: row
        height: parent.height
        spacing: 16
        Row { spacing: 6; anchors.verticalCenter: parent.verticalCenter
            Pen { visible: !!sb.s.ppHome; pp: true; text: "POWER PLAY" }
            Repeater { model: sb.s.penHome || []; Pen { required property string modelData; text: modelData } } }
        Text { objectName: "rcp-score-homecode"; text: sb.s.homeCode || "HOME"; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 19
               font.weight: Font.DemiBold; anchors.verticalCenter: parent.verticalCenter }
        Image { width: 44; height: 44; anchors.verticalCenter: parent.verticalCenter; sourceSize: Qt.size(88, 88)
                source: "image://rcpcrest/home/" + encodeURIComponent(sb.s.homeCode || "HOME") }
        Text { objectName: "rcp-score-home"; text: sb.s.home ?? 0; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 38; font.weight: Font.Bold
               width: Math.max(28, implicitWidth); horizontalAlignment: Text.AlignHCenter; anchors.verticalCenter: parent.verticalCenter }
        Item {
            width: Math.max(150, clk.implicitWidth + 52); height: 46; anchors.verticalCenter: parent.verticalCenter
            Rectangle { width: 1; height: parent.height; color: RcpLook.line }
            Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: RcpLook.line }
            Column {
                id: clk
                anchors.centerIn: parent
                Text { objectName: "rcp-period"; text: sb.s.top || ""; color: RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 13; anchors.horizontalCenter: parent.horizontalCenter }
                Text { objectName: "rcp-clock"; text: sb.s.clock || "––:––"; color: RcpLook.acc; font.family: RcpLook.font; font.pixelSize: sb.s.pre ? 24 : 30
                       font.weight: Font.DemiBold; anchors.horizontalCenter: parent.horizontalCenter }
            }
        }
        Text { objectName: "rcp-score-away"; text: sb.s.away ?? 0; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 38; font.weight: Font.Bold
               width: Math.max(28, implicitWidth); horizontalAlignment: Text.AlignHCenter; anchors.verticalCenter: parent.verticalCenter }
        Image { width: 44; height: 44; anchors.verticalCenter: parent.verticalCenter; sourceSize: Qt.size(88, 88)
                source: "image://rcpcrest/away/" + encodeURIComponent(sb.s.awayCode || "AWAY") }
        Text { objectName: "rcp-score-awaycode"; text: sb.s.awayCode || "AWAY"; color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 19
               font.weight: Font.DemiBold; anchors.verticalCenter: parent.verticalCenter }
        Row { spacing: 6; anchors.verticalCenter: parent.verticalCenter
            Repeater { model: sb.s.penAway || []; Pen { required property string modelData; text: modelData } }
            Pen { visible: !!sb.s.ppAway; pp: true; text: "POWER PLAY" } }
    }
    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: RcpGame.toggleScoreEditor() }
}
