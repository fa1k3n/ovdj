import QtQuick
import QtQuick.Shapes

// The pictograms of the web client, drawn as strokes on a 24 × 24 grid.
Item {
    id: ic
    property string name
    property real size: 22
    property color color: Rink.ink
    readonly property var paths: ({
        goal: "M3 20V9a5 5 0 0 1 5-5h8a5 5 0 0 1 5 5v11M3 20h18M7 8l10 8M17 8L7 16M12 4v16",
        puck: "M4 9a8 3 0 1 0 16 0a8 3 0 1 0 -16 0M4 9v5c0 1.7 3.6 3 8 3s8-1.3 8-3V9",
        box: "M4.5 13a7.5 7.5 0 1 0 15 0a7.5 7.5 0 1 0 -15 0M12 13V9M10 3h4M12 3v2.5M18 6.5l1.5-1.5",
        pp: "M3 7h5M3 7v4h4a2.5 2.5 0 0 1 0 5H3M10 10l2 6 2-6M20 7l-4 7h5M20 7v10",
        timeout: "M4 5h16M12 5v14M8 19h8",
        zamboni: "M2 16V9h9l2-4h5v11zM18 16h3v-3h-3M4 17.5a2 2 0 1 0 4 0a2 2 0 1 0 -4 0M13 17.5a2 2 0 1 0 4 0a2 2 0 1 0 -4 0",
        skate: "M5 3h5v8l7 2a3 3 0 0 1 3 3v1H5zM3 20h18",
        fade: "M3 9h4l5-4v14l-5-4H3zM16 9l5 6M21 9l-5 6",
        whistle: "M4 14a5 5 0 1 0 10 0a5 5 0 1 0 -10 0M12 10l9-3v4l-7 2",
        next: "M5 5l9 7-9 7zM17 5v14",
        pause: "M8 5v14M16 5v14",
        play: "M7 5l12 7-12 7z",
        shuffle: "M3 7h4l10 10h4M3 17h4l3-3M14 10l3-3h4M18 4l3 3-3 3M18 14l3 3-3 3",
        auto: "M4 12a8 8 0 0 1 14-5.3M20 3v4.5h-4.5M20 12a8 8 0 0 1-14 5.3M4 21v-4.5h4.5"
    })
    width: size
    height: size
    visible: paths[name] !== undefined
    Shape {
        width: 24
        height: 24
        scale: ic.size / 24
        transformOrigin: Item.TopLeft
        ShapePath {
            strokeColor: ic.color
            strokeWidth: 2
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: ic.paths[ic.name] || "" }
        }
    }
}
