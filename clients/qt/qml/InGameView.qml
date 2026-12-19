import QtQuick
import RinkDJ.Core

// The big buttons for the game (DC-03, DC-04).
Item {
    id: v
    objectName: "view-in-game"
    readonly property real gap: 12

    NowPlaying { id: np; width: parent.width; height: 168 }

    Rectangle {
        id: rink
        anchors.top: np.bottom; anchors.topMargin: v.gap
        anchors.bottom: upnext.top; anchors.bottomMargin: v.gap
        width: parent.width
        radius: 48
        color: Rink.ice
        border.color: Rink.boards
        border.width: 3
        Grid {
            id: grid
            anchors.fill: parent
            anchors.margins: 18
            columns: 3
            spacing: v.gap
            readonly property int rows: Math.ceil((Engine.slotList.length + 1) / 3)
            readonly property real cw: (width - spacing * 2) / 3
            readonly property real ch: (height - spacing * (rows - 1)) / rows
            Repeater {
                model: Engine.slotList
                Pad {
                    required property var modelData
                    slot: modelData
                    teamName: modelData.team ? Engine.teams[modelData.team].name : ""
                    width: grid.cw; height: grid.ch
                }
            }
            Rectangle {
                objectName: "pad-fade"
                width: grid.cw; height: grid.ch
                radius: Rink.lcars ? 0 : Rink.radius
                color: Rink.padBg(Rink.danger)
                border.width: Rink.lcars ? 0 : 1
                border.color: Rink.mix(Rink.danger, Rink.bg, 0.45)
                Column {
                    anchors.fill: parent; anchors.margins: 12; spacing: 10
                    Row { spacing: 8
                        Icon { name: "fade"; size: 24; color: Rink.padInk(Rink.danger); anchors.verticalCenter: parent.verticalCenter }
                        Txt { text: qsTr("Fade out"); u: true; color: Rink.padInk(Rink.danger); px: 24; font.weight: Font.ExtraBold } }
                    Txt { width: parent.width; text: qsTr("Fades whatever plays over 3 s, then stops"); color: Rink.lcars ? Rink.onAcc : Rink.strong; wrapMode: Text.WordWrap }
                }
                Txt { anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 14; text: "Esc"; num: true; px: 11; color: Rink.lcars ? Rink.onAcc : Rink.mute }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: Engine.fade() }
            }
        }
        // the blue lines, in the gaps between the columns
        Repeater {
            model: 2
            Rectangle { z: -1; x: grid.x + (index + 1) * grid.cw + index * v.gap + v.gap / 2 - 3; y: 3; width: 6; height: rink.height - 6; color: Rink.rblue; opacity: 0.7 }
        }
    }

    Rectangle {
        id: upnext
        anchors.bottom: parent.bottom
        width: parent.width; height: 44
        radius: Rink.radius
        color: Rink.panel
        Txt {
            objectName: "upnext"
            anchors.left: parent.left; anchors.leftMargin: 16; anchors.verticalCenter: parent.verticalCenter
            width: parent.width - auto.width - 50
            u: true; px: 13
            text: {
                const n = Engine.now, out = []
                Engine.queue.forEach((q, i) => { if (q.st === "w" && !(n && n.kind === "queue" && n.i === i) && out.length < 3) out.push(q.t) })
                return qsTr("Queue up next: %1").arg(out.length ? out.join(" · ") : qsTr("empty"))
            }
        }
        Toggle { id: auto; objectName: "toggle-auto"; anchors.right: parent.right; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
                 on: Engine.autoAdvance; text: qsTr("Auto-advance"); onToggled: Engine.setAutoAdvance(!Engine.autoAdvance) }
    }
}
