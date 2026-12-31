import QtQuick

// A row of the health page (#737): a name, how it has been (a small line, or a strip with a gap for each time it was wrong), and what it is now.
Item {
    id: r
    property var of: ({})
    property real nameWidth: 96
    readonly property var points: of.points || []
    width: parent ? parent.width : 0; height: 26
    Txt { id: name; objectName: r.objectName + "-name"; width: r.nameWidth; anchors.verticalCenter: parent.verticalCenter; px: 14; text: r.of.name || "" }
    Txt { id: how; x: name.width + 10; anchors.verticalCenter: parent.verticalCenter; px: 14; color: Rink.mute; text: r.of.text || "" }
    Item {
        id: mid
        // beside the words, when it has some, and then as far to the right in every row
        readonly property bool aside: how.text !== ""
        x: aside ? r.width - 64 - width : name.width + 10
        width: aside ? Math.max(0, Math.min(96, r.width - 64 - how.x - how.width - 10)) : Math.min(150, r.width - name.width - 20 - Math.max(76, value.width + 12))
        height: 22; anchors.verticalCenter: parent.verticalCenter
        Rectangle { visible: r.points.length > 0; y: 21; width: parent.width; height: 1; color: Rink.line }
        Canvas {
            anchors.fill: parent
            visible: r.points.length > 0
            property var key: [r.points, r.of.high, width, Rink.skin]
            onKeyChanged: requestPaint()
            onPaint: {
                const c = getContext("2d"), p = r.points, n = p.length
                c.reset(); c.strokeStyle = Rink.acc; c.lineWidth = 1.5; c.lineJoin = "round"
                c.beginPath()
                let on = false
                for (let i = 0; i < n; ++i) {
                    if (p[i] === null || p[i] === undefined) { on = false; continue }
                    const x = n > 1 ? width * i / (n - 1) : width, y = 20 - Math.min(1, p[i] / r.of.high) * 18
                    if (on) c.lineTo(x, y); else c.moveTo(n > 1 && i === n - 1 ? x - 3 : x, y)
                    if (!on && i === n - 1) c.lineTo(x, y)
                    on = true
                }
                c.stroke()
            }
        }
        Rectangle {
            visible: !!r.of.gaps; anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: 10; radius: 3; color: Rink.mix(Rink.acc, Rink.panel, .55)
            Repeater {
                model: r.of.gaps || []
                Rectangle { required property var modelData
                            readonly property real wide: Math.max(5, (modelData[1] - modelData[0]) * mid.width)
                            x: Math.min(modelData[0] * mid.width, mid.width - wide) - 2; width: wide + 4; height: 10; color: Rink.panel
                            Rectangle { x: 2; width: parent.wide; height: 10; color: Rink.danger } }
            }
        }
    }
    Row {
        id: value
        anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: 4
        Txt { id: is; objectName: r.objectName + "-value"; px: 14; num: true; font.weight: Font.DemiBold; color: r.of.wrong ? Rink.danger : Rink.strong; text: r.of.value || "" }
        Txt { visible: text !== ""; anchors.baseline: is.baseline; px: 14; color: Rink.mute; text: r.of.unit || "" }
    }
}
