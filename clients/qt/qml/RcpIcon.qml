import QtQuick
import QtQuick.Shapes
import "rcpicons.js" as Icons

// A pictogram of the RCP In-game screen (rcpicons.js), `size` px square, in `color`.
Item {
    id: icon
    property string name: "tracks"
    property color color: "white"
    property real size: 22
    property real stroke: 1.8
    // CurveRenderer draws outside a clipping list (Qt 6): small icons in scrolled lists use Shape.GeometryRenderer
    property int renderer: Shape.CurveRenderer
    width: size; height: size
    Shape {
        anchors.fill: parent
        preferredRendererType: icon.renderer
        transform: Scale { xScale: icon.size / 24; yScale: icon.size / 24 }
        ShapePath {
            strokeColor: icon.color
            strokeWidth: icon.stroke
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: Icons.path(icon.name) }
        }
    }
}
