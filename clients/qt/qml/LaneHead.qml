import QtQuick
import Puckspin.Core

// A lane's name in the set list, the same in both its views (#165): a click chooses the lane, a double click names it, and
// a drag moves it up or down, the others making room. `view` has `lifted` (the lane in the hand) and `hand` (where that is,
// in the view), `binned` (it is over the bin) and `overBin(p)`; `lane` is the row, with `dy` (how far it is dragged) and `by` (how many places that is).
MouseArea {
    id: head
    required property Item view
    required property Item lane
    required property Item column
    property bool dragging: false
    property bool given: false // let go of by Esc, with the button still down
    property real startY: 0
    signal tapped()
    signal moved(int by)
    signal thrown() // let go of over the bin (#170)
    preventStealing: true
    hoverEnabled: true
    cursorShape: dragging ? Qt.ClosedHandCursor : Qt.OpenHandCursor
    function follow() { lane.dy = column.mapFromItem(view, view.hand.x, view.hand.y).y - startY }
    function letGo() {
        const by = dragging ? lane.by : 0
        if (dragging) { view.lifted = null; view.binned = false }
        dragging = false
        given = true
        lane.dy = 0
        return by
    }
    onPressed: m => { startY = mapToItem(column, m.x, m.y).y; dragging = false; given = false }
    onPositionChanged: m => {
        if (!pressed || given) return
        view.hand = mapToItem(view, m.x, m.y)
        if (!dragging && Math.abs(mapToItem(column, m.x, m.y).y - startY) > 8) {
            dragging = true
            view.lifted = lane
            view.forceActiveFocus() // Esc is for what is in the hand, not for the music
        }
        if (dragging) { view.binned = view.overBin(view.hand); follow() }
    }
    onReleased: m => {
        // where it is let go counts, also without a move to there first (touch)
        if (dragging) { view.hand = mapToItem(view, m.x, m.y); view.binned = view.overBin(view.hand) }
        const click = !dragging && !given, bin = dragging && view.binned, by = letGo()
        if (click) tapped()
        else if (bin) thrown()
        else if (by) moved(by)
    }
    onCanceled: letGo()
}
