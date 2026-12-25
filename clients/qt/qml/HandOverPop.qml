import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// The settings of a hand-over, from its chip in the Set list (#330): what is chosen is set at once, and it can be removed.
Popup {
    id: pop
    objectName: "hand-over"
    property string addr
    property real px: 0
    property real py: 0
    readonly property var lane: OvcpViews.lanes.find(l => l.addr === addr) || null
    /// Under the chip, their left edges together where there is room.
    function openAt(of, chip) {
        const p = chip.mapToItem(parent, 0, chip.height + 6)
        addr = of; px = p.x; py = p.y
        open()
    }
    onLaneChanged: if (!lane || !lane.then.to) close() // removed, here or by another screen
    // no parent yet, or no more: its page is built in the background, and may go before it is done (#416)
    x: parent ? Math.max(4, Math.min(px, parent.width - width - 4)) : 0; y: parent ? Math.max(4, Math.min(py, parent.height - height - 4)) : 0
    width: 510; padding: 16; focus: true // Esc closes it, and the music plays on
    background: Rectangle { radius: 12; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line }
    onClosed: if (parent) parent.forceActiveFocus()
    contentItem: Column {
        spacing: 14
        HandOverSetup { width: parent.width; addr: pop.addr; named: "hand"; brief: true }
        Item { width: parent.width; height: 34
            Btn { objectName: "hand-remove"; height: 34; size: 13; border.color: Rink.danger; text: qsTr("Remove the hand-over"); onClicked: { GameTypes.setThen(pop.addr, "", 0, false); pop.close() } }
            Btn { objectName: "hand-automation"; anchors.right: done.left; anchors.rightMargin: 8; height: 34; size: 13; visible: Automations.known; text: qsTr("In Automation"); onClicked: { const a = pop.addr; pop.close(); Automations.openLane(a) } }
            Btn { id: done; objectName: "hand-done"; anchors.right: parent.right; height: 34; size: 13; text: qsTr("Done"); onClicked: pop.close() } }
    }
}
