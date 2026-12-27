import QtQuick
import QtQuick.Dialogs
import Ovdj.Core

// Setup › Server, only with a portable kit (#490): what its update is doing, and what can be done with it. KitUpdate has the words.
Panel {
    id: p
    objectName: "engine-update"
    readonly property var r: KitUpdate.row
    visible: KitUpdate.shown
    height: Math.max(52, words.height) + 58
    title: Names.product + " Engine"
    accent: Rink.acc
    Column {
        id: words
        anchors.left: parent.left; anchors.right: buttons.left; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter
        spacing: 2
        Txt { objectName: "engine-update-title"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 16; font.weight: Font.DemiBold
              color: p.r.tone === "ok" ? Rink.ok : p.r.tone === "warn" ? Rink.warn : Rink.strong; text: p.r.title }
        Txt { objectName: "engine-update-text"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.mute; text: p.r.text }
        Item { visible: p.r.done >= 0; width: parent.width; height: 13
            Rectangle { objectName: "engine-update-bar"; property real done: p.r.done; y: 7; width: parent.width; height: 6; radius: 3; color: Rink.panel2
                        Rectangle { height: 6; radius: 3; color: Rink.acc; width: parent.width * Math.max(0, Math.min(1, parent.done)) } } }
    }
    Row {
        id: buttons
        anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
        spacing: 14
        Repeater {
            // by number: the bar moves many times a second, and a button must not be made anew under a press
            model: p.r.buttons.length
            Btn { required property int index
                  readonly property var b: p.r.buttons[index] || ({ is: "", text: "" })
                  objectName: "engine-update-" + b.is; height: 32; text: b.text; kind: b.main ? "acc" : ""
                  onClicked: b.is === "file" ? files.open() : KitUpdate.press(b.is) }
        }
    }
    FileDialog { id: files; title: qsTr("An update for OV DJ Engine"); nameFilters: [qsTr("Updates (*.ovdj-update)")]; onAccepted: KitUpdate.send(selectedFile) }
}
