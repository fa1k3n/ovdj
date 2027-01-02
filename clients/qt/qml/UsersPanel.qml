import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// Who logs in to a box from OV DJ Desktop with a name and a password (#925; design/ux/846-roles-reset.png, 3 and 4). The first Admin is whoever
// has the Engine password.
Panel {
    id: p
    objectName: "users-panel"
    height: col.height + 60
    title: qsTr("Users of %1").arg(Names.desktop)
    accent: Rink.blue
    property string asks: "" // the user that is to be removed
    onVisibleChanged: { asks = ""; if (!visible) edit.close() }
    Column {
        id: col
        width: parent.width; spacing: 10
        Txt { width: parent.width; px: 14; color: Rink.ink; wrapMode: Text.WordWrap; elide: Text.ElideNone
              text: qsTr("A computer with %1 logs in with a name and a password.").arg(Names.desktop) }
        Column {
            width: parent.width
            Repeater {
                model: Paired.users
                Item {
                    id: u
                    required property var modelData
                    required property int index
                    objectName: "user-" + index
                    property string text: [modelData.name, modelData.where, modelData.roleName, modelData.count, modelData.devices].join(" | ")
                    width: parent.width; height: 56
                    Rectangle { visible: u.index > 0; width: parent.width; height: 1; color: Rink.line }
                    Rectangle { x: 1; y: 16; width: 9; height: 9; radius: 5; color: u.modelData.here ? Rink.ok : "transparent"; border.width: u.modelData.here ? 0 : 2; border.color: Rink.mute }
                    Column { x: 18; anchors.verticalCenter: parent.verticalCenter; width: parent.width * .38 - 26; spacing: 1
                        Txt { width: parent.width; px: 15; font.weight: Font.DemiBold; color: Rink.strong; text: u.modelData.name }
                        Txt { width: parent.width; px: 13; color: Rink.mute; text: u.modelData.where } }
                    Column { x: parent.width * .38; anchors.verticalCenter: parent.verticalCenter; width: parent.width * .18 - 8; spacing: 1
                        Txt { width: parent.width; px: 15; font.weight: Font.DemiBold; color: Rink.strong; text: u.modelData.roleName }
                        Txt { width: parent.width; px: 13; color: Rink.mute; text: qsTr("Role") } }
                    Column { x: parent.width * .56; anchors.verticalCenter: parent.verticalCenter; width: parent.width - x - 52; spacing: 1
                        Txt { width: parent.width; px: 15; font.weight: Font.DemiBold; color: Rink.strong; text: u.modelData.count }
                        Txt { visible: text !== ""; width: parent.width; px: 13; color: Rink.mute; text: u.modelData.devices } }
                    RowCog {
                        objectName: u.objectName + "-cog"; named: "user"
                        anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                        of: u.modelData.name; role: u.modelData.role
                        roles: u.modelData.first ? [] : Paired.roles // the Engine password is an Admin's
                        more: u.modelData.first ? [{ is: "password", name: qsTr("New password…") }]
                            : [{ is: "password", name: qsTr("New password…") }, { is: "logout", name: qsTr("Log out") }, { is: "remove", name: qsTr("Remove…") }]
                        onRoleChosen: is => Paired.setUserRole(u.modelData.name, is)
                        onChosen: is => {
                            if (is === "password") edit.begin(u.modelData.first ? "engine" : u.modelData.me ? "own" : "password", u.modelData.name)
                            else if (is === "logout") Paired.logOut(u.modelData.name)
                            else p.asks = u.modelData.name
                        }
                    }
                }
            }
        }
        Btn { objectName: "user-add"; height: 32; text: qsTr("Add a user"); onClicked: edit.begin("add", "") }
    }
    UserDialog { id: edit }
    Popup {
        id: ask
        parent: Overlay.overlay
        anchors.centerIn: parent
        width: 420; padding: 24; modal: true; focus: true
        visible: p.asks !== ""
        onClosed: p.asks = ""
        onOpened: no.forceActiveFocus()
        background: Rectangle { radius: 14; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line }
        Overlay.modal: Rectangle { color: Qt.alpha(OvcpLook.bg, .7) }
        contentItem: Column {
            spacing: 10
            Txt { objectName: "remove-title"; width: parent.width; px: 20; font.weight: Font.Bold; color: Rink.strong; text: qsTr("Remove %1?").arg(p.asks) }
            Txt { width: parent.width; px: 15; color: Rink.ink; wrapMode: Text.WordWrap; elide: Text.ElideNone; text: qsTr("Their computers are logged out at once, and the password is good no more.") }
            Item { width: parent.width; height: 46
                Btn { id: no; objectName: "remove-no"; y: 8; width: Math.max(96, implicitWidth); text: qsTr("Cancel"); onClicked: ask.close(); KeyNavigation.tab: yes }
                Btn { id: yes; objectName: "remove-yes"; y: 8; anchors.right: parent.right; width: Math.max(96, implicitWidth); kind: "red"; text: qsTr("Remove"); KeyNavigation.tab: no
                      onClicked: { const who = p.asks; ask.close(); Paired.removeUser(who) } } }
        }
    }
}
