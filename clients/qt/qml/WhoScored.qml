import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// Who scored? (#402): a goal shortcut was pressed and players have songs of their own. A press on a number, or the number on the keys,
// plays that player's song; with nothing chosen within a second it is the team's.
Item {
    id: ask
    objectName: "who-scored"
    readonly property var a: OvcpGame.asking
    readonly property var players: a.players || []
    property string typed: ""
    visible: !!a.addr
    onVisibleChanged: typed = ""

    // the numbers that begin so
    function fits(p) { return typed === "" || String(p.number).startsWith(typed) }
    function type(t) {
        const all = players.filter(p => String(p.number).startsWith(typed + t))
        if (!all.length) return
        typed += t
        const it = all.find(p => String(p.number) === typed)
        if (it && all.length === 1) OvcpGame.scorer(it.number)
        else OvcpGame.holdAsking(it ? it.number : -1) // 1, and there is a 17 too
    }
    Keys.onPressed: e => {
        e.accepted = true
        if (e.key >= Qt.Key_0 && e.key <= Qt.Key_9) type(String(e.key - Qt.Key_0))
        else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { const it = players.find(p => String(p.number) === typed); OvcpGame.scorer(it ? it.number : -1) }
        else if (e.key === Qt.Key_Backspace) { typed = typed.slice(0, -1); OvcpGame.holdAsking(-1) }
        else if (e.key === Qt.Key_Escape) OvcpGame.dropAsking()
        else if (e.key >= Qt.Key_F1 && e.key <= Qt.Key_F8) OvcpGame.tapSlot(e.key - Qt.Key_F1)
        else e.accepted = false
    }

    // beside it: nothing is played
    Rectangle { anchors.fill: parent; color: "#0a171c"; opacity: .6 }
    MouseArea { anchors.fill: parent; hoverEnabled: true; onClicked: OvcpGame.dropAsking() }

    Rectangle {
        id: card
        anchors.centerIn: parent
        width: Math.min(parent.width - 80, 5 * 158 + 42); height: Math.min(parent.height - 80, all.y + grid.height + 20)
        radius: 14; color: OvcpLook.menu; border.width: 2; border.color: OvcpLook.line
        MouseArea { anchors.fill: parent }
        Row {
            id: head
            x: 21; y: 18; spacing: 12
            OvcpIcon { visible: !!ask.a.icon; name: ask.a.icon || "music"; size: 26; color: OvcpLook.text; anchors.verticalCenter: parent.verticalCenter }
            Text { objectName: "who-title"; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 24; font.weight: Font.Bold
                   text: qsTr("%1: who scored?").arg(ask.a.name || "") + (ask.typed ? "  " + ask.typed : "") }
        }
        OvcpPress {
            id: team
            objectName: "who-team"
            anchors.right: parent.right; anchors.rightMargin: 21; y: 13
            property string text: qsTr("The team's song")
            width: teamText.implicitWidth + 36; height: 44; radius: 9
            onTapped: OvcpGame.scorer(-1)
            Rectangle { anchors.fill: parent; radius: 9; color: OvcpLook.panel; border.width: 1.5; border.color: OvcpLook.acc; clip: true
                // the time that is left
                Rectangle { id: left; height: parent.height; radius: 9; color: OvcpLook.acc; opacity: .28 } }
            Text { id: teamText; anchors.centerIn: parent; text: team.text; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 17; font.weight: Font.DemiBold }
            NumberAnimation { id: runs; target: left; property: "width"; from: team.width; to: 0; duration: ask.a.wait || 0 }
            Connections { target: OvcpGame; function onAskingChanged() { if (OvcpGame.asking.addr) runs.restart(); else runs.stop() } }
        }
        Flickable {
            id: all
            x: 21; y: 72; width: parent.width - 42; height: parent.height - y - 20
            contentHeight: grid.height; clip: true; boundsBehavior: Flickable.StopAtBounds
            onMovementStarted: OvcpGame.holdAsking(-1)
            Flow {
                id: grid
                width: parent.width; spacing: 10
                Repeater {
                    model: ask.players
                    OvcpPress {
                        id: one
                        required property var modelData
                        objectName: "who-" + modelData.number
                        property string text: String(modelData.number)
                        width: Math.floor((grid.width - 40) / 5); height: 84; radius: 10
                        opacity: ask.fits(modelData) ? 1 : .3
                        onTapped: OvcpGame.scorer(modelData.number)
                        Rectangle { anchors.fill: parent; radius: 10; color: OvcpLook.panel; border.width: 1.5; border.color: OvcpLook.line }
                        Text { x: 12; y: 6; text: one.text; color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 32; font.weight: Font.Bold }
                        Text { objectName: one.objectName + "-says"; x: 12; y: 50; width: parent.width - 20; elide: Text.ElideRight; textFormat: Text.PlainText; color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 15
                               text: one.modelData.name || one.modelData.title }
                    }
                }
            }
        }
    }
}
