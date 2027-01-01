import QtQuick
import Ovdj.Core

// Who is let in, and another device: with two QR codes where Engine is a box (#764), and with the PIN; and this computer is forgotten (#208).
Panel {
    id: p
    objectName: "pair-panel"
    visible: Ovcp.access === "full" || Ovcp.access === "readonly"
    height: col.height + 60
    title: Ovcp.access === "full" ? qsTr("Paired devices") : qsTr("Paired computers")
    accent: Rink.blue
    readonly property bool codes: LetIn.open && !!LetIn.link.qr
    readonly property bool joins: codes && !!LetIn.wifi.qr && LetIn.wifi.qr.length > 0
    property bool open: false
    onVisibleChanged: if (!visible && LetIn.open) LetIn.hide()
    Binding { target: Paired; property: "open"; value: p.open && Ovcp.access === "full" }

    component Way: Column {
        property alias head: title.text
        property alias says: text.text
        spacing: 8
        Txt { id: title; width: parent.width; px: 14; font.weight: Font.DemiBold; color: Rink.strong; wrapMode: Text.WordWrap; elide: Text.ElideNone }
        Txt { id: text; width: parent.width; px: 13; color: Rink.ink; wrapMode: Text.WordWrap; elide: Text.ElideNone }
    }

    Column {
        id: col
        width: parent.width; spacing: 12
        DeviceList { visible: Ovcp.access === "full" && Paired.list.length > 0; width: parent.width }
        Row { spacing: 8
            Btn { objectName: "pair-show"; visible: Ovcp.access === "full"; height: 32; text: !LetIn.open ? qsTr("Pair another device") : p.codes ? qsTr("Hide the codes") : LetIn.came ? qsTr("Done") : qsTr("Hide the PIN")
                  onClicked: LetIn.open ? LetIn.hide() : LetIn.show() }
            Btn { objectName: "pair-forget"; visible: Ovcp.paired && Ovcp.access === "readonly"; // else it is in the list
                  height: 32; text: qsTr("Forget this computer"); onClicked: Ovcp.unpair() } }
        Row {
            visible: LetIn.came !== ""
            spacing: 12
            Txt { objectName: "pair-came"; px: 18; font.weight: Font.DemiBold; color: Rink.ok; anchors.verticalCenter: parent.verticalCenter; text: qsTr("%1 is in").arg(LetIn.came) }
            Btn { objectName: "pair-more"; height: 32; text: qsTr("Let in one more"); onClicked: LetIn.show() }
        }
        // side by side, where there is room
        Flow {
            id: ways
            visible: LetIn.open && LetIn.came === "" && (p.codes || !!Ovcp.pin.minutes)
            width: parent.width; spacing: 24
            readonly property int n: 1 + (p.codes ? 1 : 0) + (p.joins ? 1 : 0)
            readonly property real each: Math.max(200, Math.floor((width - (n - 1) * spacing) / n))
            Way {
                visible: p.joins; width: ways.each
                head: qsTr("1. Join the Wi-Fi")
                says: qsTr("With the phone's camera. The Wi-Fi is %1.").arg(LetIn.wifi.name || "")
                QrCode { objectName: "pair-wifi-code"; rows: LetIn.wifi.qr || [] }
            }
            Way {
                visible: p.codes; width: ways.each
                head: p.joins ? qsTr("2. Let it in") : qsTr("Let it in")
                says: [qsTr("Good for %1 min, and for one device.").arg(LetIn.link.minutes || 0), LetIn.link.by ? qsTr("Made by %1.").arg(LetIn.link.by) : "",
                       LetIn.wifi.venue ? qsTr("The phone has to be on the Wi-Fi %1 first: Engine never gives away its password.").arg(LetIn.wifi.venue) : "",
                       LetIn.link.warns ? qsTr("It warns the first time, because Engine made its certificate itself: choose to see more, and to go on.") : ""].filter(s => s).join(" ")
                QrCode { objectName: "pair-code"; rows: LetIn.link.qr || [] }
                Txt { objectName: "pair-name"; width: parent.width; px: 13; color: Rink.ink; wrapMode: Text.WordWrap; elide: Text.ElideNone; text: qsTr("or open %1 on it and type the PIN").arg("ovdj.local") }
                Toggle { objectName: "pair-readonly"; on: LetIn.readonly; text: qsTr("View only"); onToggled: LetIn.readonly = !LetIn.readonly }
            }
            Way {
                visible: !!Ovcp.pin.minutes; width: ways.each
                head: p.codes ? qsTr("Or type this PIN on it") : ""
                says: !Ovcp.pin.pin ? qsTr("Pairing is closed after wrong PINs. A new PIN in %1 min.").arg(Ovcp.pin.minutes || 0)
                    : p.codes ? qsTr("For a computer, or a phone without a camera.") : qsTr("Type it on the new device within %1 min. It is good for one device.").arg(Ovcp.pin.minutes || 0)
                Txt { objectName: "pair-shown"; visible: !!Ovcp.pin.pin; px: 30; num: true; font.weight: Font.Bold; color: Rink.strong; text: Ovcp.pin.pin || "" }
            }
        }
        Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
              text: p.codes ? qsTr("Whoever is let in may do everything that this computer may, unless it is view only.") : qsTr("A computer, tablet or phone other than the one that runs Engine is let in once it has given the PIN.") }
    }
}
