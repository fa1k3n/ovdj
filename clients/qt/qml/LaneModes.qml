import QtQuick
import Puckspin.Core

// A lane's switches under its name, in the Set list's covers and its timeline alike (#151, #266). In two rows where the lane is
// high enough: how it plays (by itself, shuffle, repeat), and under it what Stop does and PFL. In a low lane one row, with
// the same two groups apart.
Item {
    id: m
    required property var s
    property string base // the start of the switches' names for the tests
    property bool two: false
    readonly property bool asked: goes.over || mixed.over || again.over || kept.over
    // what the switch under the mouse does
    readonly property string says: goes.over ? (s.goesOn ? qsTr("Plays on by itself") : s.auto ? qsTr("Goes over to %1").arg(s.then.name) : qsTr("Each song waits for a press"))
        : mixed.over ? (s.shuffle ? qsTr("Shuffle is on") : qsTr("Shuffle"))
        : again.over ? (s.loop ? qsTr("Repeat is on") : qsTr("Repeat"))
        : kept.over ? (s.hold ? qsTr("Carries on where it stopped") : qsTr("Stop goes to the next song")) : ""
    width: parent.width; height: two ? 41 : 18
    Row {
        spacing: m.two ? 12 : 3
        LaneMode { id: goes; addr: m.s.addr; objectName: m.base + "-auto"; flag: "AUTO"; on: !!m.s.auto; icon: "goeson" }
        LaneMode { id: mixed; addr: m.s.addr; objectName: m.base + "-shuffle"; flag: "SHUFFLE"; on: !!m.s.shuffle; icon: "shuffle" }
        LaneMode { id: again; addr: m.s.addr; objectName: m.base + "-loop"; flag: "LOOP"; on: !!m.s.loop; icon: "loop" }
    }
    Row {
        x: m.two ? 0 : m.width - width; y: m.two ? 23 : 0
        spacing: m.two ? 12 : 3
        LaneMode { id: kept; addr: m.s.addr; objectName: m.base + "-hold"; flag: "HOLD"; on: !!m.s.hold; icon: "carry" }
        LanePfl { addr: m.s.addr; objectName: m.base + "-pfl" }
    }
}
