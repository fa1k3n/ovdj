import QtQuick
import Ovdj.Core

// The password that another computer with OV DJ Desktop pairs with, instead of a PIN (#763): only where Engine is a box.
Panel {
    id: p
    objectName: "password-panel"
    visible: Paired.lends
    height: col.height + 60
    title: qsTr("Engine password")
    accent: Rink.blue
    property bool edits: false
    property bool sure: false // Remove was pressed once
    onVisibleChanged: { edits = false; sure = false }
    Timer { interval: 4000; running: p.sure; onTriggered: p.sure = false }
    Connections { target: Paired; enabled: p.edits; function onPasswordKept() { p.edits = false } }
    function begin() { Paired.clearWrong(); pass.text = ""; pass.shown = true; edits = true; pass.forceActiveFocus() }
    Column {
        id: col
        width: parent.width; spacing: 10
        Txt { objectName: "password-state"; width: parent.width; px: 14; color: Rink.ink; wrapMode: Text.WordWrap; elide: Text.ElideNone
              text: Paired.hasPassword ? qsTr("Set. It is the first Admin's: a computer with %1 logs in with it, without a name. When it is changed, the others that came by it are logged out.").arg(Names.desktop)
                                       : qsTr("None. With one, your other computers with %1 pair without a PIN, and stay paired.").arg(Names.desktop) }
        Row { visible: !p.edits; spacing: 8
            Btn { objectName: "password-change"; height: 32; text: Paired.hasPassword ? qsTr("Change…") : qsTr("Choose one…"); onClicked: p.begin() }
            Btn { objectName: "password-remove"; visible: Paired.hasPassword; height: 32; kind: p.sure ? "red" : ""; text: p.sure ? qsTr("Click again: remove") : qsTr("Remove")
                  onClicked: { if (!p.sure) { p.sure = true; return } p.sure = false; Paired.removePassword() } } }
        Row { visible: p.edits; spacing: 8
            PassField { id: pass; objectName: "password-new"; width: 300; maximumLength: 128; placeholderText: qsTr("At least 8 characters"); onTextChanged: Paired.clearWrong(); onAccepted: Paired.setPassword(text)
                        Keys.onEscapePressed: p.edits = false }
            Btn { objectName: "password-save"; height: pass.height; kind: "acc"; enabled: !Paired.busy; text: qsTr("Save"); onClicked: Paired.setPassword(pass.text) }
            Btn { objectName: "password-cancel"; height: pass.height; text: qsTr("Cancel"); onClicked: p.edits = false } }
        Txt { objectName: "password-wrong"; visible: p.edits && text !== ""; width: parent.width; px: 14; font.weight: Font.DemiBold; color: Rink.warn; wrapMode: Text.WordWrap; elide: Text.ElideNone; text: Paired.wrong }
    }
}
