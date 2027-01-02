import QtQuick
import QtQuick.Window
import Ovdj.Core

// What answers at the address has another key than the Engine that this computer paired with (#664): wiped, another one, or somebody who
// poses as it. Nothing is sent to it before somebody has said which. Over the page, as PinDialog.
FocusScope {
    id: d
    objectName: "stranger-dialog"
    /// Whether it may be shown now: not under the splash.
    property bool may: true
    property bool away: false
    readonly property bool back: Ovcp.before !== "" && Ovcp.before !== Ovcp.address
    property Item had: null
    signal closed(Item had)
    visible: may && Ovcp.stranger && !away
    onVisibleChanged: {
        if (visible) { had = Window.activeFocusItem; Qt.callLater(() => { if (visible) cancel.forceActiveFocus() }) }
        else { const h = had; had = null; closed(h) }
    }
    function close() { if (!back) away = true; else if (!Engines.cancel(Ovcp.before)) AppSettings.ovcpAddress = Ovcp.before }
    Connections {
        target: Ovcp
        function onPinWanted() { d.away = false }
        function onAddressChanged() { d.away = false }
        function onStrangerChanged() { if (!Ovcp.stranger) d.away = false }
    }
    Keys.onEscapePressed: close()

    Rectangle { anchors.fill: parent; color: OvcpLook.bg; opacity: .7 }
    MouseArea { anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.AllButtons; onWheel: w => w.accepted = true }
    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter; y: Math.max(10, (d.height - 84 - height) / 2) // clear of the bar and the strip under it
        width: 500; height: all.height + 44; radius: 14
        color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
        Column {
            id: all
            x: 26; y: 22; width: parent.width - 52; spacing: 10
            component Said: Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone }
            Said { objectName: "stranger-title"; px: 24; font.weight: Font.Bold; color: Rink.strong; text: qsTr("Is this the same %1?").arg(Names.engine) }
            Said { text: qsTr("What answers at %1 has another key than the %2 this computer was paired with.").arg(Ovcp.address.replace(/:5270$/, "")).arg(Names.engine) }
            Said { text: qsTr("That is right if it was wiped, or if it is another one at the same address. Then pair again.") }
            Said { color: Rink.warn; text: qsTr("If nobody did that, somebody on the network may be posing as it. Nothing has been sent to it.") }
            Item { width: 1; height: 6 }
            Item {
                width: parent.width; height: 44
                Btn { id: cancel; objectName: "stranger-cancel"; width: Math.max(96, implicitWidth); height: 44; size: 15; text: qsTr("Cancel"); onClicked: d.close()
                      KeyNavigation.tab: again; KeyNavigation.backtab: again }
                Btn { id: again; objectName: "stranger-pair"; anchors.right: parent.right; width: Math.max(96, implicitWidth); height: 44; size: 15; text: qsTr("Pair again"); onClicked: Ovcp.acceptStranger()
                      KeyNavigation.tab: cancel; KeyNavigation.backtab: cancel }
            }
        }
    }
}
