import QtQuick
import Ovdj.Core

// What a banner says when OV DJ Engine does not answer (#1021): which one, what to look at, and the others that do, each used for now in one
// press. And when the one it had answers again while another is used and has been heard: whether to go back. On the pages and in In-game.
Item {
    id: away
    property string named               // for the tests: the page and In-game have one each
    property bool paper: false         // on In-game's paper banner
    readonly property bool again: !Engines.unreached && Engines.homeAnswers
    readonly property bool on: Engines.unreached || again
    readonly property color ink: paper ? "#2e2717" : Rink.strong
    readonly property var choices: again ? [{ is: "home", text: qsTr("Go back to it") }, { is: "stay", text: qsTr("Stay here") }]
        : Engines.seen.map(e => ({ is: e.address, text: !e.here ? qsTr("Use %1").arg(e.name) : e.name === "127.0.0.1" ? qsTr("Use the one on this computer") : qsTr("Use the one on this computer, %1").arg(e.name) }))
    implicitHeight: col.height
    Column {
        id: col
        width: parent.width; spacing: 4
        Text { objectName: away.named + "-head"; width: parent.width; wrapMode: Text.Wrap; textFormat: Text.PlainText; horizontalAlignment: Text.AlignHCenter
               text: (away.again ? qsTr("%1 at %2 answers again.") : qsTr("%1 at %2 does not answer.")).arg(Names.engine).arg(away.again ? Engines.home : Engines.at)
               color: away.ink; font.family: OvcpLook.font; font.pixelSize: 16; font.weight: Font.Bold }
        Text { objectName: away.named + "-check"; visible: !away.again; width: parent.width; wrapMode: Text.Wrap; horizontalAlignment: Text.AlignHCenter
               text: Engines.here ? qsTr("Is it started on this computer? It is tried all the time.") : qsTr("Is its computer on, and is this one on the same network? It is tried all the time.")
               color: away.ink; font.family: OvcpLook.font; font.pixelSize: 14 }
        Item { visible: row.visible; width: 1; height: 4 }
        Flow {
            id: row
            visible: away.choices.length > 0
            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.min(parent.width, all.reduce((w, b) => w + b.width + spacing, 0))
            readonly property var all: { const out = []; for (let i = 0; i < each.count; ++i) if (each.itemAt(i)) out.push(each.itemAt(i)); return out }
            spacing: 12
            Repeater {
                id: each
                model: away.choices
                Rectangle {
                    id: b
                    required property var modelData
                    required property int index
                    readonly property string text: modelData.text
                    objectName: away.named + "-use-" + index
                    function press() { modelData.is === "home" ? Engines.goHome() : modelData.is === "stay" ? Engines.stay() : Engines.use(modelData.is) }
                    width: word.implicitWidth + 32; height: 40; radius: 8
                    color: "transparent"; border.width: 1.5; border.color: away.ink
                    activeFocusOnTab: true
                    Keys.onReturnPressed: press()
                    Keys.onSpacePressed: e => { press(); e.accepted = true }
                    Text { id: word; anchors.centerIn: parent; text: b.text; textFormat: Text.PlainText; color: away.ink; font.family: OvcpLook.font; font.pixelSize: 15; font.weight: Font.Bold }
                    Rectangle { anchors.fill: parent; anchors.margins: -3; radius: 11; color: "transparent"; border.color: away.ink; border.width: 2; visible: b.activeFocus }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: b.press() }
                }
            }
        }
    }
}
