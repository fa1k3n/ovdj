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
    /// Engine's password instead of a PIN (#763; design/ux/763-password-lease.png): only where a box has one.
    property bool wants: false
    /// Somebody else logs in on this computer, which is in (#925): by a password alone.
    property bool login: false
    readonly property bool secret: (wants || login) && Ovcp.takesPassword
    readonly property bool shut: Ovcp.pairClosed && !secret // it is the PIN that is closed
    readonly property bool ready: (secret ? pass.text.length > 0 : pin.text.length === 6 && !Ovcp.pairClosed) && !sent
    /// The keys are for whoever had them, or for the page.
    signal closed(Item had)
    visible: may && (Ovcp.access === "none" || login && Ovcp.connected) && !away
    onVisibleChanged: {
        sent = false; said = ""; wants = false; pass.text = ""; user.text = ""; pass.shown = false
        if (visible) { had = Window.activeFocusItem; pin.text = ""; Qt.callLater(take) } // when all of it is there
        else { login = false; const h = had; had = null; closed(h) }
    }
    function take() { if (!visible) return; if (secret) (user.text ? pass : user).forceActiveFocus(); else if (Ovcp.pairClosed) cancel.forceActiveFocus(); else pin.forceActiveFocus() }
    function go() { if (!ready) return; sent = true; said = ""; if (secret) Ovcp.pairByPassword(pass.text, user.text.trim()); else Ovcp.pair(pin.text) }
    function other() { wants = !wants; said = ""; sent = false; Qt.callLater(take) }
    function close() { if (login) login = false; else if (!back) away = true; else if (!Engines.cancel(Ovcp.before)) AppSettings.ovcpAddress = Ovcp.before }
    Connections {
        target: Ovcp
        function onPinWanted() { d.away = false }
        function onLoginWanted() { d.away = false; d.login = true }
        function onLetIn() { d.login = false }
        function onAddressChanged() { d.away = false }
        function onAccessChanged() { if (Ovcp.access === "full" || Ovcp.access === "readonly") d.away = false }
        function onPairRefused() { d.sent = false; pin.text = ""; pass.text = ""; d.said = Ovcp.pairError; d.take() }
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
            Txt { objectName: "pair-title"; width: parent.width; px: 24; font.weight: Font.Bold; color: Rink.strong; text: (d.login ? qsTr("Log in to %1") : qsTr("Pair with %1")).arg(Ovcp.address.replace(/:5270$/, "")) }
            Said { topPadding: 4; color: Rink.mute; text: d.login ? qsTr("What this computer may do is then theirs.") : d.secret ? qsTr("With a password this computer stays paired.")
                             : Ovcp.lends ? qsTr("%1 does not know this computer yet.").arg(Names.engine) : qsTr("%1 does not know this computer yet. This is done once.").arg(Names.engine) }
            Item { width: 1; height: 16 }
            Field {
                id: pin
                objectName: "pair-pin"
                visible: !d.secret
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
                KeyNavigation.tab: way.visible ? way : cancel; KeyNavigation.backtab: send
                background: Rectangle {
                    readonly property bool bad: d.said !== "" && !Ovcp.pairClosed
                    color: Rink.panel2; radius: Rink.radius
                    border.width: bad ? 2 : 1; border.color: bad ? Rink.danger : Rink.line
                    Rectangle { anchors.fill: parent; anchors.margins: -4; radius: parent.radius + 4; color: "transparent"; border.width: 2; border.color: Rink.acc; visible: pin.activeFocus }
                }
            }
            Txt { visible: d.secret; bottomPadding: 8; font.weight: Font.DemiBold; color: Rink.strong; text: qsTr("User") }
            Field { id: user; objectName: "pair-user"; visible: d.secret; width: parent.width; height: 48; font.pixelSize: 18; maximumLength: 60
                    inputMethodHints: Qt.ImhNoPredictiveText; Accessible.name: qsTr("User"); onTextChanged: if (text) d.said = ""; onAccepted: pass.forceActiveFocus()
                    KeyNavigation.tab: pass; KeyNavigation.backtab: send }
            Txt { visible: d.secret; topPadding: 12; bottomPadding: 8; font.weight: Font.DemiBold; color: Rink.strong; text: qsTr("Password") }
            PassField { id: pass; objectName: "pair-password"; visible: d.secret; width: parent.width; height: 48; font.pixelSize: 18; maximumLength: 128
                        Accessible.name: qsTr("Password"); onTextChanged: if (text) d.said = ""; onAccepted: d.go()
                        KeyNavigation.tab: way.visible ? way : cancel; KeyNavigation.backtab: user }
            Said { objectName: "pair-error"; visible: text !== ""; topPadding: 10; font.weight: Font.DemiBold; color: d.shut ? Rink.warn : Rink.danger
                   text: d.shut ? Ovcp.pairError : d.said }
            Said { visible: d.secret; topPadding: 10; color: Rink.mute; text: qsTr("Without a user it is the Engine password. It is never the Wi-Fi's.") }
            Txt { visible: !d.secret; topPadding: 12; bottomPadding: 4; font.weight: Font.DemiBold; color: Rink.strong; text: qsTr("Where is the PIN?") }
            Column {
                objectName: "pair-where"
                visible: !d.secret
                width: parent.width; spacing: 3
                Place { text: qsTr("On %1's own display, if it has one").arg(Names.engine) }
                Place { text: qsTr("On a device that is in: %1, or in %2 %3").arg("<b>" + qsTr("⋯ › Pair another device") + "</b>").arg(Names.desktop)
                              .arg("<b>" + qsTr("Setup › %1 › Pair another device").arg(Names.engine) + "</b>") }
                Place { text: qsTr("On the computer with %1: %2").arg(Names.engine).arg("<b>sudo ovdj-kit pin</b>") }
            }
            Said { objectName: "pair-lent"; visible: Ovcp.lends && !d.secret; topPadding: 12; color: Rink.mute; text: qsTr("What this computer may do goes with the PIN. A Volunteer or a Viewer is let in for 6 hours.") }
            Txt { id: way; objectName: "pair-way"; visible: Ovcp.takesPassword && !d.login; height: 44; verticalAlignment: Text.AlignVCenter; px: 15; font.weight: Font.DemiBold; font.underline: activeFocus; color: Rink.acc
                  text: d.secret ? qsTr("Use a PIN instead") : qsTr("Use the password instead")
                  activeFocusOnTab: true; Accessible.role: Accessible.Button; Accessible.name: text
                  Keys.onReturnPressed: d.other()
                  Keys.onSpacePressed: d.other()
                  KeyNavigation.tab: cancel; KeyNavigation.backtab: d.secret ? pass : pin
                  Hit { onClicked: d.other() } }
            Item { width: 1; height: way.visible ? 6 : 20 }
            Item {
                width: parent.width; height: 44
                Btn { id: cancel; objectName: "pair-cancel"; width: Math.max(96, implicitWidth); height: 44; size: 15; text: qsTr("Cancel"); onClicked: d.close()
                      KeyNavigation.tab: send; KeyNavigation.backtab: way.visible ? way : d.secret ? pass : pin }
                Btn { id: send; objectName: "pair-go"; anchors.right: parent.right; width: Math.max(96, implicitWidth); height: 44; size: 15; kind: "acc"; text: d.login ? qsTr("Log in") : qsTr("Pair"); enabled: d.ready; onClicked: d.go()
                      KeyNavigation.tab: d.secret ? user : pin; KeyNavigation.backtab: cancel }
            }
        }
    }
}
