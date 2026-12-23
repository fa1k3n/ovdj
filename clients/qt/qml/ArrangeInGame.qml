import QtQuick
import Puckspin.Core

// In-game is arranged (#123, `design/ux/123-arrange.png`): over the song that plays what to do and how to end it, and over
// the shortcuts and buttons a block for each. Dragged it moves, onto another they trade places, and by its corner it is
// resized; a dashed frame shows where it will be. Nothing here plays: the blocks are above what they stand for.
Item {
    id: v
    objectName: "arrange"
    property real under // how far below its top the shortcuts begin
    property real cellW
    property real cellH
    property var blocks: ({})
    readonly property var names: ({"announce": qsTr("Announce"), "handover": qsTr("Hand over"), "stop": qsTr("Stop music"), "stopnow": qsTr("Stop now"), "sounds": qsTr("Sound effects")})

    // no press goes through to what is behind
    MouseArea { anchors.fill: parent; hoverEnabled: true; onWheel: (w) => w.accepted = true }
    Rectangle { anchors.fill: parent; color: RcpLook.bg; radius: 13 }

    component Choice: Rectangle {
        id: c
        property string text
        property bool main: false
        signal clicked()
        width: ct.implicitWidth + 36; height: 40; radius: 10
        color: main ? RcpLook.acc : RcpLook.panel; border.color: main ? RcpLook.acc : RcpLook.line; border.width: 1.5
        Text { id: ct; anchors.centerIn: parent; text: c.text; color: c.main ? RcpLook.onacc : RcpLook.text; font.family: RcpLook.font; font.pixelSize: 16; font.weight: Font.DemiBold }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: c.clicked() }
    }

    Rectangle {
        width: parent.width; height: 96; radius: 13; color: RcpLook.panel; border.color: RcpLook.acc; border.width: 1.5
        Column {
            x: 20; width: parent.width - choices.width - 50; anchors.verticalCenter: parent.verticalCenter; spacing: 3
            Text { text: qsTr("Arrange In-game"); color: RcpLook.text; font.family: RcpLook.font; font.pixelSize: 23; font.weight: Font.Bold }
            Text { width: parent.width; wrapMode: Text.WordWrap; text: qsTr("Drag to move, or onto another to trade places. Pull a corner to resize."); color: RcpLook.mute; font.family: RcpLook.font; font.pixelSize: 15 }
        }
        Row {
            id: choices
            anchors.right: parent.right; anchors.rightMargin: 18; anchors.verticalCenter: parent.verticalCenter; spacing: 10
            Choice { objectName: "arrange-standard"; text: qsTr("Standard layout"); onClicked: GameTypes.arrangeStandard() }
            Choice { objectName: "arrange-cancel"; text: qsTr("Cancel"); onClicked: GameTypes.arrangeDone(false) }
            Choice { objectName: "arrange-done"; main: true; text: qsTr("Done"); onClicked: GameTypes.arrangeDone(true) }
        }
    }

    Item {
        id: floor
        y: v.under; width: parent.width; height: parent.height - y
        Repeater {
            model: Object.keys(v.blocks)
            Item {
                id: b
                required property string modelData
                readonly property var at: v.blocks[modelData] || ({x: 0, y: 0, w: 1, h: 1})
                readonly property var lane: RcpViews.lanes.find(l => l.addr === modelData)
                readonly property bool shortcut: !!lane
                property string text: v.names[modelData] || (lane ? lane.name : "")
                // where it is held, and where it would be if it were let go now
                property real dx: 0
                property real dy: 0
                property bool sizing: false
                readonly property bool held: move.drag || size.drag
                readonly property rect to: !held ? Qt.rect(at.x, at.y, at.w, at.h)
                    : sizing ? GameTypes.blockResizedTo(modelData, Math.round(at.w + dx / v.cellW), Math.round(at.h + dy / v.cellH))
                    : GameTypes.blockMovedTo(modelData, Math.round(at.x + dx / v.cellW), Math.round(at.y + dy / v.cellH))
                z: held ? 5 : 1

                Rectangle { // where it goes
                    visible: b.held
                    x: b.to.x * v.cellW; y: b.to.y * v.cellH; width: b.to.width * v.cellW - 12; height: b.to.height * v.cellH - 12
                    radius: 13; color: Qt.alpha(RcpLook.acc, .1); border.color: RcpLook.acc; border.width: 2
                }
                Rectangle {
                    objectName: "arrange-" + b.modelData
                    property string text: b.text
                    x: b.at.x * v.cellW + (b.sizing ? 0 : b.dx); y: b.at.y * v.cellH + (b.sizing ? 0 : b.dy)
                    width: Math.max(40, b.at.w * v.cellW - 12 + (b.sizing ? b.dx : 0)); height: Math.max(30, b.at.h * v.cellH - 12 + (b.sizing ? b.dy : 0))
                    radius: 13; opacity: b.held ? .92 : 1
                    color: b.modelData === "announce" ? RcpLook.annBottom : Qt.alpha(RcpLook.panel, 1)
                    border.width: 1.5
                    border.color: b.held || b.modelData === "announce" ? RcpLook.acc : b.modelData === "stopnow" ? RcpLook.danger : RcpLook.line
                    Text {
                        anchors.fill: parent; anchors.margins: 12
                        horizontalAlignment: b.shortcut ? Text.AlignLeft : Text.AlignHCenter; verticalAlignment: b.shortcut ? Text.AlignBottom : Text.AlignVCenter
                        text: b.text; textFormat: Text.PlainText; elide: Text.ElideRight; color: b.modelData === "stopnow" ? RcpLook.stopnow : RcpLook.text
                        font.family: RcpLook.font; font.pixelSize: 20; font.weight: Font.Bold
                    }
                    MouseArea {
                        id: move
                        property bool drag: false
                        property point from
                        anchors.fill: parent; cursorShape: drag ? Qt.ClosedHandCursor : Qt.OpenHandCursor; preventStealing: true
                        onPressed: (m) => { from = mapToItem(floor, m.x, m.y); b.sizing = false; drag = true }
                        onPositionChanged: (m) => { if (!drag) return; const p = mapToItem(floor, m.x, m.y); b.dx = p.x - from.x; b.dy = p.y - from.y }
                        onCanceled: { drag = false; b.dx = 0; b.dy = 0 }
                        onReleased: { const t = Qt.point(Math.round(b.at.x + b.dx / v.cellW), Math.round(b.at.y + b.dy / v.cellH)), moved = b.dx || b.dy
                                      drag = false; b.dx = 0; b.dy = 0; if (moved) GameTypes.moveBlock(b.modelData, t.x, t.y) }
                    }
                    Item { // its corner
                        objectName: "arrange-" + b.modelData + "-size"
                        anchors.right: parent.right; anchors.bottom: parent.bottom; width: 30; height: 30
                        Rectangle { anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 6; width: 14; height: 3; radius: 1.5; color: RcpLook.acc }
                        Rectangle { anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 6; width: 3; height: 14; radius: 1.5; color: RcpLook.acc }
                        MouseArea {
                            id: size
                            property bool drag: false
                            property point from
                            anchors.fill: parent; cursorShape: Qt.SizeFDiagCursor; preventStealing: true
                            onPressed: (m) => { from = mapToItem(floor, m.x, m.y); b.sizing = true; drag = true }
                            onPositionChanged: (m) => { if (!drag) return; const p = mapToItem(floor, m.x, m.y); b.dx = p.x - from.x; b.dy = p.y - from.y }
                            onCanceled: { drag = false; b.dx = 0; b.dy = 0 }
                            onReleased: { const w = Math.round(b.at.w + b.dx / v.cellW), h = Math.round(b.at.h + b.dy / v.cellH), moved = b.dx || b.dy
                                          drag = false; b.dx = 0; b.dy = 0; if (moved) GameTypes.resizeBlock(b.modelData, w, h) }
                        }
                    }
                }
            }
        }
    }
}
