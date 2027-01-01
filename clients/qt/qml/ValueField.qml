import QtQuick
import Ovdj.Core

// A value with its name over it, that is typed: Return or a click elsewhere takes it, Esc leaves it as it was; the arrow
// keys up and down move it a step, ten with Shift.
Column {
    id: f
    property string name
    property alias label: head.text
    property alias value: box.value
    property alias whose: box.whose // the song or the automation it belongs to
    property int wide: 72
    signal typed(string text, string whose)
    signal stepped(int by)
    signal done() // the keys go back to the page
    spacing: 1
    Txt { id: head; px: 11; color: Rink.mute }
    TypedField {
        id: box
        objectName: f.name
        all: true
        width: f.wide; implicitHeight: 28; leftPadding: 7; rightPadding: 4; topPadding: 0; bottomPadding: 0
        font.pixelSize: 15; font.weight: Font.Bold; font.features: { "tnum": 1 }
        verticalAlignment: TextInput.AlignVCenter
        onTyped: (text, whose) => f.typed(text, whose)
        onDone: f.done()
        Keys.onPressed: e => {
            if (e.key !== Qt.Key_Up && e.key !== Qt.Key_Down) return
            e.accepted = true
            mine = false; text = value
            f.stepped((e.key === Qt.Key_Up ? 1 : -1) * (e.modifiers & Qt.ShiftModifier ? 10 : 1))
        }
    }
}
