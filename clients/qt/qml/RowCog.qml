import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// The cog at the end of a row of devices or users (design/ux/846-roles-reset.png): the roles, with the one it has ticked, and what else can be
// done with it. By key: the arrows, and Esc closes it.
Rectangle {
    id: cog
    property string named // of the choices: named-role-dj, named-forget
    property string of    // whose it is, for those who cannot see
    property string role
    property var roles: [] // [{is, name}]
    property var more: []  // [{is, name}]
    signal roleChosen(string is)
    signal chosen(string is)
    readonly property var all: roles.map(r => ({ is: "role-" + r.is, name: r.name, ticked: r.is === role })).concat(more.map(m => ({ is: m.is, name: m.name, ticked: false })))
    width: 36; height: 36; radius: Rink.radius
    color: over.containsMouse || menu.visible ? Rink.line : Rink.panel2; border.width: menu.visible || activeFocus ? 2 : 1; border.color: menu.visible || activeFocus ? Rink.acc : Rink.line
    activeFocusOnTab: true
    Accessible.role: Accessible.Button
    Accessible.name: qsTr("Settings of %1").arg(of)
    Keys.onReturnPressed: menu.open()
    Keys.onSpacePressed: e => { menu.open(); e.accepted = true }
    OvcpIcon { anchors.centerIn: parent; name: "cog"; size: 20; color: menu.visible ? Rink.acc : Rink.strong }
    Hit { id: over; onClicked: menu.visible ? menu.close() : menu.open() }
    Popup {
        id: menu
        y: cog.height + 5; x: cog.width - width; width: 210; padding: 6; focus: true // Esc closes it, and the music plays on
        margins: 6 // it stays in the window
        background: Rectangle { radius: 10; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line }
        onOpened: { const c = choices.itemAt(Math.max(0, cog.all.findIndex(a => a.ticked))); if (c) c.takeKeys() }
        contentItem: Column {
            Txt { visible: cog.roles.length > 0; x: 10; height: visible ? 28 : 0; px: 13; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("Role") }
            Repeater {
                id: choices
                model: cog.all
                Column {
                    id: one
                    required property var modelData
                    required property int index
                    function takeKeys() { c.forceActiveFocus() }
                    width: parent.width
                    Rectangle { visible: one.index === cog.roles.length && one.index > 0; x: 4; width: parent.width - 8; height: 1; color: Rink.line }
                    Rectangle {
                        id: c
                        property string text: one.modelData.name
                        objectName: cog.named + "-" + one.modelData.is
                        width: parent.width; height: 36; radius: 7
                        color: on.containsMouse || activeFocus || one.modelData.ticked ? Rink.mix(Rink.acc, Rink.panel, .3) : "transparent"
                        border.width: activeFocus && one.modelData.ticked ? 1 : 0; border.color: Rink.acc
                        activeFocusOnTab: true
                        function go() {
                            const { is, ticked } = one.modelData, role = one.index < cog.roles.length
                            menu.close()
                            if (!role) cog.chosen(is); else if (!ticked) cog.roleChosen(is.slice(5))
                        }
                        Keys.onReturnPressed: go()
                        Keys.onSpacePressed: go()
                        Keys.onUpPressed: if (one.index > 0) choices.itemAt(one.index - 1).takeKeys()
                        Keys.onDownPressed: if (one.index + 1 < choices.count) choices.itemAt(one.index + 1).takeKeys()
                        Txt { x: 10; width: parent.width - 16; height: parent.height; text: c.text; px: 14; color: Rink.strong }
                        OvcpIcon { visible: one.modelData.ticked; anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; size: 16; stroke: 2.6; name: "M5 12l5 5 9-10"; color: Rink.strong }
                        Hit { id: on; onClicked: c.go() }
                    }
                }
            }
        }
    }
}
