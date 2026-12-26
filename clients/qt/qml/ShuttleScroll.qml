import QtQuick
import Ovdj.Core

// The ring of a ShuttlePRO scrolls a list (#384): faster the further it is turned.
Timer {
    id: s
    property Flickable list
    /// The list is what the ring is for now.
    property bool on: true
    signal moved()
    interval: 16; repeat: true; running: on && !!list && Controls.position !== 0
    onTriggered: {
        const p = Controls.position, top = list.originY, end = Math.max(top, top + list.contentHeight - list.height)
        list.contentY = Math.max(top, Math.min(end, list.contentY + p * Math.abs(p) * .7))
        moved()
    }
}
