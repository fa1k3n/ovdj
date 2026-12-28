import QtQuick
import Ovdj.Core

// A short tone on one output at a time (#401), only at a press.
CheckDialog {
    id: box
    named: "check-sound"
    property bool ears: false
    onVisibleChanged: ears = false
    readonly property var shown: ears ? GameCheck.headphones : GameCheck.arena
    title: qsTr("Test sound")
    says: ears ? qsTr("A short tone in the headphones. The arena does not hear it.") : qsTr("A short tone, one loudspeaker at a time. Everybody in the arena hears it.")
    under: qsTr("Not while music plays: stop it first.")
    head: Row {
        visible: GameCheck.headphones.length > 0
        Repeater {
            model: [qsTr("In the arena"), qsTr("In my headphones")]
            Rectangle {
                required property string modelData
                required property int index
                readonly property bool on: box.ears === (index === 1)
                property string text: modelData
                objectName: index ? "check-sound-ears" : "check-sound-arena"
                width: lab.implicitWidth + 28; height: 36; radius: 9; color: on ? OvcpLook.acc : OvcpLook.panel2; border.width: 1; border.color: OvcpLook.line
                Txt { id: lab; anchors.centerIn: parent; px: 14; font.weight: Font.DemiBold; text: parent.modelData; color: parent.on ? OvcpLook.onacc : Rink.mute }
                Hit { onClicked: box.ears = parent.index === 1 }
            }
        }
    }
    Txt { visible: !box.shown.length; objectName: "check-sound-none"; px: 14; color: Rink.mute; text: qsTr("No outputs are known.") }
    Repeater {
        model: box.shown
        Rectangle {
            id: one
            required property var modelData
            required property int index
            readonly property bool sounds: GameCheck.testing === modelData.key
            width: box.inner; height: 58; radius: 10; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
            CheckMark { id: mark; x: 14; anchors.verticalCenter: parent.verticalCenter; size: 21; is: one.modelData.is }
            Column {
                anchors.left: mark.right; anchors.leftMargin: 14; anchors.right: key.left; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter
                Row { width: parent.width; spacing: 8
                    Txt { id: name; objectName: "check-output-" + one.index; width: Math.min(implicitWidth, parent.width - bus.implicitWidth - 8); px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: one.modelData.name }
                    Txt { id: bus; px: 14; color: Rink.mute; text: one.modelData.bus; anchors.baseline: name.baseline } }
                Txt { objectName: "check-output-says-" + one.index; width: parent.width; px: 13; text: one.modelData.says }
            }
            Btn { id: key; objectName: "check-output-test-" + one.index; anchors.right: parent.right; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter; height: 34; size: 13
                  enabled: one.modelData.can; kind: one.sounds ? "acc" : ""; mark: one.sounds ? "horn" : ""; icon: one.sounds ? "" : "play"
                  text: one.sounds ? qsTr("Playing …") : qsTr("Test"); onClicked: GameCheck.test(one.modelData.key) }
        }
    }
}
