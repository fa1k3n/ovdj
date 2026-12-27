import QtQuick
import Ovdj.Core

// The notice of an update for a portable kit (#490), once for each version. It waits: nothing is done until somebody answers.
Rectangle {
    id: n
    objectName: "engine-update-note"
    readonly property var is: KitUpdate.notice
    readonly property bool said: !!is.title
    width: 392; height: col.height + 28
    radius: 12
    color: Rink.panel
    border.width: 1; border.color: Rink.line
    Rectangle { z: -1; anchors.fill: parent; anchors.margins: -5; radius: 17; color: Qt.alpha("#000000", OvcpLook.light ? .12 : .35) }
    Column {
        id: col
        x: 16; y: 14; width: parent.width - 32
        Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: n.is.title || "" }
        Txt { objectName: "engine-update-note-text"; topPadding: 3; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.mute; text: n.is.text || "" }
        Row { topPadding: 12; spacing: 8
            Btn { objectName: "engine-update-note-install"; height: 32; kind: "acc"; text: qsTr("Install"); onClicked: KitUpdate.answer(true) }
            Btn { objectName: "engine-update-note-later"; height: 32; text: qsTr("Later"); onClicked: KitUpdate.answer(false) } }
    }
}
