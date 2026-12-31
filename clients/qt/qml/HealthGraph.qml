import QtQuick
import Ovdj.Core

// A graph of the health page (#737): `g` is one of EngineHealth.graphs. A line, or bars; the limits are dashed, and the line has a
// warning's colour over the first and danger's over the last. Under the mouse: what it was, and when.
Item {
    id: g
    property var of: ({})
    property bool bars: false
    readonly property var points: of.points || []
    readonly property real low: of.low || 0
    readonly property real high: of.high || 1
    readonly property var limits: of.limits || []
    readonly property var span: EngineHealth.span
    readonly property real first: 34 // the numbers of the scale
    readonly property real last: width - 8
    readonly property real over: 8
    readonly property real under: height - 22
    function py(v) { return under - (v - low) / (high - low) * (under - over) }
    // the last point is now
    function px(i) { return last - (points.length - 1 - i) * of.every / (span.to - span.from) * (last - first) }
    function tone(v) {
        if (bars) return Rink.warn
        for (let i = limits.length; i-- > 0;)
            if (v >= limits[i].at) return i > 0 ? Rink.danger : Rink.warn
        return Rink.acc
    }
    // which point the mouse is nearest; one that is not known has nothing to say
    readonly property int at: {
        if (!mouse.containsMouse || !points.length) return -1
        const i = Math.round(points.length - 1 - (last - mouse.mouseX) / (last - first) * (span.to - span.from) / of.every)
        return i >= 0 && i < points.length && points[i] !== null && points[i] !== undefined ? i : -1
    }
    Repeater {
        model: g.of.ticks || []
        Item {
            required property var modelData
            y: g.py(modelData); width: g.width
            Rectangle { x: g.first; width: g.last - g.first; height: 1; color: Rink.line }
            Txt { width: g.first - 6; y: -height / 2; horizontalAlignment: Text.AlignRight; px: 12; num: true; color: Rink.mute; text: Math.round(modelData) }
        }
    }
    Canvas {
        id: paint
        anchors.fill: parent
        property var key: [g.points, g.span, g.of.every, g.low, g.high, g.limits, g.bars, width, height, Rink.skin]
        onKeyChanged: requestPaint()
        onPaint: {
            const c = getContext("2d"), p = g.points
            c.reset()
            if (!p.length) return
            const known = i => p[i] !== null && p[i] !== undefined
            if (g.bars) {
                c.fillStyle = Rink.warn
                const w = Math.max(2, Math.min(5, g.of.every / (g.span.to - g.span.from) * (g.last - g.first) - 1))
                for (let i = 0; i < p.length; ++i)
                    if (p[i] > 0) c.fillRect(g.px(i) - w, g.py(p[i]), w, g.under - g.py(p[i]))
                return
            }
            c.strokeStyle = Rink.mute; c.lineWidth = 1
            for (const l of g.limits)
                for (let x = g.first; x < g.last; x += 10) c.fillStyle = Rink.mute, c.fillRect(x, Math.round(g.py(l.at)), Math.min(6, g.last - x), 1.5)
            // the line once for each part of the scale, cut to it
            const cut = [g.under + 2].concat(g.limits.map(l => g.py(l.at)), [0]), tones = [Rink.acc, Rink.warn, Rink.danger]
            for (let part = 0; part + 1 < cut.length; ++part) {
                c.save()
                c.beginPath(); c.rect(0, cut[part + 1], width, cut[part] - cut[part + 1]); c.clip()
                c.strokeStyle = c.fillStyle = tones[part]; c.lineWidth = 2; c.lineJoin = "round"
                c.beginPath()
                for (let i = 0; i < p.length; ++i) {
                    if (!known(i)) continue
                    const x = g.px(i), y = g.py(p[i])
                    if (i > 0 && known(i - 1)) c.lineTo(x, y)
                    else {
                        c.moveTo(x, y)
                        if (i + 1 === p.length || !known(i + 1)) c.fillRect(x - 1.5, y - 1.5, 3, 3) // alone
                    }
                }
                c.stroke()
                c.restore()
            }
        }
    }
    Repeater {
        model: g.limits
        Txt { required property var modelData; x: g.first + 4; y: g.py(modelData.at) - height - 1; px: 12; color: Rink.mute; text: modelData.text }
    }
    Repeater {
        model: EngineHealth.times
        Txt {
            required property string modelData
            required property int index
            readonly property real at: g.first + (g.last - g.first) * index / 4
            x: index === 0 ? at : index === 4 ? at - width : at - width / 2
            y: g.height - height; px: 12; num: true; color: Rink.mute; text: modelData
        }
    }
    Txt { anchors.centerIn: parent; anchors.verticalCenterOffset: -8; width: Math.min(implicitWidth, g.width - 20); visible: text !== ""; px: 13; font.weight: Font.DemiBold; color: Rink.strong; text: g.of.empty || "" }
    // now
    Rectangle {
        readonly property int i: g.points.length - 1
        visible: !g.bars && g.at < 0 && i >= 0 && g.points[i] !== null && g.points[i] !== undefined
        x: visible ? g.px(i) - 5.5 : 0; y: visible ? g.py(g.points[i]) - 5.5 : 0; width: 11; height: 11; radius: 5.5
        color: visible ? g.tone(g.points[i]) : Rink.acc; border.width: 2; border.color: Rink.panel
    }
    Item {
        visible: g.at >= 0
        readonly property real v: visible ? g.points[g.at] : 0
        x: visible ? g.px(g.at) - (g.bars ? 2 : 0) : 0
        Rectangle { y: g.over; width: 1; height: g.under - g.over; color: Rink.strong }
        Rectangle { visible: !g.bars; x: -5; y: g.py(parent.v) - 6; width: 12; height: 12; radius: 6; color: g.tone(parent.v); border.width: 2; border.color: Rink.panel }
        Rectangle {
            x: parent.x + 8 + width > g.width ? -width - 8 : 8; y: g.over; width: said.implicitWidth + 20; height: 24; radius: 6; color: Rink.panel2; border.width: 1; border.color: Rink.line
            Txt { id: said; objectName: g.objectName + "-says"; anchors.centerIn: parent; px: 12; num: true; font.weight: Font.DemiBold; color: Rink.strong
                  text: g.at < 0 ? "" : EngineHealth.clock(g.span.to - (g.points.length - 1 - g.at) * g.of.every) + " · " + Math.round(parent.parent.v) + (g.bars ? "" : " " + g.of.unit.split(" ")[0]) }
        }
    }
    MouseArea { id: mouse; anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.NoButton }
}
