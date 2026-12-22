import QtQuick
import Puckspin.Core

// The deck editor (#88): every Stream Deck size has a layout of its own. Click a key, then what it does; drag a key
// onto another to trade places. "Shortcut" keys take the shortcuts in their order, "Sound-effect shortcut" keys the shortcuts that did
// not fit and then the sound-effect pads. The deck plugged in is shown first.
Column {
    id: e
    spacing: 10
    property string model: StreamDeck.model || "xl"
    property int picked: -1
    readonly property var m: StreamDeck.models.find(x => x.id === e.model) || StreamDeck.models[0]
    // read again when the settings change
    readonly property var keys: (StreamDeck.model, AppSettings.deck, rev, StreamDeck.layout(e.model))
    property int rev: 0
    readonly property int side: Math.min(64, Math.floor((width - (m.cols - 1) * 6) / m.cols))
    Connections { target: StreamDeck; function onChanged() { e.rev++ } }
    onModelChanged: picked = -1

    function name(fn) { const f = StreamDeck.functions.find(x => x.fn === fn); return f ? f.name : fn }

    Row { spacing: 8
        Txt { text: qsTr("Keys of"); anchors.verticalCenter: parent.verticalCenter; width: 110 }
        Repeater {
            model: StreamDeck.models
            Btn { required property var modelData
                  objectName: "deck-model-" + modelData.id; height: 32
                  text: modelData.short + (StreamDeck.model === modelData.id ? " ●" : "")
                  kind: e.model === modelData.id ? "acc" : ""
                  onClicked: e.model = modelData.id } } }

    Item {
        id: grid
        objectName: "deck-grid"
        width: e.m.cols * (e.side + 6) - 6; height: e.m.rows * (e.side + 6) - 6
        Repeater {
            model: e.keys
            Rectangle {
                id: key
                required property int index
                required property string modelData
                objectName: "deck-edit-" + index
                property bool lifted: false
                function home() {
                    x = Qt.binding(() => (index % e.m.cols) * (e.side + 6))
                    y = Qt.binding(() => Math.floor(index / e.m.cols) * (e.side + 6))
                }
                Component.onCompleted: home()
                z: lifted ? 2 : 1
                width: e.side; height: e.side; radius: 8
                color: modelData === "" ? Rink.bg : modelData === "pad" || modelData === "sfx" ? Rink.panel2 : Rink.line
                border.width: e.picked === index ? 3 : 1
                border.color: e.picked === index ? Rink.acc : Rink.line
                opacity: lifted ? 0.85 : 1
                Txt { anchors.fill: parent; anchors.margins: 4; text: modelData === "" ? "" : e.name(modelData)
                      wrapMode: Text.WordWrap; elide: Text.ElideRight; maximumLineCount: 3
                      horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; px: 11
                      font.weight: Font.DemiBold; color: modelData === "pad" || modelData === "sfx" ? Rink.mute : Rink.strong }
                MouseArea {
                    anchors.fill: parent
                    // the page scrolls: the drag is the key's
                    preventStealing: true
                    cursorShape: key.lifted ? Qt.ClosedHandCursor : Qt.PointingHandCursor
                    drag.target: key; drag.threshold: 6
                    onPressed: key.lifted = false
                    drag.onActiveChanged: if (drag.active) key.lifted = true
                    onReleased: {
                        if (!key.lifted) { e.picked = e.picked === key.index ? -1 : key.index; return }
                        const c = Math.floor((key.x + e.side / 2) / (e.side + 6)), r = Math.floor((key.y + e.side / 2) / (e.side + 6))
                        key.lifted = false
                        key.home()
                        if (c >= 0 && r >= 0 && c < e.m.cols && r < e.m.rows) {
                            const to = r * e.m.cols + c, from = key.index
                            // before the keys are made again
                            e.picked = to
                            StreamDeck.swapKeys(e.model, from, to)
                        }
                    }
                }
            }
        }
    }

    Txt { objectName: "deck-edit-hint"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
          text: e.picked < 0 ? qsTr("Click a key to choose what it does, or drag it onto another to trade places.")
                             : qsTr("Key %1 does: %2. Choose:").arg(e.picked + 1).arg(e.name(e.keys[e.picked])) }
    Flow {
        width: parent.width; spacing: 6
        visible: e.picked >= 0
        Repeater {
            model: StreamDeck.functions
            Btn { required property var modelData
                  objectName: "deck-fn-" + (modelData.fn || "none"); height: 30; size: 12; text: modelData.name
                  kind: e.picked >= 0 && e.keys[e.picked] === modelData.fn ? "acc" : ""
                  onClicked: StreamDeck.setKey(e.model, e.picked, modelData.fn) } } }
    Btn { objectName: "deck-reset"; height: 32; text: qsTr("Standard layout"); onClicked: { StreamDeck.resetLayout(e.model); e.picked = -1 } }
}
