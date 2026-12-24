import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// PFL on a lane's row (#215), beside its switches: what the lane plays is in the headphones too, before its fader. Lit in a
// colour of its own, as on a mixing desk; gray and dead when there are no headphones, or nobody hears them.
Rectangle {
    id: pfl
    property string addr
    readonly property var hp: OvcpGame.headphones
    readonly property bool on: !!hp.lane && hp.lanes.includes(addr)
    readonly property bool can: !!hp.lane && (hp.heard || on)
    // its whole bus is, from the Mixer (#322)
    readonly property bool bus: !!hp.lane && hp.buses.includes(parseInt(addr))
    readonly property string says: !hp.lane ? qsTr("PFL: no headphones are set up") : !can ? qsTr("PFL: nobody hears the headphones (Setup › Sound)")
                                 : bus && !on ? qsTr("PFL is on for its whole bus, in the Mixer") : on ? qsTr("PFL is on: this lane is in the headphones") : qsTr("PFL: hear this lane in the headphones, before its fader")
    property string text: on ? "on" : bus ? "bus" : can ? "off" : "dead"
    readonly property bool over: hand.containsMouse
    width: 24; height: 18; radius: 5
    opacity: can ? 1 : .4
    color: on ? OvcpLook.pfl : over && can ? Rink.line : "transparent"
    border.width: 1; border.color: on || bus ? OvcpLook.pfl : Rink.mix(Rink.mute, Rink.panel, .35)
    OvcpIcon { anchors.centerIn: parent; size: 13; name: "headphones"; color: pfl.on ? OvcpLook.onpfl : pfl.bus ? OvcpLook.pfl : Rink.mute }
    MouseArea { id: hand; anchors.fill: parent; anchors.margins: -3; hoverEnabled: true; cursorShape: pfl.can ? Qt.PointingHandCursor : Qt.ArrowCursor
                onClicked: if (pfl.can) OvcpGame.setPfl(pfl.addr, !pfl.on) }
    HoverTip { shown: pfl.over; text: pfl.says }
}
