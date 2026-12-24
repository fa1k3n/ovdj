import QtQuick
import Ovdj.Core

// A lane's switches under its name, in the Set list's covers and its timeline alike (#151, #266). In two rows where the lane is
// high enough: how it plays (by itself, shuffle, repeat), and under it what Stop does and PFL. In a low lane one row, with
// the same two groups apart.
Item {
    id: m
    required property var s
    property string base // the start of the switches' names for the tests
    property bool two: false
    width: parent.width; height: two ? 41 : 18
    Row {
        spacing: m.two ? 12 : 3
        LaneMode { id: goes; addr: m.s.addr; objectName: m.base + "-auto"; flag: "AUTO"; on: !!m.s.auto; icon: "goeson"
                   says: m.s.goesOn ? qsTr("Plays on by itself") : m.s.auto ? qsTr("Goes over to %1").arg(m.s.then.name) : qsTr("Each song waits for a press") }
        LaneMode { id: mixed; addr: m.s.addr; objectName: m.base + "-shuffle"; flag: "SHUFFLE"; on: !!m.s.shuffle; icon: "shuffle"
                   says: m.s.shuffle ? qsTr("Shuffle is on: its songs come in any order") : qsTr("Shuffle: its songs in any order") }
        LaneMode { id: again; addr: m.s.addr; objectName: m.base + "-loop"; flag: "LOOP"; on: !!m.s.loop; icon: "loop"
                   says: m.s.loop ? qsTr("Repeat is on: after the last song, the first") : qsTr("Repeat: after the last song, the first") }
    }
    Row {
        x: m.two ? 0 : m.width - width; y: m.two ? 23 : 0
        spacing: m.two ? 12 : 3
        LaneMode { id: kept; addr: m.s.addr; objectName: m.base + "-hold"; flag: "HOLD"; on: !!m.s.hold; icon: "carry"
                   says: m.s.hold ? qsTr("Carries on where it stopped") : qsTr("Stop goes to the next song") }
        LanePfl { addr: m.s.addr; objectName: m.base + "-pfl" }
    }
}
