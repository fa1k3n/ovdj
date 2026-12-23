import QtQuick
import QtQuick.Shapes

// The 3 s undo (DC-29): a ring fills around the pointer while a struck row is held; 26 px for a mouse, 56 px for a finger.
Item {
    id: ring
    property real progress: 0
    property bool touch: false
    readonly property real r: touch ? 56 : 26
    readonly property real w: touch ? 8 : 5
    width: 2 * (r + w); height: width
    visible: false
    /// Centre it on (x, y) of its parent.
    function at(px, py) { x = px - width / 2; y = py - height / 2 }
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: Qt.rgba(46 / 255, 39 / 255, 23 / 255, .28); strokeWidth: ring.w; fillColor: Qt.rgba(1, 1, 1, .18)
            PathAngleArc { centerX: ring.r + ring.w; centerY: ring.r + ring.w; radiusX: ring.r; radiusY: ring.r; startAngle: 0; sweepAngle: 360 }
        }
        ShapePath {
            strokeColor: "#2f7d4a"; strokeWidth: ring.w; fillColor: "transparent"; capStyle: ShapePath.RoundCap
            PathAngleArc { centerX: ring.r + ring.w; centerY: ring.r + ring.w; radiusX: ring.r; radiusY: ring.r; startAngle: -90; sweepAngle: 360 * ring.progress }
        }
    }
}
