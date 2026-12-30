import QtQuick
import QtQuick.Window
import Ovdj.Core

// A song is chosen for something, in a list over the page (#402, #453). It lies over the whole window but under the bar at the
// bottom, so that Pause, Stop music and Stop now work at the first press while it is open (#706, docs/gui-guide.md, 5). Not a
// modal Popup: that takes every press outside itself.
FocusScope {
    id: p
    property string name
    property string title
    /// Whether what asks is still seen: with its page the list goes too.
    property bool here: true
    signal picked(string clip)
    property bool shown: false
    property Item had: null
    function open() { had = Window.activeFocusItem; shown = true; forceActiveFocus() }
    function close() {
        if (!shown) return
        const mine = activeFocus
        shown = false
        if (mine && had && had.visible) had.forceActiveFocus()
        had = null
    }
    onHereChanged: if (!here) close()
    parent: Window.contentItem
    anchors.fill: parent; z: 100 // the bar has 101
    visible: shown
    Keys.onEscapePressed: close() // and the music plays on

    Rectangle { anchors.fill: parent; color: OvcpLook.bg; opacity: .6 }
    MouseArea { anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.AllButtons; onClicked: p.close(); onWheel: w => w.accepted = true }
    Rectangle {
        objectName: p.name + "-card"
        readonly property int free: p.height - 84 // the bar and the strip under it
        anchors.horizontalCenter: parent.horizontalCenter; y: (free - height) / 2
        width: Math.min(620, p.width - 80); height: Math.min(620, free - 40)
        radius: 12; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons }
        Item {
            anchors.fill: parent; anchors.margins: 18
            Txt { objectName: p.name + "-title"; width: parent.width - cancel.width - 10; height: 34; px: 18; font.weight: Font.Bold; color: Rink.strong; text: p.title }
            Btn { id: cancel; objectName: p.name + "-cancel"; anchors.right: parent.right; height: 34; size: 13; text: qsTr("Cancel"); onClicked: p.close() }
            Loader {
                anchors.fill: parent; anchors.topMargin: 46; active: p.shown
                sourceComponent: Component {
                    SongList {
                        name: p.name
                        hand: MouseArea { cursorShape: Qt.PointingHandCursor; onClicked: { p.picked(parent.song.clip); p.close() } }
                    }
                }
            }
        }
    }
}
