import QtQuick
import Ovdj.Core

// A field for a value that belongs to something chosen: a song, an automation. What is typed goes to the one it was typed for, also when
// another is chosen before Return or a click elsewhere, by whatever way: then it is handed over as the choice changes (#882, #883).
Field {
    id: box
    property string value      // as it is
    property string whose      // whose value it is
    property bool all: false   // everything is selected when the keys come to it
    property bool mine: false  // written in, and not taken yet,
    property string typedFor   // for this one
    signal typed(string text, string whose)
    signal done() // the keys go back to the page
    // not before what is typed is handed over: the page may be hidden for a moment as another is chosen
    Binding on text { when: !box.activeFocus && !box.mine; value: box.value; restoreMode: Binding.RestoreNone }
    function take() {
        const t = text.trim(), to = typedFor, was = mine
        mine = false
        if (was && (t !== value || to !== whose)) typed(t, to)
    }
    function renew() { text = value; if (all && activeFocus) selectAll() }
    onActiveFocusChanged: if (!activeFocus) take(); else if (!mine) renew()
    // what is typed is for the one chosen when it was begun
    onTextEdited: if (!mine) { typedFor = whose; mine = true }
    onWhoseChanged: { take(); renew() }
    onValueChanged: if (activeFocus && !mine) renew()
    onAccepted: { take(); done() }
    Keys.onEscapePressed: { mine = false; text = value; done() }
}
