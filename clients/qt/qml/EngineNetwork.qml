import QtQuick
import Ovdj.Core

// Setup › Server, only with a portable kit (#655): which network it is on, and where it is reached. KitUpdate has the words.
Panel {
    id: p
    objectName: "engine-network"
    readonly property var n: KitUpdate.network
    visible: !!n.title
    height: words.height + 60
    title: qsTr("Network")
    accent: Rink.acc
    Column {
        id: words
        width: parent.width; spacing: 2
        Txt { objectName: "engine-network-title"; width: parent.width; px: 16; font.weight: Font.DemiBold; color: p.n.tone === "warn" ? Rink.warn : Rink.ok; text: p.n.title || "" }
        Txt { objectName: "engine-network-text"; visible: text !== ""; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.mute; text: p.n.text || "" }
        Txt { objectName: "engine-network-wrong"; visible: text !== ""; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.warn; text: p.n.wrong || "" }
    }
}
