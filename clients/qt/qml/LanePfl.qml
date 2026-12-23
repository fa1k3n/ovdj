import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.Basic
import Puckspin.Core

// PFL on a lane's row (#215), beside its switches: what the lane plays is in the headphones too, before its fader. Lit in a
// colour of its own, as on a mixing desk; gray and dead when there are no headphones, or nobody hears them.
Rectangle {
    id: pfl
    property string addr
    readonly property var hp: RcpGame.headphones
    readonly property bool on: !!hp.lane && hp.lanes.includes(addr)
    readonly property bool can: !!hp.lane && (hp.heard || on)
    readonly property string says: !hp.lane ? qsTr("PFL: no headphones are set up") : !can ? qsTr("PFL: nobody hears the headphones (Setup › Sound)")
                                 : on ? qsTr("PFL is on: this lane is in the headphones") : qsTr("PFL: hear this lane in the headphones, before its fader")
    property string text: on ? "on" : can ? "off" : "dead"
    readonly property bool over: hand.containsMouse
    width: 24; height: 18; radius: 5
    opacity: can ? 1 : .4
    color: on ? RcpLook.pfl : over && can ? Rink.line : "transparent"
    border.width: 1; border.color: on ? RcpLook.pfl : Rink.mix(Rink.mute, Rink.panel, .35)
    RcpIcon { anchors.centerIn: parent; size: 13; renderer: Shape.GeometryRenderer; name: "headphones"; color: pfl.on ? RcpLook.onpfl : Rink.mute }
    MouseArea { id: hand; anchors.fill: parent; anchors.margins: -3; hoverEnabled: true; cursorShape: pfl.can ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: if (pfl.can) RcpGame.setPfl(pfl.addr, !pfl.on) }
    ToolTip {
        visible: pfl.over; delay: 300; x: 0; y: pfl.height + 6; padding: 8
        contentItem: Txt { text: pfl.says; px: 13; color: Rink.strong }
        background: Rectangle { radius: 8; color: RcpLook.bg; border.width: 1; border.color: RcpLook.line }
    }
}
