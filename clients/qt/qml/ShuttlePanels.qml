import QtQuick
import Ovdj.Core

// Setup › ShuttlePRO (#384): whether a Contour ShuttlePRO v2 is used, what its wheel and ring do, and what each button does:
// press Set, then the button.
Column {
    id: c
    /// On show: leaving the page stops waiting for a button, as Esc does (Main.qml).
    property bool open
    readonly property var rows: Shuttle.rows
    spacing: 14
    onOpenChanged: if (!open) Shuttle.learn("")

    component Hint: Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute }

    Panel {
        width: parent.width; height: useCol.height + 60
        title: qsTr("Contour ShuttlePRO v2")
        Column {
            id: useCol
            width: parent.width; spacing: 10
            Toggle { objectName: "toggle-shuttle"; on: AppSettings.shuttle; text: qsTr("Use a ShuttlePRO on this computer"); onToggled: AppSettings.shuttle = !AppSettings.shuttle }
            Txt { objectName: "shuttle-status"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13
                  color: !AppSettings.shuttle ? Rink.mute : Shuttle.plugged ? Rink.ok : Rink.warn
                  text: !AppSettings.shuttle ? qsTr("Off") : Shuttle.plugged ? qsTr("The ShuttlePRO is connected") : Shuttle.error || qsTr("No ShuttlePRO found. Check that its cable is in, and that no other program uses it.") }
            Txt { objectName: "shuttle-last"; visible: Shuttle.plugged; px: 13; color: Rink.ink; text: Shuttle.last || qsTr("Turn or press something to see that it works") }
        }
    }
    Panel {
        visible: AppSettings.shuttle
        width: parent.width; height: wheel.height + 60
        title: qsTr("The wheel and the ring")
        Column {
            id: wheel
            width: parent.width; spacing: 6
            Hint { text: qsTr("The wheel steps through the song chosen in Media or in the Set list's Timeline, a tenth of a second a step. You hear it in the headphones, never in the arena.") }
            Hint { text: qsTr("On a lane that plays for the arena, each step is a second, and the music goes there when the wheel rests.") }
            Hint { text: qsTr("The ring winds the song, faster the further you turn it. Let go, and it stops there. Over the songs in Media and in the Set list's Covers it scrolls.") }
        }
    }
    Panel {
        visible: AppSettings.shuttle
        width: parent.width; height: does.height + 60
        title: qsTr("What each button does")
        Column {
            id: does
            width: parent.width; spacing: 6
            Hint { text: qsTr("Press Set, then the button. Buttons 1 to 4 are the top row, 5 to 9 the next one, 14 and 15 are beside the wheel, 10 to 13 under it.") }
            Repeater {
                model: c.rows.length // by number: a row stays where it is
                Column {
                    id: one
                    required property int index
                    readonly property var r: c.rows[index] || ({ fn: "", group: "", name: "", button: 0 })
                    readonly property bool waits: r.fn !== "" && Shuttle.learning === r.fn
                    readonly property string named: "shuttle-" + r.fn
                    width: does.width; spacing: 6
                    Txt { visible: one.r.group !== "" && (c.rows[one.index - 1] || {}).group !== one.r.group; topPadding: 8; px: 13; font.weight: Font.DemiBold; color: Rink.mute; text: one.r.group }
                    Rectangle {
                        objectName: one.named
                        property string text: one.r.name + " · " + says.text
                        width: parent.width; height: 42; radius: Rink.radius; color: Rink.panel2
                        border.width: one.waits ? 2 : 1; border.color: one.waits ? Rink.warn : Rink.line
                        Txt { id: what; x: 12; width: Math.min(230, parent.width * .4); anchors.verticalCenter: parent.verticalCenter; px: 14; font.weight: Font.DemiBold; color: Rink.strong; text: one.r.name }
                        Txt { id: says; objectName: one.named + "-button"; anchors.left: what.right; anchors.right: set.left; anchors.margins: 10; anchors.verticalCenter: parent.verticalCenter; px: 13
                              color: one.waits ? Rink.warn : one.r.button ? Rink.ink : Rink.mute
                              text: one.waits ? qsTr("Press a button…") : one.r.button ? qsTr("Button %1").arg(one.r.button) : qsTr("Not set") }
                        Btn { id: set; objectName: one.named + "-set"; anchors.right: off.left; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; height: 30; size: 13
                              text: one.waits ? qsTr("Cancel") : one.r.button ? qsTr("Change") : qsTr("Set"); onClicked: Shuttle.learn(one.waits ? "" : one.r.fn) }
                        Btn { id: off; objectName: one.named + "-clear"; anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; height: 30; size: 13
                              text: "×"; enabled: one.r.button > 0 || one.r.fn.startsWith("pad:"); onClicked: Shuttle.clear(one.r.fn) }
                    }
                }
            }
            Txt { topPadding: 8; px: 13; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("Add a shortcut") }
            Flow {
                width: parent.width; spacing: 6
                Repeater {
                    model: Shuttle.lanes.length
                    Btn { required property int index
                          readonly property string lane: Shuttle.lanes[index] || ""
                          objectName: "shuttle-add-" + index; visible: !c.rows.some(r => r.fn === "pad:" + lane); height: 30; size: 13; text: "+ " + lane; onClicked: Shuttle.learn("pad:" + lane) }
                }
            }
            Item { width: 1; height: 4 }
            Btn { objectName: "shuttle-reset"; height: 32; size: 13; text: qsTr("The buttons as from the start"); onClicked: Shuttle.reset() }
        }
    }
}
