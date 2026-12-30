import QtQuick
import QtQuick.Layouts

// A box of the health page (#737): what it is about, how it is now, and a graph or rows.
Rectangle {
    id: c
    property string title
    property string value
    property string unit
    property string note
    default property alias content: inner.data
    Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 1
    implicitHeight: inner.y + inner.height + (note !== "" ? foot.height + 6 : 0) + 14
    color: Rink.panel; border.width: 1; border.color: Rink.line; radius: Rink.radius
    Txt { x: 14; y: 12; height: 24; width: c.width - 34 - now.width; px: 14; font.weight: Font.DemiBold; color: Rink.strong; text: c.title }
    Row { id: now; anchors.right: parent.right; anchors.rightMargin: 14; y: 12; height: 24; spacing: 5
        Txt { id: is; objectName: c.objectName + "-value"; height: 24; px: 18; num: true; font.weight: Font.Bold; color: Rink.strong; text: c.value }
        Txt { visible: text !== ""; anchors.baseline: is.baseline; px: 13; color: Rink.mute; text: c.unit } }
    Column { id: inner; x: 14; y: 42; width: c.width - 28 }
    Txt { id: foot; objectName: c.objectName + "-note"; visible: c.note !== ""; x: 14; y: inner.y + inner.height + 4; width: c.width - 28; px: 13; color: Rink.mute; wrapMode: Text.WordWrap; elide: Text.ElideNone; text: c.note }
}
