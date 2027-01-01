import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// The devices that Engine has let in (#768, #770; design/ux/763-password-lease.png), each with its role (#846; design/ux/846-roles-reset.png)
// and a cog: another role, Keep this device, and Forget, which asks first.
Column {
    id: l
    property string asks: "" // the device that is to be forgotten
    readonly property bool asksMe: asks !== "" && !!(Paired.list.find(d => d.me && d.name === asks))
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
            Rectangle {
                id: cog
                objectName: d.objectName + "-cog"
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                width: 36; height: 36; radius: Rink.radius
                color: over.containsMouse || menu.visible ? Rink.line : Rink.panel2; border.width: menu.visible || activeFocus ? 2 : 1; border.color: menu.visible || activeFocus ? Rink.acc : Rink.line
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Settings of %1").arg(d.modelData.name)
                Keys.onReturnPressed: menu.open()
                Keys.onSpacePressed: e => { menu.open(); e.accepted = true }
                OvcpIcon { anchors.centerIn: parent; name: "cog"; size: 20; color: menu.visible ? Rink.acc : Rink.strong }
                Hit { id: over; onClicked: menu.visible ? menu.close() : menu.open() }
                Popup {
                    id: menu
                    y: cog.height + 5; x: cog.width - width; width: 210; padding: 6; focus: true // Esc closes it, and the music plays on
                    margins: 6 // it stays in the window
                    background: Rectangle { radius: 10; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line }
                    onOpened: (which.count ? which.itemAt(Math.max(0, Paired.roles.findIndex(r => r.is === d.modelData.role))) : keep.visible ? keep : gone).forceActiveFocus()
                    component Choice: Rectangle {
                        id: c
                        property string text
                        property bool ticked: false
                        signal chosen()
                        width: parent.width; height: visible ? 36 : 0; radius: 7
                        color: on.containsMouse || activeFocus || ticked ? Rink.mix(Rink.acc, Rink.panel, .3) : "transparent"
                        border.width: activeFocus && ticked ? 1 : 0; border.color: Rink.acc
                        activeFocusOnTab: true
                        function go() { menu.close(); c.chosen() }
                        Keys.onReturnPressed: go()
                        Keys.onSpacePressed: go()
                        Txt { x: 10; width: parent.width - 16; height: parent.height; text: c.text; px: 14; color: Rink.strong }
                        OvcpIcon { visible: c.ticked; anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; size: 16; stroke: 2.6; name: "M5 12l5 5 9-10"; color: Rink.strong }
                        Hit { id: on; onClicked: c.go() }
                    }
                    contentItem: Column {
                        Txt { visible: which.count > 0; x: 10; height: visible ? 28 : 0; px: 13; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("Role") }
                        Repeater {
                            id: which
                            model: Paired.roles
                            Choice { required property var modelData
                                     required property int index
                                     objectName: "device-role-" + modelData.is; text: modelData.name; ticked: modelData.is === d.modelData.role
                                     KeyNavigation.up: index > 0 ? which.itemAt(index - 1) : null
                                     KeyNavigation.down: index + 1 < which.count ? which.itemAt(index + 1) : keep.visible ? keep : gone
                                     onChosen: if (!ticked) Paired.setRole(d.modelData.name, modelData.is) }
                        }
                        Rectangle { visible: which.count > 0; x: 4; width: parent.width - 8; height: 1; color: Rink.line }
                        Choice { id: keep; objectName: "device-keep"; visible: d.modelData.lends; text: d.modelData.kept ? qsTr("Do not keep") : qsTr("Keep this device")
                                 KeyNavigation.up: which.count ? which.itemAt(which.count - 1) : null; KeyNavigation.down: gone; onChosen: Paired.keep(d.modelData.name, !d.modelData.kept) }
                        Choice { id: gone; objectName: "device-forget"; text: qsTr("Forget…"); KeyNavigation.up: keep.visible ? keep : which.count ? which.itemAt(which.count - 1) : null; onChosen: l.asks = d.modelData.name }
                    }
                }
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
