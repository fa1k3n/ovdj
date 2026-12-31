import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// A portable kit's first start (#641; design/ux/641-first-start.png): the country, and its own network with a name and a password, or the
// venue's. Then what to join, as this computer loses it. KitNetwork says when it is open; Skip and, with nothing to stop, Esc close it, and Setup › Network opens it again.
Item {
    id: g
    objectName: "network-guide"
    readonly property bool asks: KitNetwork.guide === "ask"
    readonly property var now: KitNetwork.now
    property bool venue: false
    onVisibleChanged: if (visible) {
        const n = KitNetwork.now // not `now`: that binding may not have been told yet
        venue = false; country.at = n.country; name.text = n.own; pass.text = ""; pass.shown = true; engine.text = ""; engine.shown = true; Paired.clearWrong()
        nets.clear(); page.contentY = 0
        country.forceActiveFocus()
    }
    function side(v) { venue = v; if (v && !KitNetwork.list.length && KitNetwork.looks !== "looking") KitNetwork.look() }
    // Engine's password first (#763): when the network changes, this computer may lose it
    function go() { if (!send.enabled) return; if (engine.text !== "") Paired.setPassword(engine.text); else move() }
    Connections { target: Paired; enabled: g.visible && g.asks; function onPasswordKept() { engine.text = ""; g.move() } }
    function move() { if (venue) KitNetwork.join(nets.called, nets.password, nets.needs, country.at); else KitNetwork.own(name.text, pass.text, country.at) }
    Keys.onEscapePressed: OvcpViews.playing ? OvcpGame.stopMusic() : KitNetwork.skip() // Esc is Stop music first, as everywhere (#697)
    component Head: Txt { px: 15; font.weight: Font.DemiBold; color: Rink.strong }
    component Note: Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.mute }
    component Pick: Rectangle {
        id: k
        property bool on
        property string text
        property alias says: says.text
        signal clicked()
        width: (parent.width - 12) / 2; height: parent.tall; radius: 12
        color: on ? OvcpLook.navon : Rink.panel; border.width: on ? 2 : 1; border.color: on ? Rink.acc : Rink.line
        Rectangle { x: 16; y: 17; width: 20; height: 20; radius: 10; color: "transparent"; border.width: k.on ? 6 : 2; border.color: k.on ? Rink.acc : Rink.mute }
        Column { x: 48; y: 14; width: parent.width - 62; onHeightChanged: k.parent.settle()
            Txt { width: parent.width; px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: k.text }
            Note { id: says } }
        readonly property real needs: says.y + says.height + 30
        Hit { onClicked: k.clicked() }
    }
    Rectangle { anchors.fill: parent; color: OvcpLook.bg; opacity: .7 }
    MouseArea { anchors.fill: parent; hoverEnabled: true; onWheel: w => w.accepted = true }
    Rectangle {
        id: box
        anchors.centerIn: parent
        width: Math.min(600, parent.width - 40); height: Math.min(parent.height - 20, page.contentHeight + 104); radius: 14
        color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
        MouseArea { anchors.fill: parent }
        Flickable {
            id: page
            x: 26; y: 20; width: parent.width - 52; height: parent.height - 100
            contentHeight: g.asks ? ask.height : done.height; clip: true; boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: page.contentHeight > page.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
            Column {
                id: ask
                visible: g.asks
                width: page.width; spacing: 8
                Txt { objectName: "guide-title"; width: parent.width; px: 24; font.weight: Font.Bold; color: Rink.strong; text: qsTr("Set up %1").arg(Names.engine) }
                Note { text: qsTr("It takes a minute. You can do it later in Setup › Network.") }
                Txt { objectName: "guide-wrong"; visible: text !== ""; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 15; font.weight: Font.DemiBold; color: Rink.warn; text: Paired.wrong || KitNetwork.wrong }
                Head { topPadding: 6; text: qsTr("Country") }
                Chooser { id: country; objectName: "guide-country"; width: parent.width; options: KitNetwork.countries; onChosen: c => at = c }
                Note { text: qsTr("The law of the country says which Wi-Fi channels may be used.") }
                Row {
                    id: sides
                    property real tall: 100
                    function settle() { tall = Math.max(mine.needs, theirs.needs) }
                    width: parent.width; spacing: 12; topPadding: 4
                    Pick { id: mine; objectName: "guide-own"; on: !g.venue; text: qsTr("Its own network"); says: qsTr("Works in every arena. Phones and computers join %1's Wi-Fi.").arg(Names.engine); onClicked: g.side(false) }
                    Pick { id: theirs; objectName: "guide-venue"; on: g.venue; text: qsTr("The venue's network"); says: qsTr("Phones keep their internet. You need the name and the password of the arena's Wi-Fi."); onClicked: g.side(true) }
                }
                Row { visible: !g.venue; width: parent.width; spacing: 16; topPadding: 6
                    Column { width: (parent.width - 16) / 2; spacing: 6
                        Head { text: qsTr("Name") }
                        Field { id: name; objectName: "guide-name"; width: parent.width; maximumLength: 32; onAccepted: pass.forceActiveFocus() } }
                    Column { width: (parent.width - 16) / 2; spacing: 6
                        Head { text: qsTr("Password") }
                        PassField { id: pass; objectName: "guide-password"; shown: true; width: parent.width; placeholderText: qsTr("At least 8 characters"); onAccepted: g.go() } } }
                WifiList { id: nets; named: "guide-wifi"; visible: g.venue; width: parent.width; topPadding: 6; onAccepted: g.go() }
                Head { visible: Paired.lends && !Paired.hasPassword; topPadding: 6; text: qsTr("Engine password") }
                PassField { id: engine; objectName: "guide-engine-password"; onTextChanged: Paired.clearWrong(); visible: Paired.lends && !Paired.hasPassword; shown: true; width: parent.width; maximumLength: 128; placeholderText: qsTr("At least 8 characters"); onAccepted: g.go() }
                Note { visible: engine.visible; text: qsTr("For your other computers with %1: they pair with it, without a PIN. Leave it empty to do it later in Setup › %2.").arg(Names.desktop).arg(Names.engine) }
                Note { text: g.venue ? qsTr("If it does not work within a minute, the network %1 comes back.").arg(g.now.own) : qsTr("Saving disconnects every phone and computer: they join the new network.") }
            }
            Column {
                id: done
                visible: !g.asks
                readonly property var to: KitNetwork.to
                width: page.width; spacing: 8
                Txt { objectName: "guide-join"; width: parent.width; px: 24; font.weight: Font.Bold; color: Rink.strong; text: done.to.venue ? qsTr("Now join the venue's Wi-Fi") : qsTr("Now join the new Wi-Fi") }
                Note { text: done.to.venue ? qsTr("%1 moves there now. If it cannot within a minute, the network %2 comes back.").arg(Names.engine).arg(g.now.own)
                                           : qsTr("This computer loses %1, as its Wi-Fi is new.").arg(Names.engine) }
                Rectangle { width: parent.width; height: words.height + 28; radius: 12; color: Rink.panel; border.width: 1; border.color: Rink.line
                    Column { id: words; x: 16; y: 14; width: parent.width - 32; spacing: 2
                        Note { text: qsTr("Name") }
                        Txt { objectName: "guide-to-name"; width: parent.width; px: 26; font.weight: Font.Bold; color: Rink.strong; wrapMode: Text.WrapAnywhere; elide: Text.ElideNone; text: done.to.name || "" }
                        Note { visible: !done.to.venue; topPadding: 8; text: qsTr("Password") }
                        Txt { objectName: "guide-to-password"; visible: !done.to.venue; width: parent.width; px: 26; font.weight: Font.Bold; color: Rink.strong; wrapMode: Text.WrapAnywhere; elide: Text.ElideNone; text: done.to.password || "" } } }
                Txt { topPadding: 6; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 15; text: "1. " + qsTr("Join %1 in this computer's Wi-Fi settings.").arg(done.to.name || "") }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 15; text: "2. " + qsTr("Come back here. %1 goes on by itself.").arg(Names.product) }
            }
        }
        Btn { objectName: "guide-skip"; x: 26; anchors.bottom: parent.bottom; anchors.bottomMargin: 22; text: g.asks ? qsTr("Skip") : qsTr("Close"); onClicked: KitNetwork.skip() }
        Btn { id: send; objectName: "guide-save"; anchors.right: parent.right; anchors.rightMargin: 26; anchors.bottom: parent.bottom; anchors.bottomMargin: 22; kind: "acc"
              enabled: !g.asks || KitNetwork.up && !KitNetwork.busy && !Paired.busy && (!g.venue || nets.ready)
              text: !g.asks ? qsTr("Look again") : g.venue ? qsTr("Join") : qsTr("Save"); onClicked: g.asks ? g.go() : KitNetwork.again() }
    }
}
