import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// A right click on a lane, in the Set list and in Game type (#313).
Popup {
    id: menu
    property string addr
    signal edit(string addr)
    signal rename(string addr)
    signal remove(string addr)
    property bool renames: true // the page has the name's own field
    function openAt(of, p) { addr = of; x = Math.max(0, Math.min(p.x, parent.width - width - 4)); y = Math.max(0, Math.min(p.y, parent.height - implicitHeight - 4)); open() }
    readonly property var lane: OvcpViews.lanes.find(l => l.addr === addr) || null
    onLaneChanged: if (!lane) close()
    width: 200; padding: 6; focus: true // Esc closes it, and the music plays on
    background: Rectangle { radius: 10; color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line }
    onClosed: parent.forceActiveFocus()
    component Choice: Rectangle {
        id: choice
        property string text
        signal chosen()
        width: parent.width; height: visible ? 36 : 0; radius: 7
        color: over.containsMouse && enabled ? Rink.mix(Rink.acc, Rink.panel, .3) : "transparent"
        opacity: enabled ? 1 : .45
        Txt { x: 10; width: parent.width - 16; height: parent.height; text: choice.text; px: 14; color: Rink.strong }
        MouseArea { id: over; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { menu.close(); choice.chosen() } }
    }
    contentItem: Column {
        Choice { objectName: "lane-menu-edit"; text: qsTr("Edit lane…"); onChosen: menu.edit(menu.addr) }
        Choice { objectName: "lane-menu-rename"; visible: menu.renames; text: qsTr("Rename"); onChosen: menu.rename(menu.addr) }
        // one that plays for the arena is not taken (#170)
        Choice { objectName: "lane-menu-remove"; enabled: !!menu.lane && !(menu.lane.sounds && !menu.lane.paused); text: qsTr("Remove lane…"); onChosen: menu.remove(menu.addr) }
    }
}
