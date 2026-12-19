import QtQuick
import RinkDJ.Core

// The Stream Deck XL's 32 keys, as the engine lays them out (SD-08): press them here as on the deck, also with no deck
// plugged in. New game acts only when held for two seconds (SD-06). The deck's own skin and brightness (SD-07).
Item {
    id: v
    objectName: "view-deck"
    readonly property var keys: Engine.deckKeys
    readonly property real gap: 10
    readonly property real key: Math.min(96, (width - 40 - 7 * gap) / 8)

    Column {
        width: parent.width
        spacing: 14

        Row {
            spacing: 10
            Rectangle { width: 10; height: 10; radius: 5; color: Engine.deckConnected ? Rink.ok : Rink.mute; anchors.verticalCenter: parent.verticalCenter }
            Txt {
                objectName: "deck-status"; u: true; px: 14; font.weight: Font.DemiBold
                text: Engine.deckConnected ? qsTr("Stream Deck XL connected") : qsTr("No Stream Deck connected")
                color: Engine.deckConnected ? Rink.strong : Rink.mute
            }
        }

        // The deck: a dark slab with 8 × 4 keys.
        Rectangle {
            id: slab
            width: 8 * v.key + 7 * v.gap + 40
            height: 4 * v.key + 3 * v.gap + 40
            radius: 22
            color: "#121417"
            border.color: "#2a2d33"
            Grid {
                x: 20; y: 20
                columns: 8
                spacing: v.gap
                Repeater {
                    model: 32
                    DeckKey {
                        required property int index
                        objectName: "deck-key-" + index
                        n: index
                        face: v.keys[index] || ({})
                        width: v.key; height: v.key
                    }
                }
            }
        }

        Txt {
            width: slab.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
            text: qsTr("Click a key to press it, as on the deck. Hold New game for two seconds. The deck draws these keys in its own skin.")
        }

        Panel {
            width: slab.width; height: 128
            title: qsTr("The deck")
            accent: Rink.home
            Column {
                spacing: 12
                Row { spacing: 8
                    Txt { text: qsTr("Skin"); u: true; px: 12; color: Rink.mute; width: 90; anchors.verticalCenter: parent.verticalCenter }
                    Repeater {
                        model: [["lcars", qsTr("LCARS")], ["solarized-dark", qsTr("Solarized Dark")], ["solarized-light", qsTr("Solarized Light")]]
                        Btn { required property var modelData
                              objectName: "deck-skin-" + modelData[0]; text: modelData[1]; height: 32
                              kind: Engine.deckSkin === modelData[0] ? "acc" : ""
                              onClicked: Engine.setDeckSkin(modelData[0]) } } }
                Row { spacing: 8
                    Txt { text: qsTr("Brightness"); u: true; px: 12; color: Rink.mute; width: 90; anchors.verticalCenter: parent.verticalCenter }
                    Repeater {
                        model: [10, 40, 70, 100]
                        Btn { required property var modelData
                              objectName: "deck-bright-" + modelData; text: modelData + " %"; height: 32
                              kind: Engine.deckBrightness === modelData ? "acc" : ""
                              onClicked: Engine.setDeckBrightness(modelData) } } }
            }
        }
    }

    // One key, drawn from the engine's key face: its colour token, icon, label, big text and second line.
    component DeckKey: Rectangle {
        id: k
        property int n
        property var face
        readonly property bool blank: !face.label && !face.big && !face.icon
        readonly property color c: face.gray ? Rink.mute : Rink.tok(face.color || "acc")
        readonly property color ink: face.lit ? Rink.onAcc : face.gray ? Rink.mute : Rink.strong
        readonly property color sub: face.lit ? Rink.onAcc : Rink.mute
        property string label: face.label || ""
        radius: Rink.lcars ? 0 : 10
        color: blank ? Rink.bg : face.lit ? c : face.press ? Rink.panel : Rink.bg
        scale: ma.pressed && face.press ? 0.95 : 1
        Rectangle {   // the colour band, or under a key that only shows something, a rule
            visible: !k.blank && !k.face.lit
            x: k.face.press ? (Rink.lcars ? 0 : k.width * 0.16) : k.width * 0.15
            y: k.face.press ? (Rink.lcars ? 0 : 6) : k.height - 8
            width: k.face.press ? (Rink.lcars ? k.width : k.width * 0.68) : k.width * 0.7
            height: k.face.press ? (Rink.lcars ? 9 : 5) : 3
            radius: Rink.lcars && k.face.press ? 0 : height / 2
            color: k.c
        }
        Rectangle {   // a key that must be held
            visible: !!k.face.hold
            anchors.fill: parent; anchors.margins: 4
            color: "transparent"; radius: k.radius
            border.color: k.c; border.width: 2
        }
        Column {
            anchors.centerIn: parent
            anchors.verticalCenterOffset: 3
            width: parent.width - 8
            spacing: 2
            Icon { visible: !!k.face.icon; name: k.face.icon || ""; size: k.height * 0.32; color: k.face.lit ? Rink.onAcc : k.c; anchors.horizontalCenter: parent.horizontalCenter }
            Txt { objectName: "deck-key-" + k.n + "-label"; width: parent.width; horizontalAlignment: Text.AlignHCenter
                  visible: text !== ""; text: k.label; u: true
                  px: k.height * (k.face.big ? 0.14 : 0.15); font.weight: k.face.press ? Font.DemiBold : Font.Normal
                  color: k.face.big && !k.face.press ? Rink.mute : k.ink
                  wrapMode: k.face.icon || k.face.big ? Text.NoWrap : Text.WordWrap; maximumLineCount: k.face.icon || k.face.big ? 1 : 3 }
            Txt { visible: !!k.face.big; objectName: "deck-key-" + k.n + "-big"; width: parent.width; horizontalAlignment: Text.AlignHCenter
                  text: k.face.big || ""; num: true; px: k.height * 0.3; font.weight: Font.DemiBold
                  color: k.face.lit || k.face.gray || k.face.press ? k.ink : k.c }
            Txt { objectName: "deck-key-" + k.n + "-sub"; width: parent.width; horizontalAlignment: Text.AlignHCenter
                  text: k.face.sub || ""; px: k.height * 0.115; color: k.sub; visible: text !== "" }
        }
        MouseArea {
            id: ma
            anchors.fill: parent
            enabled: !!k.face.press
            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
            onPressed: Engine.deckPress(k.n, true)
            onReleased: Engine.deckPress(k.n, false)
            onCanceled: Engine.deckPress(k.n, false)
        }
    }
}
