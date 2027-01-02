import QtQuick
import Ovdj.Core

// A lane was dropped in the bin (#170): over the page, whether it is to go. Keep has the focus; Esc and a click beside the
// question keep it too, and Esc then does not stop the music.
Item {
    id: ask
    property string addr
    readonly property var lane: OvcpViews.lanes.find(l => l.addr === addr) || null
    readonly property int songs: lane ? lane.mixes.reduce((n, m) => n + m.songs.length, 0) : 0
    signal closed()
    function open(a) { addr = a; keep.forceActiveFocus() }
    function close() { addr = ""; closed() }
    visible: !!lane
    function gone() { if (!lane && addr) close() }
    onLaneChanged: Qt.callLater(gone) // another device removed it; after the change, as it goes by `addr` too (#974)
    Keys.onEscapePressed: close()
    Rectangle { anchors.fill: parent; color: OvcpLook.bg; opacity: .6 }
    MouseArea { anchors.fill: parent; hoverEnabled: true; onClicked: ask.close(); onWheel: w => w.accepted = true }
    Rectangle {
        anchors.centerIn: parent
        width: Math.max(360, Math.min(520, title.implicitWidth + 48)); height: 158; radius: 12
        color: OvcpLook.panel; border.width: 1; border.color: OvcpLook.line
        MouseArea { anchors.fill: parent }
        Txt { id: title; objectName: "lane-remove-title"; x: 24; y: 22; width: parent.width - 48; px: 19; font.weight: Font.Bold; color: Rink.strong
              text: qsTr("Remove the lane %1?").arg(ask.lane ? ask.lane.name : "") }
        Txt { objectName: "lane-remove-note"; x: 24; y: 54; px: 14; color: Rink.mute
              text: ask.songs === 0 ? qsTr("It has no songs.") : ask.songs === 1 ? qsTr("Its song goes with it, but stays in Media.") : qsTr("Its %1 songs go with it, but stay in Media.").arg(ask.songs) }
        Row {
            anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 20; spacing: 10
            Btn { id: keep; objectName: "lane-remove-no"; text: qsTr("Keep it"); onClicked: ask.close() }
            Btn { objectName: "lane-remove-yes"; kind: "red"; text: qsTr("Remove"); onClicked: { GameTypes.removePad(ask.addr); ask.close() } }
        }
    }
}
