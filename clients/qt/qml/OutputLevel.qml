import QtQuick
import Ovdj.Core

// Setup › Sound, first, and only with a box (#736; design/ux/736-output-level.png): how loud its sound card is, after what it is plugged into.
Panel {
    id: p
    objectName: "output-level-panel"
    property string louder: "" // the line level that is asked about, with earbuds perhaps in somebody's ears
    readonly property string at: louder || KitLevel.level
    readonly property var levels: [
        ["headphones", qsTr("Headphones"), qsTr("Low, for earbuds and headphones in Engine itself.")],
        ["mic", qsTr("Mic (−40)"), qsTr("For a mixer with microphone inputs only. Turn its phantom power (48 V) off, or use a DI.")],
        ["line-10", qsTr("Line (−10)"), qsTr("For most small mixers and amplifiers.")],
        ["line+4", qsTr("Line (+4)"), qsTr("For a professional mixer. The loudest there is.")]]
    function of(level) { return levels.find(l => l[0] === level) || ["", "", ""] }
    height: all.height + 32
    pad: 20
    Connections {
        target: KitLevel
        function onFailed() { p.louder = ""; pick.settle() }
        function onChanged() { if (KitLevel.level !== "headphones") p.louder = "" } // somebody else changed it
    }
    Column {
        id: all
        y: -4
        width: parent.width; spacing: 14
        Item {
            width: parent.width; height: Math.max(said.height, pick.height)
            Column {
                id: said
                anchors.left: parent.left; anchors.right: pick.left; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
                spacing: 1
                Txt { width: parent.width; px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: qsTr("Output level") }
                Txt { objectName: "output-level-says"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.mute
                      text: qsTr("What Engine is plugged into.") + " " + p.of(p.at)[2] }
            }
            Chooser {
                id: pick
                objectName: "output-level"
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                width: 270; enabled: !KitLevel.busy
                options: p.levels
                at: p.at
                onChosen: value => {
                    p.louder = KitLevel.level === "headphones" && value.startsWith("line") ? value : ""
                    if (!p.louder) KitLevel.set(value)
                }
            }
        }
        Item {
            visible: p.louder !== ""
            width: parent.width; height: Math.max(ask.height, yes.height)
            Column {
                id: ask
                anchors.left: parent.left; anchors.right: buttons.left; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
                spacing: 1
                Txt { objectName: "output-level-ask"; width: parent.width; px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: qsTr("Louder: take the earbuds off first") }
                Txt { width: parent.width; px: 14; color: Rink.mute; text: qsTr("From %1 to %2.").arg(p.of(KitLevel.level)[1]).arg(p.of(p.louder)[1]) }
            }
            Row {
                id: buttons
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: 12
                Btn { objectName: "output-level-no"; text: qsTr("Cancel"); onClicked: p.louder = "" }
                Btn { id: yes; objectName: "output-level-yes"; kind: "acc"; text: qsTr("Change to %1").arg(p.of(p.louder)[1]); onClicked: { const to = p.louder; p.louder = ""; KitLevel.set(to) } }
            }
        }
    }
}
