import QtQuick
import Puckspin.Core

// A pad as a chip in the preview of a game type (#49): its pictogram in its colour and its name; dashed for a sound effect,
// struck through for one that goes.
Rectangle {
    id: chip
    property string name
    property string icon
    property string tint: ""
    property bool pad: false
    property bool gone: false
    property bool added: false
    implicitWidth: row.implicitWidth + 22
    implicitHeight: 32
    radius: 16
    color: pad ? "transparent" : Rink.panel2
    border.width: pad || added ? 1 : 0
    border.color: added ? Rink.acc : Rink.line
    opacity: gone ? 0.55 : 1
    Row {
        id: row
        anchors.centerIn: parent
        spacing: 7
        RcpIcon { name: chip.icon; size: 17; color: Rink.lane(chip.tint); anchors.verticalCenter: parent.verticalCenter }
        Txt { text: chip.name; px: 14; font.weight: Font.DemiBold; color: chip.gone ? Rink.mute : Rink.strong; font.strikeout: chip.gone
              anchors.verticalCenter: parent.verticalCenter }
    }
}
