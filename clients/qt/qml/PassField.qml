import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// A Wi-Fi password, with Show and Hide (#641).
Field {
    id: f
    property bool shown: false
    maximumLength: 63
    rightPadding: eye.width + 20
    echoMode: shown ? TextInput.Normal : TextInput.Password
    inputMethodHints: Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase | Qt.ImhSensitiveData
    Txt { id: eye; objectName: f.objectName + "-show"; anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
          px: 14; color: Rink.mute; text: f.shown ? qsTr("Hide") : qsTr("Show"); Hit { onClicked: f.shown = !f.shown } }
}
