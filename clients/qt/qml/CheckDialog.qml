import QtQuick
import QtQuick.Controls
import Ovdj.Core

// What is open over the page of the check before a game (#401). Esc, Close and a click beside it close it, and the music plays on.
Item {
    id: box
    property string named
    property string title
    property string says
    property string under: ""
    property Component head: null
    default property alias rows: list.data
    readonly property real inner: panel.width - 40
    signal closed()
    onVisibleChanged: if (visible) shut.forceActiveFocus()
    Keys.onEscapePressed: closed()
    Rectangle { anchors.fill: parent; color: OvcpLook.bg; opacity: .6 }
    MouseArea { anchors.fill: parent; hoverEnabled: true; onClicked: box.closed(); onWheel: w => w.accepted = true }
    Rectangle {
        id: panel
        objectName: box.named
        anchors.centerIn: parent
        width: Math.min(700, box.width - 40); height: Math.min(box.height - 20, flick.y + list.height + foot.height + 20); radius: 12
        color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
        MouseArea { anchors.fill: parent }
        Txt { objectName: box.named + "-title"; x: 20; y: 18; height: 36; width: panel.width - 40 - top.width; px: 21; font.weight: Font.Bold; color: Rink.strong; text: box.title }
        Loader { id: top; anchors.right: parent.right; anchors.rightMargin: 20; y: 18; sourceComponent: box.head }
        Txt { id: intro; x: 20; y: 62; width: box.inner; px: 15; wrapMode: Text.WordWrap; elide: Text.ElideNone; text: box.says }
        Flickable {
            id: flick
            x: 20; y: intro.y + intro.height + 12; width: box.inner; height: panel.height - y - foot.height
            contentHeight: list.height; clip: true; boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: flick.contentHeight > flick.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
            Column { id: list; width: parent.width; spacing: 8 }
        }
        Item {
            id: foot
            anchors.bottom: parent.bottom; x: 20; width: box.inner; height: 72
            Txt { anchors.verticalCenter: parent.verticalCenter; width: parent.width - shut.width - 12; px: 13; color: Rink.mute; text: box.under }
            Btn { id: shut; objectName: box.named + "-close"; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Close"); onClicked: box.closed() }
        }
    }
}
