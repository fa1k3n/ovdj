import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// The devices that Engine has let in (#768, #770; design/ux/763-password-lease.png), each with its role (#846; design/ux/846-roles-reset.png)
// and a cog: another role, Keep this device, and Forget, which asks first.
Column {
    id: l
    property string asks: "" // the device that is to be forgotten
    readonly property bool asksMe: asks !== "" && asks === Ovcp.pairedName
    Repeater {
        model: Paired.list
        Item {
            id: d
            required property var modelData
            required property int index
            objectName: "device-" + index
            property string text: modelData.name + " | " + modelData.where + " | " + modelData.roleName + " | " + modelData.left + " | " + modelData.how
            width: l.width; height: 56
            Rectangle { visible: d.index > 0; width: parent.width; height: 1; color: Rink.line }
            Rectangle { x: 1; y: 16; width: 9; height: 9; radius: 5; color: d.modelData.connected ? Rink.ok : "transparent"; border.width: d.modelData.connected ? 0 : 2; border.color: Rink.mute }
            Column { x: 18; anchors.verticalCenter: parent.verticalCenter; width: parent.width * .38 - 26; spacing: 1
                Txt { width: parent.width; px: 15; font.weight: Font.DemiBold; color: Rink.strong; text: d.modelData.name }
                Txt { width: parent.width; px: 13; color: Rink.mute; text: d.modelData.where } }
            Column { x: parent.width * .38; anchors.verticalCenter: parent.verticalCenter; width: parent.width * .18 - 8; spacing: 1
                Txt { width: parent.width; px: 15; font.weight: Font.DemiBold; color: Rink.strong; text: d.modelData.roleName }
                Txt { width: parent.width; px: 13; color: Rink.mute; text: qsTr("Role") } }
            Column { x: parent.width * .56; anchors.verticalCenter: parent.verticalCenter; width: parent.width - x - 52; spacing: 1
                Txt { width: parent.width; px: 15; font.weight: Font.DemiBold; color: Rink.strong; text: d.modelData.left }
                Txt { width: parent.width; px: 13; color: Rink.mute; text: d.modelData.how } }
            RowCog {
                objectName: d.objectName + "-cog"; named: "device"
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                of: d.modelData.name; role: d.modelData.role
                roles: d.modelData.user ? [] : Paired.roles // it is the user's, and is changed there
                more: [d.modelData.lends ? { is: "keep", name: d.modelData.kept ? qsTr("Do not keep") : qsTr("Keep this device") } : null, { is: "forget", name: qsTr("Forget…") }].filter(m => m)
                onRoleChosen: is => Paired.setRole(d.modelData.name, is)
                onChosen: is => { if (is === "keep") Paired.keep(d.modelData.name, !d.modelData.kept); else l.asks = d.modelData.name }
            }
        }
    }
    Popup {
        id: ask
        objectName: "forget-dialog"
        parent: Overlay.overlay
        anchors.centerIn: parent
        width: 420; padding: 24; modal: true; focus: true
        visible: l.asks !== ""
        onClosed: l.asks = ""
        onOpened: no.forceActiveFocus()
        background: Rectangle { radius: 14; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line }
        Overlay.modal: Rectangle { color: Qt.alpha(OvcpLook.bg, .7) }
        contentItem: Column {
            spacing: 10
            Txt { objectName: "forget-title"; width: parent.width; px: 20; font.weight: Font.Bold; color: Rink.strong; text: qsTr("Forget %1?").arg(l.asks) }
            Txt { width: parent.width; px: 15; color: Rink.ink; wrapMode: Text.WordWrap; elide: Text.ElideNone
                  text: l.asksMe ? qsTr("This computer is out at once. To come back it has to be paired again.") : qsTr("It is out at once. To come back it has to be paired again.") }
            Item { width: parent.width; height: 46
                Btn { id: no; objectName: "forget-no"; y: 8; width: Math.max(96, implicitWidth); text: qsTr("Cancel"); onClicked: ask.close(); KeyNavigation.tab: yes }
                Btn { id: yes; objectName: "forget-yes"; y: 8; anchors.right: parent.right; width: Math.max(96, implicitWidth); kind: "red"; text: qsTr("Forget"); KeyNavigation.tab: no
                      onClicked: { const who = l.asks; ask.close(); Paired.forget(who) } } }
        }
    }
}
