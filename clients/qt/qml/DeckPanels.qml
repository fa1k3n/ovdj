import QtQuick
import Ovdj.Core

// A Stream Deck's own settings, in Setup › Controllers (#435): its look and what its keys do. `set`: what is kept (Control);
// `dev`: what drives it (StreamDeck).
Column {
    id: d
    property var set
    property var dev
    spacing: 14
    Panel {
        width: parent.width; height: lookCol.height + 60
        title: qsTr("The keys' look")
        Column {
            id: lookCol
            y: 4; width: parent.width; spacing: 10
            Row { spacing: 8
                Repeater {
                    model: [["lcars", qsTr("LCARS")], ["solarized-dark", qsTr("Solarized Dark")], ["solarized-light", qsTr("Solarized Light")]]
                    Btn { required property var modelData
                          objectName: "deck-skin-" + modelData[0]; text: modelData[1]; height: 32
                          kind: d.set.skin === modelData[0] ? "acc" : ""
                          onClicked: d.set.skin = modelData[0] } } }
            Row { spacing: 8
                Repeater {
                    model: [30, 50, 70, 100]
                    Btn { required property var modelData
                          objectName: "deck-bright-" + modelData; text: modelData + " %"; height: 32
                          kind: d.set.brightness === modelData ? "acc" : ""
                          onClicked: d.set.brightness = modelData } } }
            Toggle { objectName: "toggle-deck-greet"; on: d.set.greet; text: qsTr("Greet when connected"); onToggled: d.set.greet = !d.set.greet }
            // how loud the arena is, on a row that nothing else uses (#406)
            Row { spacing: 8
                visible: d.dev.meterRows.length > 0
                Txt { text: qsTr("Level meter"); anchors.verticalCenter: parent.verticalCenter; width: 110 }
                Btn { objectName: "deck-meter-0"; text: qsTr("Off"); height: 32; kind: d.set.meter === 0 ? "acc" : ""; onClicked: d.set.meter = 0 }
                Repeater {
                    model: d.dev.meterRows.length
                    Btn { required property int index
                          readonly property var r: d.dev.meterRows[index] || ({ row: 0, free: false })
                          objectName: "deck-meter-" + r.row; text: qsTr("Row %1").arg(r.row); height: 32
                          enabled: r.free || d.set.meter === r.row
                          kind: d.set.meter === r.row ? "acc" : ""
                          onClicked: d.set.meter = r.row } } }
            Txt { objectName: "deck-meter-note"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: waits ? OvcpLook.yellow : Rink.mute
                  readonly property bool waits: d.set.meter > 0 && d.dev.meterRows.some(r => r.row === d.set.meter && !r.free)
                  visible: d.dev.meterRows.length > 0
                  text: waits ? qsTr("Row %1 has keys in use. The meter comes back when they are taken away.").arg(d.set.meter)
                              : qsTr("A row of keys that nothing uses can show how loud the arena is, from green to red.") }
        }
    }
    Panel {
        width: parent.width; height: keys.height + 60
        title: qsTr("What each key does")
        DeckEditor { id: keys; y: 4; width: parent.width; dev: d.dev }
    }
}
