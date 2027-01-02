import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// A user more, or another password (#925): of a user, of whoever sits here, with the old one, or Engine's.
Popup {
    id: d
    property string what // add, password, own, engine
    property string who
    property string role: "dj"
    function begin(what, who) { d.what = what; d.who = who; role = "dj"; name.text = old.text = pass.text = ""; old.shown = false; pass.shown = true; Paired.clearWrong(); open() }
    function go() {
        if (Paired.busy) return
        if (what === "add") Paired.addUser(name.text, role, pass.text)
        else if (what === "engine") Paired.setPassword(pass.text)
        else if (what === "own" && !old.text) old.forceActiveFocus()
        else Paired.setUserPassword(who, pass.text, old.text)
    }
    parent: Overlay.overlay
    anchors.centerIn: parent
    width: 420; padding: 24; modal: true; focus: true
    closePolicy: Popup.CloseOnEscape // a press beside it does not lose what is written
    onOpened: (what === "add" ? name : what === "own" ? old : pass).forceActiveFocus()
    onClosed: { old.text = pass.text = ""; Paired.clearWrong() }
    Connections { target: Paired; enabled: d.visible; function onPasswordKept() { d.close() } }
    background: Rectangle { radius: 14; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line }
    Overlay.modal: Rectangle { color: Qt.alpha(OvcpLook.bg, .7) }
    component Head: Txt { width: parent.width; px: 14; font.weight: Font.DemiBold; color: Rink.strong }
    component Says: Txt { width: parent.width; px: 14; color: Rink.ink; wrapMode: Text.WordWrap; elide: Text.ElideNone }
    contentItem: Column {
        spacing: 8
        Txt { objectName: "user-title"; width: parent.width; px: 20; font.weight: Font.Bold; color: Rink.strong
              text: d.what === "add" ? qsTr("Add a user") : d.what === "own" ? qsTr("Change my password") : qsTr("A new password for %1").arg(d.who) }
        Head { visible: d.what === "add"; text: qsTr("Name") }
        Field { id: name; objectName: "user-name"; visible: d.what === "add"; width: parent.width; maximumLength: 60; Accessible.name: qsTr("Name"); onTextChanged: Paired.clearWrong(); onAccepted: pass.forceActiveFocus() }
        Head { visible: d.what === "own"; text: qsTr("The password you have now") }
        PassField { id: old; objectName: "user-old"; visible: d.what === "own"; width: parent.width; maximumLength: 128; Accessible.name: qsTr("The password you have now"); onTextChanged: Paired.clearWrong(); onAccepted: pass.forceActiveFocus() }
        Head { text: d.what === "add" ? qsTr("Password") : qsTr("New password") }
        PassField { id: pass; objectName: "user-pass"; width: parent.width; maximumLength: 128; placeholderText: qsTr("At least 8 characters"); Accessible.name: qsTr("New password"); onTextChanged: Paired.clearWrong(); onAccepted: d.go() }
        Head { visible: d.what === "add"; text: qsTr("It may") }
        Segments { visible: d.what === "add"; named: "user-may"; on: d.role; all: Paired.roles; onChosen: is => d.role = is }
        Says { visible: d.what === "add"; text: (Paired.roles.find(r => r.is === d.role) || { says: "" }).says }
        Says { visible: d.what !== "add"; text: d.what === "own" ? qsTr("Your other computers are logged out.") : d.what === "engine" ? qsTr("The others that came by the Engine password are logged out.") : qsTr("Their computers are logged out at once.") }
        Says { objectName: "user-wrong"; visible: text !== ""; font.weight: Font.DemiBold; color: Rink.warn; text: Paired.wrong }
        Item { width: parent.width; height: 46
            Btn { objectName: "user-cancel"; y: 8; width: Math.max(96, implicitWidth); text: qsTr("Cancel"); onClicked: d.close() }
            Btn { objectName: "user-save"; y: 8; anchors.right: parent.right; width: Math.max(96, implicitWidth); kind: "acc"; enabled: !Paired.busy; text: d.what === "add" ? qsTr("Add") : qsTr("Save"); onClicked: d.go() } }
    }
}
