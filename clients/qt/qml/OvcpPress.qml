import QtQuick
import Ovdj.Core

// What every pressable element of the OVCP In-game screen has (DC-26, DC-29): a tap goes to the element itself and
// nothing inside it, a press scales it a little, a refused press flashes red, and a press with no reply in 3 s shows
// "Not delivered · press again" until it is pressed again or its state changes.
Item {
    id: press
    /// The key of the press's "not delivered" mark (also "<key>#lane" for buttons that send one per lane).
    property string key: ""
    property real radius: 13
    /// So far outside its edge a press still counts, for one that is small.
    property int reach: 0
    readonly property bool undelivered: key !== "" && OvcpGame.undelivered.some(k => k === key || k.startsWith(key + "#"))
    /// In the way of nothing: also what lies over the page (Who scored?) lets its press through (docs/gui-guide.md, 5).
    readonly property bool live: true
    signal tapped()
    property alias pressed: area.pressed
    /// Held for half a second it is lifted, to be moved (#1027): then it follows the hand until it is put down, and is not tapped. Where it is
    /// not to be (`lifts`), or while a hold of it does something (`holding`), a long press is a press as any other; slid off, it is taken back.
    property bool lifts: false
    property bool holding: false
    signal lifted(real x, real y)
    signal carried(real x, real y)
    signal put(bool there)
    // Return presses the one that Tab has come to; Space is the music's
    property bool tabs: true
    activeFocusOnTab: tabs
    Keys.onReturnPressed: e => { if (!e.isAutoRepeat) tapped() }
    Keys.onEnterPressed: e => { if (!e.isAutoRepeat) tapped() }
    Rectangle { anchors.fill: parent; anchors.margins: -4; z: 11; visible: press.activeFocus; radius: press.radius + 4; color: "transparent"; border.color: OvcpLook.acc; border.width: 3 }
    scale: area.pressed ? 0.98 : 1
    Behavior on scale { NumberAnimation { duration: 80 } }

    MouseArea { id: area; anchors.fill: parent; anchors.margins: -press.reach; z: 10; cursorShape: Qt.PointingHandCursor
        property bool up: false
        preventStealing: up
        onPressed: { up = false; if (press.lifts) wait.restart() }
        onPositionChanged: m => { if (up) press.carried(m.x - press.reach, m.y - press.reach) }
        onReleased: { wait.stop(); if (up) press.put(true) }
        onCanceled: { wait.stop(); if (up) press.put(false); up = false }
        onClicked: { if (!up) press.tapped(); up = false }
        Timer { id: wait; interval: 500; onTriggered: if (area.containsPress && press.lifts && !press.holding) { area.up = true; press.lifted(area.mouseX - press.reach, area.mouseY - press.reach) } }
    }

    Rectangle {
        id: flashRing
        anchors.fill: parent; z: 9; radius: press.radius
        color: "transparent"; border.color: OvcpLook.danger; border.width: 3; opacity: 0
        SequentialAnimation on opacity { id: flashAnim; running: false
            NumberAnimation { to: 1; duration: 150 } NumberAnimation { to: 0; duration: 350 } }
    }
    Connections { target: OvcpGame; function onRefused(k) { if (k === press.key) flashAnim.restart() } }

    Rectangle {
        objectName: press.objectName ? press.objectName + "-undelivered" : ""
        visible: press.undelivered
        anchors.fill: parent; z: 9; radius: press.radius
        color: "transparent"; border.color: OvcpLook.danger; border.width: 3
        Rectangle {
            anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
            anchors.margins: 6; anchors.bottomMargin: 4
            height: 16; radius: 4; color: OvcpLook.danger
            Text { anchors.centerIn: parent; width: parent.width - 8; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
                   text: qsTr("Not delivered · press again"); color: "white"; font.family: OvcpLook.font; font.pixelSize: 11; font.weight: Font.Bold }
        }
    }
}
