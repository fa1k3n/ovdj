import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// One choice of many as a drop-down (#434): the field shows the one chosen, a press opens the list. Up, Down, Enter and Esc
// work as in any other. `options` is a list of [value, text]; in the list each is called objectName-value.
ComboBox {
    id: c
    property var options: []
    property string at
    signal chosen(string value)

    readonly property int place: options.findIndex(o => o[0] === at)
    model: options.map(o => o[1])
    // the texts change with the language and the choice from elsewhere: the place is set again after both, when the list is made
    function settle() { currentIndex = place }
    onPlaceChanged: Qt.callLater(settle)
    onModelChanged: Qt.callLater(settle)
    Component.onCompleted: settle()
    onActivated: (i) => { if (c.options[i]) c.chosen(c.options[i][0]) } // Enter with nothing pointed at is -1 (#1011)

    implicitWidth: 280; implicitHeight: 40
    font.family: Rink.font; font.pixelSize: 15
    readonly property string text: place >= 0 ? options[place][1] : ""
    displayText: text
    contentItem: Txt { leftPadding: 12; rightPadding: 34; text: c.text; px: 15; color: Rink.strong; verticalAlignment: Text.AlignVCenter }
    indicator: Txt { x: c.width - width - 14; height: c.height; text: "▾"; px: 15; color: Rink.mute; verticalAlignment: Text.AlignVCenter }
    background: Rectangle { radius: Rink.radius; color: c.hovered && !c.popup.visible ? Rink.line : Rink.panel2; border.color: c.activeFocus || c.popup.visible ? Rink.acc : Rink.line; border.width: c.activeFocus || c.popup.visible ? 2 : 1 }
    delegate: ItemDelegate {
        id: one
        required property int index
        readonly property string value: c.options[index] ? c.options[index][0] : ""
        objectName: c.objectName + "-" + (value || "default")
        text: c.options[index] ? c.options[index][1] : ""
        width: ListView.view ? ListView.view.width : c.width; height: 38
        highlighted: c.highlightedIndex === index
        contentItem: Txt { leftPadding: 4; text: one.text; px: 15; color: Rink.strong; font.weight: one.index === c.place ? Font.Bold : Font.Normal; verticalAlignment: Text.AlignVCenter }
        background: Rectangle { radius: 7; color: one.highlighted || one.hovered ? Rink.mix(Rink.acc, Rink.panel, .3) : "transparent" }
    }
    popup: Popup {
        y: c.height + 4; width: c.width; padding: 6
        implicitHeight: Math.min(contentItem.implicitHeight + 12, 320)
        background: Rectangle { radius: 10; color: OvcpLook.menu; border.width: 1; border.color: OvcpLook.line }
        contentItem: ListView { clip: true; implicitHeight: contentHeight; model: c.delegateModel; currentIndex: c.highlightedIndex; boundsBehavior: Flickable.StopAtBounds }
    }
}
