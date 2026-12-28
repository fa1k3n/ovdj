import QtQuick
import Ovdj.Core

// Between two songs of a lane that mixes on the beat (#529), in the Set list's covers and its timeline alike: the sign of a beat, or
// that of a crossfade where the two do not fit, and why.
Item {
    id: mark
    property var into: ({}) // the mix that comes in: {meets, meetsSays}
    readonly property string kind: !into.meets ? "" : into.meets === "ON" ? "beat" : "fade"
    readonly property string text: into.meetsSays || ""
    visible: kind !== ""
    width: 20; height: 20
    OvcpIcon { anchors.centerIn: parent; size: 18; name: mark.kind === "fade" ? "tfade" : "beat"; color: mark.kind === "fade" ? Rink.warn : Rink.acc }
    HoverHandler { id: over }
    HoverTip { shown: over.hovered; text: mark.text }
}
