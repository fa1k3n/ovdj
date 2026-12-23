import QtQuick

// As many rows as `of` says, for a Repeater. A plain number as its model makes every row anew when it changes, and one that is
// being dragged is gone from the hand; here rows come and go at the end, and the others stay.
ListModel {
    id: rows
    property int of: 0
    onOfChanged: fit()
    Component.onCompleted: fit()
    function fit() {
        while (count < of) append({ row: count })
        if (count > of) remove(of, count - of)
    }
}
