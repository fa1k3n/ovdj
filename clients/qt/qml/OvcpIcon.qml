import QtQuick
import QtQuick.Window
import "ovcpicons.js" as Icons

// A pictogram of the OVCP In-game screen (ovcpicons.js), `size` px square, in `color`. An image and not a Shape: that one is
// drawn outside a scrolled list (#219).
Item {
    id: icon
    property string name: "tracks"
    property color color: "white"
    property real size: 22
    property real stroke: 1.8
    property string path: Icons.path(name)
    width: size; height: size
    Image {
        readonly property color c: icon.color
        readonly property string argb: [c.a, c.r, c.g, c.b].map(v => Math.round(v * 255).toString(16).padStart(2, "0")).join("")
        anchors.fill: parent
        source: icon.path === "" || icon.size <= 0 ? "" : "image://ovcpicon/" + Math.ceil(icon.size * Math.max(1, Screen.devicePixelRatio)) + "/" + icon.stroke + "/" + argb + "/" + encodeURIComponent(icon.path)
    }
}
