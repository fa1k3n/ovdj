import QtQuick
import Puckspin.Core

// What a press of a shortcut starts, and the shortcut it goes over to (#220). In Game type and in the deck's editor alike:
// it is the lane's own setting, kept with the game type. `named` begins its items' names.
Column {
    id: h
    property string addr
    property string named
    readonly property var pad: RcpViews.lanes.find(l => l.addr === addr) || null
    readonly property var then: pad && pad.then.to ? pad.then : null
    readonly property var others: RcpViews.lanes.filter(l => l.addr !== addr)
    readonly property var goals: others.filter(l => !l.pad)
    /// Goes over to `to` as it is set now, else in a crossfade of 4 s.
    function go(to) { GameTypes.setThen(addr, to, then ? then.n : 4000, !!then && then.beat) }
    /// Without a choice made: what comes back by itself after another (the music between), else the first there is.
    function begin() { const g = goals.find(l => l.resume) || goals[0]; if (g) go(g.addr) }
    spacing: 8

    component Head: Txt { px: 12; color: Rink.mute }

    Head { text: qsTr("Goes over to") }
    Flow {
        width: parent.width; spacing: 6
        Btn { objectName: h.named + "-then-none"; height: 30; size: 13; text: qsTr("Nothing"); kind: h.then ? "" : "acc"; onClicked: GameTypes.setThen(h.addr, "", 0, false) }
        Repeater {
            model: h.goals
            Btn { required property var modelData
                  objectName: h.named + "-then-" + modelData.addr; height: 30; size: 13; text: modelData.name
                  kind: h.then && h.then.to === modelData.addr ? "acc" : ""; onClicked: h.go(modelData.addr) }
        }
    }
    Flow {
        visible: !!h.then; width: parent.width; spacing: 6
        Btn { objectName: h.named + "-fade"; height: 30; size: 13; text: qsTr("Crossfade"); kind: h.then && !h.then.beat ? "acc" : ""
              onClicked: if (h.then.beat) GameTypes.setThen(h.addr, h.then.to, 4000, false) }
        Btn { objectName: h.named + "-beat"; height: 30; size: 13; text: qsTr("On the beat"); kind: h.then && h.then.beat ? "acc" : ""
              onClicked: if (!h.then.beat) GameTypes.setThen(h.addr, h.then.to, 8, true) }
        Item { width: 10; height: 30 }
        Repeater {
            model: h.then && h.then.beat ? [4, 8, 16, 32] : [0, 2000, 4000, 8000]
            Btn { required property int modelData
                  objectName: h.named + "-n-" + modelData; height: 30; size: 13
                  text: h.then && h.then.beat ? qsTr("%1 beats").arg(modelData) : modelData ? qsTr("%1 s").arg(modelData / 1000) : qsTr("At once")
                  kind: h.then && h.then.n === modelData ? "acc" : ""; onClicked: GameTypes.setThen(h.addr, h.then.to, modelData, h.then.beat) }
        }
    }
    Txt { objectName: h.named + "-says"; visible: !!h.then; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12
          color: h.then && (!h.then.can || h.then.beat && !h.then.onBeat) ? Rink.warn : Rink.mute
          text: !h.then ? "" : (!h.then.can ? h.then.says + ". " : h.then.beat ? qsTr("The songs that are next: %1. ").arg(h.then.how) : "")
                + qsTr("It goes over at the end of the song, or when you press Hand over.") }

    Head { text: qsTr("A press also starts") }
    Flow {
        width: parent.width; spacing: 6
        Repeater {
            // the one it goes over to is only made ready
            model: h.others.filter(l => !h.then || l.addr !== h.then.to)
            Btn { required property var modelData
                  readonly property bool on: !!h.pad && h.pad.with.includes(modelData.addr)
                  objectName: h.named + "-with-" + modelData.addr; height: 30; size: 13; text: modelData.name; kind: on ? "acc" : ""
                  onClicked: GameTypes.setWith(h.addr, modelData.addr, !on) }
        }
    }
}
