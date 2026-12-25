import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// The mixer (#322), as a desk: a strip for each bus shown, side by side, and the master locked at the right: many buses scroll
// sideways, and it never does. A page of its own, or a window
// of its own for a second screen (`apart`); while it is there (`elsewhere`), the page says so.
Item {
    id: v
    objectName: apart ? "mixer-apart" : "view-mixer"
    property bool apart: false
    property bool elsewhere: false
    readonly property var mix: OvcpGame.mixer
    signal moved() // to its own window, or back
    property bool here: true // kept while another page is shown (#416)

    Txt { objectName: "mixer-rule"; visible: !v.elsewhere; height: 38; width: go.x - 12; px: 13; color: Rink.mute; text: qsTr("At 100 % a fader changes nothing. Down, it is quieter.") }
    Btn { id: go; objectName: v.apart ? "mixer-back" : "mixer-open"; visible: !v.elsewhere; anchors.right: parent.right
          text: v.apart ? qsTr("Back to the page") : qsTr("Open in its own window"); onClicked: v.moved() }
    Flickable {
        id: buses
        visible: !v.elsewhere
        objectName: "mixer-buses"
        readonly property bool more: contentWidth > width + 1
        y: 50; height: parent.height - y; width: parent.width - master.width - 29
        contentWidth: row.width; clip: true; boundsBehavior: Flickable.StopAtBounds; flickableDirection: Flickable.HorizontalFlick
        ScrollBar.horizontal: ScrollBar { objectName: "mixer-scroll"; policy: buses.more ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
        Row {
            id: row
            height: buses.height - (buses.more ? 16 : 0); spacing: 14
            Repeater {
                model: Rows { of: v.mix.strips.length }
                MixerStrip {
                    required property int index
                    readonly property var s: v.mix.strips[index] || ({ ch: -1, name: "", level: 1, muted: false, mutes: false, unmeasured: false })
                    height: row.height; ch: s.ch; name: s.name; level: s.level; muted: s.muted; mutes: s.mutes; unmeasured: s.unmeasured; hears: [s.ch]
                }
            }
        }
    }
    Rectangle { visible: !v.elsewhere; x: master.x - 15; y: buses.y; width: 1; height: buses.height; color: Rink.line }
    MixerStrip {
        id: master
        visible: !v.elsewhere
        anchors.right: parent.right; y: buses.y; height: row.height
        name: qsTr("Master"); level: v.mix.masters ? v.mix.master : 1; can: v.mix.masters
        hears: v.mix.strips.map(s => s.ch); unmeasured: v.mix.strips.some(s => s.unmeasured)
    }
    Column {
        visible: v.elsewhere; anchors.centerIn: parent; spacing: 16
        Txt { objectName: "mixer-is-out"; anchors.horizontalCenter: parent.horizontalCenter; px: 16; color: Rink.mute; text: qsTr("The mixer is in its own window.") }
        Btn { objectName: "mixer-return"; anchors.horizontalCenter: parent.horizontalCenter; text: qsTr("Bring it back here"); onClicked: v.moved() }
    }
}
