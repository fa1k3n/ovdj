import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// The venue's Wi-Fi (#641): the networks in reach, one written by hand, and the password for the one chosen. In Setup › Network and in the guide.
Column {
    id: w
    property string named
    property var pick: null // the name chosen; "": one written by hand; null: none
    readonly property var chosen: pick ? KitNetwork.list.find(x => x.name === pick) || null : null
    readonly property string called: chosen ? chosen.name : pick === "" ? other.text : ""
    readonly property string needs: chosen ? chosen.needs : ""
    readonly property string password: pass.text
    readonly property bool ready: pick !== null && !KitNetwork.byNumber && (pick === "" || !!chosen)
    signal accepted()
    function clear() { pick = null; other.text = ""; pass.text = ""; pass.shown = false }
    spacing: 10
    Txt { objectName: w.named + "-number"; visible: KitNetwork.byNumber; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.warn
          text: qsTr("To let Engine join another network, connect to ovdj.local first, in Setup › %1. The address it has now will not work there.").arg(Names.engine) }
    Txt { visible: KitNetwork.looks === "looking"; height: 36; px: 14; color: Rink.mute; text: qsTr("Looking for networks…") }
    Txt { visible: KitNetwork.looks === "failed"; height: 36; width: parent.width; px: 14; color: Rink.warn; text: qsTr("Engine could not look for networks now. Write the name instead.") }
    ListView {
        id: nets
        visible: !KitNetwork.byNumber
        width: parent.width; height: Math.min(contentHeight, 38 * 6); clip: true; boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: nets.contentHeight > nets.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
        model: KitNetwork.list.concat(KitNetwork.looks === "looking" ? [] : [{ name: "", says: qsTr("Write its name") }, { name: null, says: "" }])
        delegate: Rectangle {
            id: one
            required property var modelData
            required property int index
            readonly property bool may: modelData.needs !== "login"
            readonly property bool on: modelData.name !== null && w.pick === modelData.name
            objectName: w.named + (modelData.name === null ? "-again" : modelData.name === "" ? "-other" : "-" + index)
            property string text: modelData.name === null ? qsTr("Look again") : modelData.name || qsTr("Another network…")
            width: ListView.view.width - (nets.contentHeight > nets.height ? 12 : 0); height: 38; radius: 8; opacity: may ? 1 : .55
            color: on ? OvcpLook.navon : over.containsMouse && may ? Rink.panel2 : "transparent"
            Rectangle { visible: !!one.modelData.joined; width: 4; height: parent.height; radius: 2; color: Rink.ok }
            Txt { x: 12; anchors.verticalCenter: parent.verticalCenter; width: parent.width - more.width - 36; px: 15; font.weight: Font.DemiBold; color: Rink.strong; text: one.text }
            Row { id: more; anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; spacing: 14
                Txt { px: 13; color: one.modelData.joined ? Rink.ok : Rink.mute; text: one.modelData.says || "" }
                Txt { visible: text !== ""; px: 13; color: Rink.mute; text: one.modelData.strength || "" } }
            Hit { id: over; enabled: one.may; onClicked: { if (one.modelData.name === null) { w.pick = null; KitNetwork.look() } else if (w.pick !== one.modelData.name) { w.pick = one.modelData.name; pass.text = ""; (w.pick === "" ? other : pass).forceActiveFocus() } } }
        }
    }
    Field { id: other; objectName: w.named + "-name"; visible: w.pick === "" && !KitNetwork.byNumber; width: parent.width; maximumLength: 32; placeholderText: qsTr("The network's name, exactly as it is written"); onAccepted: pass.forceActiveFocus() }
    Txt { visible: pass.visible; px: 15; font.weight: Font.DemiBold; color: Rink.strong; width: parent.width; text: w.pick ? qsTr("Password for %1").arg(w.pick) : qsTr("Password, if it has one") }
    PassField { id: pass; objectName: w.named + "-password"; visible: w.ready && w.needs !== "nothing"; width: parent.width; onAccepted: w.accepted() }
}
