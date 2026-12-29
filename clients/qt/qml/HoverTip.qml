import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// What the button or switch under the mouse does, as that of the headphones says it.
ToolTip {
    id: tip
    property bool shown: false
    visible: shown; delay: 300; x: 0; y: parent ? parent.height + 6 : 0; padding: 8 // no parent while its page is built or goes (#416)
    contentItem: Txt { objectName: tip.objectName; text: tip.text; px: 13; color: Rink.strong }
    background: Rectangle { radius: 8; color: OvcpLook.bg; border.width: 1; border.color: OvcpLook.line }
}
