import QtQuick

// A QR code that Engine drew (#764), as rows of "0" and "1": dark on white in every skin, with the light edge that a camera needs.
Rectangle {
    id: q
    property var rows: []
    readonly property int dot: Math.max(1, Math.floor(width / (rows.length + 8)))
    implicitWidth: 180; implicitHeight: 180
    color: "white"
    radius: 4
    Canvas {
        anchors.centerIn: parent
        width: q.dot * q.rows.length; height: width
        property var rows: q.rows
        onRowsChanged: requestPaint()
        onPaint: {
            const c = getContext("2d")
            c.fillStyle = "white"; c.fillRect(0, 0, width, height)
            c.fillStyle = "black"
            q.rows.forEach((row, y) => { for (let x = 0; x < row.length; ++x) if (row[x] === "1") c.fillRect(x * q.dot, y * q.dot, q.dot, q.dot) })
        }
    }
}
