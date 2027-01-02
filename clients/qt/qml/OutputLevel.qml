import QtQuick
import Ovdj.Core

// Setup › Sound, first, and only with a box (#736; design/ux/736-output-level.png): how loud its sound card is, after what it is plugged into.
Panel {
    id: p
    objectName: "output-level-panel"
    property string louder: "" // the line level that is asked about: with earbuds perhaps in somebody's ears, or while music plays (#912)
    property string from: "" // what was on when it was asked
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
        function onChanged() { if (KitLevel.level !== p.from) p.louder = "" } // somebody else changed it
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
                      text: qsTr("What Engine is plugged into.") + " " + p.of(KitLevel.level)[2] }
            }
            Chooser {
                id: pick
                objectName: "output-level"
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                width: 270; enabled: !KitLevel.busy
                options: p.levels
                at: KitLevel.level // until the answer is yes
                onChosen: value => {
                    // Mic is as low as Headphones: only a line is a step up
                    const place = l => p.levels.findIndex(x => x[0] === l), up = value.startsWith("line") && place(value) > place(KitLevel.level)
                    p.from = KitLevel.level
                    p.louder = up && (p.from === "headphones" || OvcpViews.playing) ? value : ""
                    settle()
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
                Txt { objectName: "output-level-ask"; width: parent.width; px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: KitLevel.level === "headphones" ? qsTr("Louder: take the earbuds off first") : qsTr("Music plays, and this is louder") }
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
