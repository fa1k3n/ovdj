import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// "+ Add a bus" (#314): one of those in the server's default.toml that is not on the page yet. None is left: it says so.
Btn {
    id: b
    property string named
    objectName: named + "-bus-add"
    height: 28; size: 13; text: qsTr("+ Add a bus"); enabled: Ovcp.connected
    onClicked: menu.open()
    Popup {
        id: menu
        y: b.height + 4; x: b.width - width; width: 260; padding: 6; focus: true
        background: Rectangle { radius: 10; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line }
        contentItem: Column {
            Repeater {
                model: OvcpViews.busesLeft
                Rectangle {
                    required property var modelData
                    objectName: b.named + "-bus-add-" + modelData.ch
                    property string text: modelData.name
                    width: parent.width; height: 36; radius: 7
                    color: over.containsMouse ? Rink.mix(Rink.acc, Rink.panel, .3) : "transparent"
                    Txt { x: 10; width: parent.width - 16; height: parent.height; text: parent.text; px: 14; color: Rink.strong }
                    MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { const ch = parent.modelData.ch; menu.close(); GameTypes.addBus(ch) } }
                }
            }
            Txt { objectName: b.named + "-bus-none"; visible: !OvcpViews.busesLeft.length; x: 10; width: parent.width - 20; topPadding: 8; bottomPadding: 8; px: 13; color: Rink.mute
                  wrapMode: Text.WordWrap; elide: Text.ElideNone; text: qsTr("Every bus of this server is shown. Another one is set up in default.toml.") }
        }
    }
}
