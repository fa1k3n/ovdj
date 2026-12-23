import QtQuick
import QtQuick.Shapes
import QtQuick.Controls.Basic
import Puckspin.Core

// The lane another goes over to (#220): an arrow and its name, with the sign of a beat when the songs meet on it. `bare`: the
// sign alone, among a lane's switches; under the mouse it says all.
Rectangle {
    id: t
    property var then: ({})
    property bool bare: false
    property real most: 140
    readonly property string says: then && then.says || ""
    property string text: then && then.name || ""
    property string kind: then && then.onBeat ? "beat" : "fade"
    visible: text !== ""
    height: bare ? 18 : 24; width: bare ? 24 : Math.min(most, row.implicitWidth + 16); radius: bare ? 5 : 12
    color: bare ? "transparent" : Qt.alpha(RcpLook.bg, .86)
    border.width: bare ? 1 : 0; border.color: RcpLook.violet
    Row {
        id: row
        anchors.centerIn: parent; spacing: 6
        RcpIcon { size: t.bare ? 13 : 16; renderer: Shape.GeometryRenderer; name: t.bare && t.kind === "beat" ? "beat" : "handover"; color: RcpLook.violet; anchors.verticalCenter: parent.verticalCenter }
        Txt { visible: !t.bare; text: t.text; px: 13; font.weight: Font.DemiBold; color: RcpLook.violet; anchors.verticalCenter: parent.verticalCenter
              width: Math.min(implicitWidth, t.most - 38 - (beat.visible ? 20 : 0)) }
        RcpIcon { id: beat; visible: !t.bare && t.kind === "beat"; size: 14; renderer: Shape.GeometryRenderer; name: "beat"; color: RcpLook.acc; anchors.verticalCenter: parent.verticalCenter }
    }
    HoverHandler { id: over; enabled: t.says !== "" }
    ToolTip {
        visible: over.hovered && t.says !== ""; delay: 300; x: 0; y: t.height + 6; padding: 8
        contentItem: Txt { text: t.says; px: 13; color: Rink.strong }
        background: Rectangle { radius: 8; color: RcpLook.bg; border.width: 1; border.color: RcpLook.line }
    }
}
