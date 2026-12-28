import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// Someone else (#453): everyone on the card, for the interruption. A press plays the entrance over what plays, and this goes away.
Item {
    id: v
    objectName: "someone-else"
    property bool shown: false
    signal closed()
    visible: shown
    readonly property bool there: OvcpGame.card.count !== undefined
    onThereChanged: if (!there && shown) closed() // another game type was loaded
    Rectangle { anchors.fill: parent; color: OvcpLook.bg; opacity: .6 }
    MouseArea { anchors.fill: parent; hoverEnabled: true; onClicked: v.closed(); onWheel: w => w.accepted = true }
    Rectangle {
        id: box
        readonly property int across: width > 700 ? 4 : 3
        readonly property real cell: Math.floor((width - 40 - (across - 1) * 12) / across)
        anchors.centerIn: parent
        width: Math.min(866, parent.width - 80); height: Math.min(parent.height - 40, 86 + grid.height + 18); radius: 12; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line
        MouseArea { anchors.fill: parent }
        Text { x: 20; y: 18; text: qsTr("Someone else"); color: OvcpLook.text; font.family: OvcpLook.font; font.pixelSize: 22; font.weight: Font.Bold }
        Text { objectName: "someone-note"; x: 20; y: 50; text: (OvcpGame.card.people || []).length ? OvcpGame.listening ? qsTr("A press is heard in the headphones only.") : qsTr("A press cuts in at once, over what plays.") : qsTr("There is nobody on the card yet: add them in Set list, under Card."); color: OvcpLook.mute; font.family: OvcpLook.font; font.pixelSize: 15 }
        Btn { objectName: "someone-close"; anchors.right: parent.right; anchors.rightMargin: 20; y: 18; height: 44; text: qsTr("Close"); onClicked: v.closed() }
        Flickable {
            x: 20; y: 86; width: parent.width - 40; height: parent.height - y - 16; contentHeight: grid.height; clip: true; boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: parent.contentHeight > parent.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
            Flow {
                id: grid
                width: parent.width; spacing: 12
                Repeater {
                    model: OvcpGame.card.people || []
                    OvcpPress {
                        id: p
                        required property var modelData
                        readonly property bool sounds: modelData.st === "playing"
                        objectName: "someone-" + modelData.addr
                        key: "pad:" + modelData.addr
                        property string text: modelData.name
                        width: box.cell; height: 140
                        onTapped: { OvcpGame.tapPad(modelData.addr); if (!OvcpGame.listening) v.closed() }
                        Rectangle { anchors.fill: parent; radius: 13; color: OvcpLook.panel }
                        OvcpCover { visible: AppSettings.covers && p.modelData.clip !== ""; x: parent.width - width - 1.5; y: 1.5; side: 137; radius: 11; soft: OvcpLook.light ? "corner" : "left"; song: p.modelData.clip }
                        Rectangle { anchors.fill: parent; radius: 13; color: "transparent"; border.width: p.sounds ? 2 : 1.5; border.color: p.sounds ? OvcpLook.home : OvcpLook.line }
                        OvcpIcon { x: 13; y: 11; name: p.modelData.icon; size: 26; color: OvcpLook.tok(p.modelData.color) }
                        Column {
                            x: 13; width: parent.width - 24; anchors.bottom: parent.bottom; anchors.bottomMargin: 10; spacing: 1
                            Text { objectName: p.objectName + "-state"; width: parent.width; elide: Text.ElideRight; text: p.modelData.label || (p.modelData.match || qsTr("In no match")).toUpperCase(); color: p.modelData.gone ? OvcpLook.yellow : p.modelData.label ? OvcpLook.home : OvcpLook.mute
                                   style: Text.Outline; styleColor: Qt.alpha(OvcpLook.panel, .7); font.family: OvcpLook.font; font.pixelSize: 12; font.weight: Font.Bold; font.letterSpacing: 1 }
                            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: p.modelData.name; color: p.modelData.st === "empty" ? OvcpLook.emptyName : OvcpLook.text; style: Text.Outline; styleColor: Qt.alpha(OvcpLook.panel, .7)
                                   font.family: OvcpLook.font; font.pixelSize: 21; font.weight: Font.Bold }
                            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: p.modelData.title; color: OvcpLook.mute; style: Text.Outline; styleColor: Qt.alpha(OvcpLook.panel, .7); font.family: OvcpLook.font; font.pixelSize: 14 }
                        }
                    }
                }
            }
        }
    }
}
