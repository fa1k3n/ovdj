import QtQuick
import QtQuick.Controls.Basic
import Puckspin.Core

// The deck editor (#88, #139): one grid of keys, as many columns and rows as the deck plugged in until others are chosen;
// a deck shows the grid's upper left part. Click a key, then what it does; drag a key onto another to trade places.
// "Shortcut" keys take the shortcuts in their order, "Sound-effect shortcut" keys the shortcuts that did not fit and
// then the sound-effect pads; "Commands" sends RCP lines of one's own.
Column {
    id: e
    spacing: 10
    property int picked: -1
    readonly property var keys: StreamDeck.keys
    readonly property int cols: StreamDeck.cols
    readonly property int rows: StreamDeck.rows
    readonly property var deck: StreamDeck.plugged
    readonly property var key: keys[picked] || ({fn: "", name: "", icon: "", commands: ""})
    readonly property int side: Math.min(64, Math.floor((width - (cols - 1) * 6) / cols))
    /// Is the key on the deck plugged in? With none plugged in, all are.
    function onDeck(i) { return !deck.cols || (i % cols < deck.cols && Math.floor(i / cols) < deck.rows) }
    readonly property bool all: { for (let i = 0; i < keys.length; i++) if (!onDeck(i)) return false; return true }
    onColsChanged: picked = -1
    onRowsChanged: picked = -1
    onPickedChanged: own.fill()

    function name(fn) { const f = StreamDeck.functions.find(x => x.fn === fn); return f ? f.name : fn }
    function says(k) { return k.fn === "" ? "" : k.fn === "commands" && k.name ? k.name : name(k.fn) }

    component Count: Row {
        id: n
        property string label
        property string named
        property int value
        property int most
        signal to(int value)
        spacing: 6
        Txt { text: n.label; anchors.verticalCenter: parent.verticalCenter }
        Btn { objectName: n.named + "-less"; height: 32; text: "−"; enabled: n.value > 1; onClicked: n.to(n.value - 1) }
        Txt { objectName: n.named; width: 18; horizontalAlignment: Text.AlignHCenter; anchors.verticalCenter: parent.verticalCenter; text: n.value; num: true; px: 15; font.weight: Font.Bold; color: Rink.strong }
        Btn { objectName: n.named + "-more"; height: 32; text: "+"; enabled: n.value < n.most; onClicked: n.to(n.value + 1) }
    }
    Flow {
        width: parent.width; spacing: 18
        Count { label: qsTr("Columns"); named: "deck-cols"; value: e.cols; most: 8; onTo: (v) => StreamDeck.setSize(v, e.rows) }
        Count { label: qsTr("Rows"); named: "deck-rows"; value: e.rows; most: 4; onTo: (v) => StreamDeck.setSize(e.cols, v) }
        Btn { objectName: "deck-size-auto"; height: 32; text: qsTr("As the deck"); kind: StreamDeck.sized ? "" : "acc"; onClicked: StreamDeck.setSize(0, 0) }
    }
    Txt { objectName: "deck-part"; visible: !e.all; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.warn
          text: e.deck.cols ? qsTr("Your deck has %1 × %2 keys: it shows the ones that are not dimmed.").arg(e.deck.cols).arg(e.deck.rows) : "" }

    Item {
        id: grid
        objectName: "deck-grid"
        width: e.cols * (e.side + 6) - 6; height: e.rows * (e.side + 6) - 6
        Repeater {
            model: e.keys
            Rectangle {
                id: key
                required property int index
                required property var modelData
                readonly property bool taken: modelData.fn === "pad" || modelData.fn === "sfx"
                property string text: e.says(modelData)
                objectName: "deck-edit-" + index
                property bool lifted: false
                function home() {
                    x = Qt.binding(() => (index % e.cols) * (e.side + 6))
                    y = Qt.binding(() => Math.floor(index / e.cols) * (e.side + 6))
                }
                Component.onCompleted: home()
                z: lifted ? 2 : 1
                width: e.side; height: e.side; radius: 8
                color: modelData.fn === "" ? Rink.bg : taken ? Rink.panel2 : Rink.line
                border.width: e.picked === index ? 3 : 1
                border.color: e.picked === index ? Rink.acc : Rink.line
                opacity: lifted ? 0.85 : e.onDeck(index) ? 1 : 0.4
                RcpIcon { id: pic; visible: key.modelData.fn === "commands" && key.modelData.icon !== ""; name: key.modelData.icon || "music"; size: 22; color: Rink.strong
                          anchors.horizontalCenter: parent.horizontalCenter; y: 7 }
                Txt { anchors.fill: parent; anchors.margins: 4; anchors.topMargin: pic.visible ? 30 : 4; text: key.text
                      wrapMode: Text.WordWrap; elide: Text.ElideRight; maximumLineCount: pic.visible ? 2 : 3
                      horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; px: 11
                      font.weight: Font.DemiBold; color: key.taken ? Rink.mute : Rink.strong }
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
                        if (c >= 0 && r >= 0 && c < e.cols && r < e.rows) {
                            const to = r * e.cols + c, from = key.index
                            // the editor goes with the key; none while they trade, so that nothing is written to the wrong one
                            e.picked = -1
                            const ed = e
                            StreamDeck.swapKeys(from, to)
                            ed.picked = to
                        }
                    }
                }
            }
        }
    }

    Txt { objectName: "deck-edit-hint"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
          text: e.picked < 0 ? qsTr("Click a key to choose what it does, or drag it onto another to trade places.")
                             : qsTr("Key %1 does: %2. Choose:").arg(e.picked + 1).arg(e.name(e.key.fn)) }
    Flow {
        width: parent.width; spacing: 6
        visible: e.picked >= 0
        Repeater {
            model: StreamDeck.functions
            Btn { required property var modelData
                  objectName: "deck-fn-" + (modelData.fn || "none"); height: 30; size: 12; text: modelData.name
                  kind: e.picked >= 0 && e.key.fn === modelData.fn ? "acc" : ""
                  onClicked: { StreamDeck.setKey(e.picked, modelData.fn); own.fill() } } } }

    // a shortcut's key: what its press starts, the lane's own setting (#220)
    Rectangle {
        id: starts
        readonly property string lane: (RcpViews.lanes, StreamDeck.keys, e.picked >= 0 && e.key.fn === "pad" ? StreamDeck.laneOn(e.picked) : "")
        readonly property var of: RcpViews.lanes.find(l => l.addr === lane) || null
        objectName: "deck-starts"
        visible: !!of && !of.pad
        width: parent.width; height: startsCol.height + 24; radius: Rink.radius; color: Rink.panel2
        Column {
            id: startsCol
            x: 12; y: 12; width: parent.width - 24; spacing: 8
            Txt { objectName: "deck-starts-name"; text: starts.of ? starts.of.name : ""; px: 15; font.weight: Font.DemiBold; color: Rink.strong }
            HandOverSetup { width: parent.width; addr: starts.lane; named: "deck" }
            Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                  text: qsTr("The same as in Game type: it goes for every screen, and is saved with the game type.") }
        }
    }

    // a key of one's own: its name, its icon and the RCP lines it sends; kept as they are written
    Rectangle {
        id: own
        objectName: "deck-own"
        visible: e.picked >= 0 && e.key.fn === "commands"
        width: parent.width; height: form.height + 24; radius: Rink.radius; color: Rink.panel2
        property bool filling: false
        property string icon: ""
        function fill() {
            // from where it is kept: the bindings here may still be the last key's
            const k = StreamDeck.keys[e.picked] || { name: "", icon: "", commands: "" }
            filling = true
            ownName.text = k.name; own.icon = k.icon; lines.text = k.commands
            filling = false
        }
        function keep() { if (!filling && visible) StreamDeck.setCommands(e.picked, ownName.text, own.icon, lines.text) }
        Column {
            id: form
            x: 12; y: 12; width: parent.width - 24; spacing: 8
            Field { id: ownName; objectName: "deck-own-name"; width: Math.min(300, parent.width); maximumLength: 40; placeholderText: qsTr("The name on the key"); onTextChanged: own.keep() }
            Flow {
                width: parent.width; spacing: 6
                Repeater {
                    model: ["", "net", "puck", "whistle", "bolt", "burst", "flag", "clock", "pause", "loop", "music", "crowd", "mic", "horn", "drum", "bell", "trophy", "swap", "star"]
                    Rectangle {
                        required property string modelData
                        readonly property bool on: own.icon === modelData
                        objectName: "deck-own-icon-" + (modelData || "none")
                        width: 34; height: 34; radius: 7; color: on ? Rink.mix(Rink.acc, Rink.panel, .35) : Rink.panel; border.width: on ? 1 : 0; border.color: Rink.acc
                        RcpIcon { visible: parent.modelData !== ""; anchors.centerIn: parent; name: parent.modelData || "music"; size: 20; color: parent.on ? Rink.strong : Rink.ink }
                        Txt { visible: parent.modelData === ""; anchors.centerIn: parent; text: "–"; color: parent.on ? Rink.strong : Rink.ink }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { own.icon = parent.modelData; own.keep() } }
                    }
                }
            }
            TextArea {
                id: lines
                objectName: "deck-own-commands"
                width: parent.width; height: Math.max(84, implicitHeight)
                font.family: Rink.mono; font.pixelSize: 14; color: Rink.strong; selectByMouse: true
                placeholderText: "PLAY 2-20 sfx/horn ALONGSIDE\nPLAY 1-60"; placeholderTextColor: Rink.mute
                textFormat: TextEdit.PlainText; wrapMode: TextEdit.Wrap
                KeyNavigation.priority: KeyNavigation.BeforeItem
                KeyNavigation.tab: reset; KeyNavigation.backtab: ownName
                onTextChanged: own.keep()
                background: Rectangle { color: Rink.panel; radius: Rink.radius; border.width: lines.activeFocus ? 2 : 1; border.color: lines.activeFocus ? Rink.acc : Rink.line }
            }
            Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                  text: qsTr("One RCP command on each line. A press sends them all, from the top. If the server refuses one, the key shows its error for a moment; the answers are in the RCP terminal (Ctrl+Shift+T).") }
        }
    }
    Btn { id: reset; objectName: "deck-reset"; height: 32; text: qsTr("Standard layout"); onClicked: { e.picked = -1; StreamDeck.resetLayout() } }
}
