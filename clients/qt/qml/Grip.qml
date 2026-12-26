import QtQuick

// What is taken in the hand and dragged, songs and lanes alike (#165). A press does nothing yet: a move past a few pixels
// starts the drag, and a release without one is a click. By touch the drag starts after a short hold, so that a swipe before
// it scrolls the list it lies in. A finger held and let go of without a move asks for the menu of a right click (#422): of the
// nearest item around it that has `menuAt(point)`, a point in that item.
MouseArea {
    id: grip
    property bool movable: true
    property bool slides: false    // a move that begins sideways is not a drag, but tells `slid`: the lane scrolls
    property bool dragging: false  // it is in the hand
    property bool given: false     // neither a click nor a drag any more, with the button still down
    property bool sliding: false
    property bool finger: false
    property bool far: false       // it was moved past those few pixels
    property bool held: false      // a finger was there for that short hold
    property point from            // where it was pressed, in the item
    property point start           // and in the window: the item may move under the hand
    signal began()
    signal tapped()
    signal lifted()
    signal carried(real x, real y)
    signal dropped(real x, real y)
    signal slid(real by)
    signal refused()               // a drag of what does not move
    signal lost()                  // taken from the hand, or put back unmoved
    property bool kept: false       // no list takes it from us; false until the press is known to be the mouse's
    preventStealing: kept
    hoverEnabled: true
    cursorShape: dragging ? Qt.ClosedHandCursor : movable ? Qt.OpenHandCursor : Qt.ArrowCursor
    function lift() { kept = true; dragging = true; lifted(); carried(mouseX, mouseY) }
    Timer { id: hold; interval: 350; onTriggered: if (grip.pressed && !grip.given && !grip.dragging) { grip.held = true; if (grip.movable) grip.lift() } }
    function asked() { let p = parent; while (p && !p.menuAt) p = p.parent; return p || null }
    onPressed: m => {
        finger = m.source !== Qt.MouseEventNotSynthesized
        kept = !finger
        from = Qt.point(m.x, m.y); start = mapToItem(null, m.x, m.y)
        dragging = false; given = false; sliding = false; far = false; held = false
        if (finger) hold.restart()
        began()
    }
    onPositionChanged: m => {
        if (!pressed || given) return
        const p = mapToItem(null, m.x, m.y), dx = p.x - start.x, dy = p.y - start.y
        if (sliding) return slid(dx)
        if (!far && Math.hypot(dx, dy) > 8) {
            far = true
            if (!dragging) {
                if (finger) { hold.stop(); if (held) refused(); given = true; return } // a swipe, or a hold of what does not move
                if (slides && Math.abs(dx) > Math.abs(dy)) { sliding = true; return slid(dx) }
                if (movable) return lift()
                refused()
            }
        }
        if (dragging) carried(m.x, m.y)
    }
    onReleased: m => {
        hold.stop()
        const had = dragging, click = !given && !sliding && containsMouse && !(far && movable)
        // where it is let go counts, also without a move to there first (touch)
        if (had && far) dropped(m.x, m.y)
        else if (had) lost()
        dragging = false; kept = false
        const menu = click && held && !far ? asked() : null
        if (menu) menu.menuAt(mapToItem(menu, m.x, m.y))
        else if (click) tapped()
    }
    onCanceled: { hold.stop(); dragging = false; kept = false; given = true; lost() }
}
