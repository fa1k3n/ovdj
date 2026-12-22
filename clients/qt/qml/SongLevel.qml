import QtQuick
import Puckspin.Core

// A song's own level (#92), wherever it plays, Spotify too: − and + by 1 dB, a double click on the number back to 0 dB.
// It goes on top of the pad's volume and of "make songs equally loud"; the server keeps a raised song from clipping.
Row {
    id: s
    property string clip
    readonly property real db: clip ? Number(RcpViews.gains[clip] || 0) : 0
    spacing: 8
    function fmt(d) { return d === 0 ? qsTr("0 dB") : (d > 0 ? "+" : "−") + Math.abs(d).toFixed(1) + " dB" }

    Txt { text: qsTr("Level"); px: 13; color: Rink.mute; anchors.verticalCenter: parent.verticalCenter }
    Btn { objectName: "btn-gain-down"; text: "−"; size: 16; width: 38; height: 34; enabled: !!s.clip && s.db > -20; onClicked: RcpViews.nudgeGain(s.clip, -1) }
    Txt {
        objectName: "gain-value"
        width: 66; horizontalAlignment: Text.AlignHCenter; anchors.verticalCenter: parent.verticalCenter
        text: s.fmt(s.db); num: true; px: 15; font.weight: Font.DemiBold
        color: s.db === 0 ? Rink.mute : Rink.strong
        MouseArea { anchors.fill: parent; onDoubleClicked: RcpViews.setGain(s.clip, 0) }
    }
    Btn { objectName: "btn-gain-up"; text: "+"; size: 16; width: 38; height: 34; enabled: !!s.clip && s.db < 10; onClicked: RcpViews.nudgeGain(s.clip, 1) }
}
