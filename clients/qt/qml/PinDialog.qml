import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Window
import Ovdj.Core

// Engine on another computer does not know this one: its PIN is asked for at once, over whatever page is shown (#732;
// design/ux/732-pin-dialog.png). Under the bar at the bottom, as all that opens over a page (docs/gui-guide.md, 5). Cancel goes
// back to the engine there was before; without one the dialog goes away, until the notice over the page asks for it again.
FocusScope {
    id: d
    objectName: "pair-dialog"
    /// Whether it may be shown now: not under the splash.
    property bool may: true
    property bool away: false
    readonly property bool back: Ovcp.before !== "" && Ovcp.before !== Ovcp.address
    property string said: ""
    property bool sent: false // a PIN on its way is not sent twice: a wrong one counts
    property Item had: null
    readonly property bool ready: pin.text.length === 6 && !Ovcp.pairClosed && !sent
    /// The keys are for whoever had them, or for the page.
    signal closed(Item had)
    visible: may && Ovcp.access === "none" && !away
    onVisibleChanged: {
        sent = false; said = ""
        if (visible) { had = Window.activeFocusItem; pin.text = ""; Qt.callLater(take) } // when all of it is there
        else { const h = had; had = null; closed(h) }
    }
    function take() { if (!visible) return; if (Ovcp.pairClosed) cancel.forceActiveFocus(); else pin.forceActiveFocus() }
    function go() { if (!ready) return; sent = true; said = ""; Ovcp.pair(pin.text) }
    function close() { if (back) AppSettings.ovcpAddress = Ovcp.before; else away = true }
    Connections {
        target: Ovcp
        function onPinWanted() { d.away = false }
        function onAddressChanged() { d.away = false }
        function onAccessChanged() { if (Ovcp.access === "full" || Ovcp.access === "readonly") d.away = false }
        function onPairRefused() { d.sent = false; pin.text = ""; d.said = Ovcp.pairError }
        function onPairClosedChanged() { if (!Ovcp.pairClosed) d.said = ""; d.take() }
    }
    Keys.onEscapePressed: close()

    component Said: Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone }
    // our own words alone, never an address or a name (DC-13)
    component Place: Item {
        property alias text: words.text
        width: parent.width; height: words.height
        Rectangle { x: 5; y: 8; width: 5; height: 5; radius: 2.5; color: Rink.ink }
        Said { id: words; x: 18; width: parent.width - 18; textFormat: Text.StyledText }
    }
    Rectangle { anchors.fill: parent; color: OvcpLook.bg; opacity: .7 }
    // a press beside it does nothing: a PIN half written is not lost
    MouseArea { anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.AllButtons; onWheel: w => w.accepted = true }
    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter; y: Math.max(10, (d.height - 84 - height) / 2) // clear of the bar and the strip under it
        width: 500; height: all.height + 44; radius: 14
        color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
        Column {
            id: all
            x: 26; y: 22; width: parent.width - 52
            Txt { objectName: "pair-title"; width: parent.width; px: 24; font.weight: Font.Bold; color: Rink.strong; text: qsTr("Pair with %1").arg(Ovcp.address.replace(/:5270$/, "")) }
            Said { topPadding: 4; color: Rink.mute; text: qsTr("%1 does not know this computer yet. This is done once.").arg(Names.engine) }
            Item { width: 1; height: 16 }
            Field {
                id: pin
                objectName: "pair-pin"
                width: parent.width; height: 64
                enabled: !Ovcp.pairClosed; opacity: enabled ? 1 : .45
                horizontalAlignment: TextInput.AlignHCenter
                font.pixelSize: 34; font.weight: Font.Bold; font.letterSpacing: 14; leftPadding: 14; rightPadding: 0
                placeholderText: "000000"; placeholderTextColor: Qt.alpha(Rink.mute, .45)
                inputMethodHints: Qt.ImhDigitsOnly
                Accessible.name: qsTr("PIN, 6 digits")
                // as it is pasted, with a space in it too
                onTextChanged: { const six = text.replace(/\D/g, "").slice(0, 6); if (six !== text) text = six; else if (six) d.said = "" }
                onAccepted: d.go()
                KeyNavigation.tab: cancel; KeyNavigation.backtab: send
                background: Rectangle {
                    readonly property bool bad: d.said !== "" && !Ovcp.pairClosed
                    color: Rink.panel2; radius: Rink.radius
                    border.width: bad ? 2 : 1; border.color: bad ? Rink.danger : Rink.line
                    Rectangle { anchors.fill: parent; anchors.margins: -4; radius: parent.radius + 4; color: "transparent"; border.width: 2; border.color: Rink.acc; visible: pin.activeFocus }
                }
            }
            Said { objectName: "pair-error"; visible: text !== ""; topPadding: 10; font.weight: Font.DemiBold; color: Ovcp.pairClosed ? Rink.warn : Rink.danger
                   text: Ovcp.pairClosed ? Ovcp.pairError : d.said }
            Txt { topPadding: 12; bottomPadding: 4; font.weight: Font.DemiBold; color: Rink.strong; text: qsTr("Where is the PIN?") }
            Column {
                objectName: "pair-where"
                width: parent.width; spacing: 3
                Place { text: qsTr("On %1's own display, if it has one").arg(Names.engine) }
                Place { text: qsTr("On a device that is in: %1, or in %2 %3").arg("<b>" + qsTr("⋯ › Pair another device") + "</b>").arg(Names.desktop)
                              .arg("<b>" + qsTr("Setup › %1 › Pair another device").arg(Names.engine) + "</b>") }
                Place { text: qsTr("On the computer with %1: %2").arg(Names.engine).arg("<b>sudo ovdj-kit pin</b>") }
            }
            Item { width: 1; height: 20 }
            Item {
                width: parent.width; height: 44
                Btn { id: cancel; objectName: "pair-cancel"; width: Math.max(96, implicitWidth); height: 44; size: 15; text: qsTr("Cancel"); onClicked: d.close()
                      KeyNavigation.tab: send; KeyNavigation.backtab: pin }
                Btn { id: send; objectName: "pair-go"; anchors.right: parent.right; width: Math.max(96, implicitWidth); height: 44; size: 15; kind: "acc"; text: qsTr("Pair"); enabled: d.ready; onClicked: d.go()
                      KeyNavigation.tab: pin; KeyNavigation.backtab: cancel }
            }
        }
    }
}
