import QtQuick
import Ovdj.Core

// What a lane is held by: its name, and its empty part (#165). A click chooses the lane and a drag moves it up or down, the
// others making room. `view` has `lifted` (the lane in the hand) and `hand` (where that is, in the view), `binned` (it is over
// the bin) and `overBin(p)`; `lane` is the row, with `dy` (how far it is dragged), `landing` (where it lands, of LaneGroups; Media has `by`, how many places that is) and `grip`
// (what it is held by). `songs`: the row of them that a move sideways scrolls, when it is longer than what is seen.
Grip {
    id: head
    required property Item view
    required property Item lane
    required property Item column
    property Flickable songs: null
    property real startY: 0
    property real songsX: 0
    signal moved(int by)
    signal placed(int ch, int at) // among the lanes of a group (#264)
    signal thrown() // let go of over the bin (#170)
    // one that plays does not move, and says why (#316)
    readonly property string stuck: lane && lane.s && lane.s.stuck || ""
    movable: !stuck
    onStuckChanged: if (stuck && dragging) { letGo(); OvcpViews.toast(stuck) } // it was started while it was in the hand
    onRefused: { given = true; OvcpViews.toast(stuck) }
    slides: !!songs && songs.contentWidth > songs.width
    function follow() { lane.dy = column.mapFromItem(view, view.hand.x, view.hand.y).y - startY }
    function letGo() {
        if (view.lifted !== lane || lane.grip !== head) return
        view.lifted = null
        view.binned = false
        dragging = false
        given = true
        lane.dy = 0
    }
    onBegan: { startY = mapToItem(column, from.x, from.y).y; songsX = songs ? songs.contentX : 0 }
    // the button let go of after a double click is no click more: that one would take the focus from the field it opened (#290)
    onDoubleClicked: given = true
    onSlid: by => songs.contentX = Math.max(0, Math.min(songs.contentWidth - songs.width, songsX - by))
    onLifted: {
        lane.grip = head
        view.lifted = lane
        view.forceActiveFocus() // Esc is for what is in the hand, not for the music
    }
    onCarried: (x, y) => {
        view.hand = mapToItem(view, x, y)
        view.binned = view.overBin(view.hand)
        follow()
    }
    onDropped: (x, y) => {
        carried(x, y)
        const bin = view.binned, by = lane.by || 0, to = lane.landing || null
        letGo()
        if (bin) thrown()
        else if (to && !to.own) placed(to.ch, to.at)
        else if (by) moved(by)
    }
    onLost: letGo()
}
