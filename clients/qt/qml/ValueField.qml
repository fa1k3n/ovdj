import QtQuick
import Puckspin.Core

// A value with its name over it, that is typed: Return or a click elsewhere takes it, Esc leaves it as it was; the arrow
// keys up and down move it a step, ten with Shift.
Column {
    id: f
    property string name
    property alias label: head.text
    property string value
    property int wide: 72
    signal typed(string text)
    signal stepped(int by)
    signal done() // the keys go back to the page
    spacing: 1
    Txt { id: head; px: 11; color: Rink.mute }
    Field {
        id: box
        objectName: f.name
        property bool mine: false // written in, and not taken yet
        width: f.wide; implicitHeight: 28; leftPadding: 7; rightPadding: 4; topPadding: 0; bottomPadding: 0
        font.pixelSize: 15; font.weight: Font.Bold; font.features: { "tnum": 1 }
        verticalAlignment: TextInput.AlignVCenter
        Binding on text { when: !box.activeFocus; value: f.value; restoreMode: Binding.RestoreNone }
        onActiveFocusChanged: if (!activeFocus) take(); else if (!mine) { text = f.value; selectAll() }
        function take() { const t = text.trim(); if (mine && t !== f.value) f.typed(t); mine = false }
        onTextChanged: mine = text !== f.value
        onAccepted: { take(); f.done() }
        Keys.onEscapePressed: { text = f.value; f.done() }
        Keys.onPressed: e => {
            if (e.key !== Qt.Key_Up && e.key !== Qt.Key_Down) return
            e.accepted = true
            text = f.value
            f.stepped((e.key === Qt.Key_Up ? 1 : -1) * (e.modifiers & Qt.ShiftModifier ? 10 : 1))
        }
        Connections { target: f; function onValueChanged() { if (box.activeFocus && !box.mine) { box.text = f.value; box.selectAll() } } }
    }
}
