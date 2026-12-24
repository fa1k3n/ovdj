import QtQuick
import Ovdj.Core

// The lane another goes over to (#220), as a chip: an arrow, that lane's icon and name in its colour, and the sign of a beat when
// the songs meet on it (#330). `opens`: a click is for its settings. `floats`: over a song, with an edge around it.
Rectangle {
    id: t
    property var then: ({})
    property bool opens: false
    property bool floats: false
    property real most: 180
    signal clicked()
    readonly property string says: then && then.says || ""
    property string text: then && then.name || ""
    property string kind: then && then.onBeat ? "beat" : "fade"
    property string icon: then && then.icon || ""
    property string look: then && then.color || ""
    readonly property color tint: Rink.lane(look)
    visible: text !== ""
    height: 28; radius: height / 2
    width: Math.min(most, row.spare + words.implicitWidth)
    // never seen through: it may lie over a song or a cover
    color: Rink.mix(tint, OvcpLook.bg, over.hovered && opens ? .34 : .16)
    border.width: 1.5; border.color: Rink.mix(tint, OvcpLook.bg, over.hovered && opens ? 1 : .65)
    Rectangle { visible: t.floats; z: -1; anchors.fill: parent; anchors.margins: -5; radius: height / 2; color: OvcpLook.bg }
    Row {
        id: row
        readonly property real spare: 22 + 13 + 16 + 2 * spacing + (beat.visible ? beat.width + spacing : 0)
        x: 10; height: parent.height; spacing: 6
        OvcpIcon { size: 13; name: "arrow"; color: Rink.mute; anchors.verticalCenter: parent.verticalCenter }
        OvcpIcon { size: 16; name: t.icon || "music"; color: t.tint; anchors.verticalCenter: parent.verticalCenter }
        Txt { id: words; text: t.text; px: 13; font.weight: Font.DemiBold; color: Rink.strong; anchors.verticalCenter: parent.verticalCenter
              width: Math.max(0, Math.min(implicitWidth, t.most - row.spare)) }
        OvcpIcon { id: beat; visible: t.kind === "beat"; size: 14; name: "beat"; color: t.tint; anchors.verticalCenter: parent.verticalCenter }
    }
    HoverHandler { id: over }
    MouseArea { enabled: t.opens; anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: t.clicked() }
    HoverTip { shown: over.hovered && t.says !== ""; text: t.says }
}
