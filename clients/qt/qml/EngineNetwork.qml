import QtQuick
import Ovdj.Core

// Setup › Network, only with a portable kit (#655, #641; design/ux/641-first-start.png): which network it is on, and its own network or the venue's.
Panel {
    id: p
    objectName: "engine-network"
    property bool open: false
    readonly property var n: KitUpdate.network
    readonly property var now: KitNetwork.now
    property bool venue: false // the side looked at, before anything is changed
    function fill() {
        const n = KitNetwork.now
        country.at = n.country; venue = n.onVenue
        name.text = n.own; pass.text = n.password; pass.shown = false
        nets.clear()
    }
    function go() {
        const c = now.knowsCountry ? country.at : ""
        if (venue) KitNetwork.join(nets.called, nets.password, nets.needs, c)
        else KitNetwork.own(name.text, pass.text, c)
    }
    function opened() { if (open) { fill(); KitNetwork.read() } }
    onOpenChanged: Qt.callLater(opened) // after the tab has changed: what is read is told at once
    readonly property string has: open ? now.own + "\n" + now.password + "\n" + now.country + "\n" + now.onVenue : ""
    onHasChanged: if (open) fill() // it is read, or has changed
    height: all.height + 12
    pad: 20
    component Line: Rectangle { width: parent.width; height: 1; color: Rink.line }
    component Said: Column { // what a row is, and a word of it
        property string head
        property string says
        spacing: 1
        Txt { width: parent.width; px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: parent.head }
        Txt { visible: text !== ""; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.mute; text: parent.says }
    }
    component Row2: Item { // the words to the left, and what is chosen to the right
        id: r
        property alias head: said.head
        property alias says: said.says
        default property alias field: right.data
        width: parent.width; height: Math.max(said.height, right.height) + 24
        Said { id: said; anchors.left: parent.left; anchors.right: right.left; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter }
        Row { id: right; spacing: 14; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter }
    }
    Column {
        id: all
        y: -14
        width: parent.width
        Column {
            width: parent.width; spacing: 2; topPadding: 12; bottomPadding: 12
            // away, on its way to the network that was chosen here
            readonly property bool gone: !p.n.title
            Txt { objectName: "engine-network-title"; width: parent.width; px: 16; font.weight: Font.DemiBold; color: p.n.tone === "ok" ? Rink.ok : Rink.warn
                  text: !parent.gone ? p.n.title : KitNetwork.to.name ? qsTr("Engine moves to the Wi-Fi %1").arg(KitNetwork.to.name) : qsTr("Engine is not found") }
            Txt { objectName: "engine-network-text"; visible: text !== ""; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.mute
                  text: !parent.gone ? p.n.text : KitNetwork.to.name ? qsTr("Join that network on this computer too.") : "" }
            Txt { objectName: "engine-network-wrong"; visible: text !== ""; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.warn; text: p.n.wrong || "" }
        }
        Line {}
        Row2 { head: qsTr("Wi-Fi"); says: qsTr("%1 makes its own network, or joins the venue's.").arg(Names.engine)
            Row { spacing: 6
                Btn { objectName: "network-own"; height: 34; kind: p.venue ? "" : "acc"; text: qsTr("Its own"); onClicked: p.venue = false }
                Btn { objectName: "network-venue"; height: 34; kind: p.venue ? "acc" : ""; text: qsTr("The venue's")
                      onClicked: { p.venue = true; if (!KitNetwork.list.length && KitNetwork.looks !== "looking") KitNetwork.look() } } } }
        Line { visible: p.now.knowsCountry }
        Row2 { visible: p.now.knowsCountry; head: qsTr("Country"); says: qsTr("Says which channels may be used.")
            Chooser { id: country; objectName: "network-country"; width: 270; options: KitNetwork.countries; onChosen: c => at = c } }
        Line {}
        Row2 { visible: !p.venue; head: qsTr("Name"); Field { id: name; objectName: "network-name"; width: 270; maximumLength: 32; onAccepted: p.go() } }
        Line { visible: !p.venue }
        Row2 { visible: !p.venue; head: qsTr("Password"); PassField { id: pass; objectName: "network-password"; width: 270; onAccepted: p.go() } }
        WifiList { id: nets; named: "network-wifi"; visible: p.venue; width: parent.width; topPadding: 10; bottomPadding: 12; onAccepted: p.go() }
        Line {}
        Row2 { head: qsTr("Guide"); says: qsTr("Set it up step by step, as at the first start.")
            Btn { objectName: "network-guide-open"; height: 34; text: qsTr("Open"); enabled: KitNetwork.up; onClicked: KitNetwork.openGuide() }
            Btn { objectName: "network-save"; height: 34; kind: "acc"; enabled: KitNetwork.up && !KitNetwork.busy && (!p.venue || nets.ready)
                  text: p.venue ? qsTr("Join") : p.now.onVenue ? qsTr("Use its own") : qsTr("Save"); onClicked: p.go() } }
        Txt { objectName: "network-wrong"; visible: text !== "" && KitNetwork.guide === "" && text !== p.n.wrong; width: parent.width; bottomPadding: 8; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.warn; text: KitNetwork.wrong }
        Txt { width: parent.width; bottomPadding: 14; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute
              text: p.venue ? qsTr("If it does not work within a minute, the network %1 comes back.").arg(p.now.own) : qsTr("Saving disconnects every phone and computer: they join the new network.") }
    }
}
