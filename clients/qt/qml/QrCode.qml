import QtQuick

// A QR code that Engine drew (#764), as rows of "0" and "1": dark on white in every skin, with the light edge that a camera needs.
// Its dark parts are items and no Canvas: that one stays white when it is painted before it is seen.
Rectangle {
    id: q
    property var rows: []
    readonly property int dot: Math.max(1, Math.floor(width / (rows.length + 8)))
    /// The dark parts, along each row: {x, y, n}.
    readonly property var parts: {
        const all = []
        rows.forEach((row, y) => {
            for (let x = 0, end; x < row.length; x = end + 1) {
                end = row.indexOf("0", x)
                if (end < 0) end = row.length
                if (end > x) all.push({ x: x, y: y, n: end - x })
            }
        })
        return all
    }
    implicitWidth: 180; implicitHeight: 180
    color: "white"
    radius: 4
    Item {
        objectName: q.objectName + "-drawn"
        visible: q.parts.length > 0
        anchors.centerIn: parent
        width: q.dot * q.rows.length; height: width
        Repeater {
            model: q.parts
            Rectangle { required property var modelData; x: modelData.x * q.dot; y: modelData.y * q.dot; width: modelData.n * q.dot; height: q.dot; color: "black" }
        }
    }
}
