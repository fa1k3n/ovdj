import QtQuick
import QtQuick.Layouts
import Ovdj.Core

// Setup › OV DJ Engine › Health (#737): how the computer, the sound, the network and the game are, for the last hour or this game.
// EngineHealth has the numbers and the words; what the computer cannot say is not here.
Column {
    id: h
    objectName: "health"
    property bool open: false
    readonly property var g: EngineHealth.graphs
    readonly property int across: width >= 1000 ? 3 : width >= 640 ? 2 : 1
    spacing: 8
    Binding { target: EngineHealth; property: "open"; value: h.open }
    component Head: Txt { px: 13; font.weight: Font.DemiBold; color: Rink.mute; topPadding: 6 }
    component Three: GridLayout { width: h.width; columns: h.across; columnSpacing: 12; rowSpacing: 12 }
    component Graph: HealthCard {
        id: card
        property string is
        property bool bars: false
        readonly property var of: h.g[is] || ({})
        objectName: "health-" + is
        visible: !!h.g[is]
        value: of.value || ""; unit: of.unit || ""
        HealthGraph { objectName: "health-graph-" + card.is; width: parent.width; height: 142; of: card.of; bars: card.bars }
    }
    Txt { objectName: "health-why"; visible: !EngineHealth.there; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 15; color: Rink.mute; text: EngineHealth.why }
    Rectangle {
        id: line
        readonly property var said: EngineHealth.top
        readonly property color tone: said.is === "ok" ? Rink.ok : said.is === "warn" ? Rink.warn : Rink.danger
        visible: EngineHealth.there
        width: parent.width; height: words.height + 24; radius: Rink.radius; color: Rink.panel; border.width: 1; border.color: Rink.line
        Rectangle { x: 1; anchors.verticalCenter: parent.verticalCenter; width: 5; height: parent.height - 2 * Math.min(8, Rink.radius); radius: 2.5; color: line.tone }
        CheckMark { objectName: "health-mark"; x: 20; anchors.verticalCenter: parent.verticalCenter; size: 28; is: line.said.is || "ok"; color: line.tone }
        Column {
            id: words
            x: 62; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 78
            Txt { objectName: "health-title"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 18; font.weight: Font.Bold; color: Rink.strong; text: line.said.title || "" }
            Txt { objectName: "health-text"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14; color: Rink.mute; text: line.said.text || "" }
        }
    }
    Head { visible: EngineHealth.there; text: qsTr("The computer") }
    Three {
        visible: EngineHealth.there
        Graph { is: "temp"; title: qsTr("Temperature") }
        Graph { is: "cpu"; title: qsTr("Processor") }
        HealthCard {
            objectName: "health-uses"; title: qsTr("What uses it"); visible: rows.count > 0
            Repeater { id: rows; model: EngineHealth.uses; HealthRow { required property var modelData; objectName: "health-" + modelData.is; height: 23; of: modelData } }
        }
    }
    Head { visible: EngineHealth.there; text: qsTr("Sound") }
    Three {
        visible: EngineHealth.there
        Graph { is: "dropouts"; bars: true; title: qsTr("Dropouts a minute") }
        Graph { is: "press"; title: qsTr("From a press to sound") }
        HealthCard {
            objectName: "health-outputs"; title: qsTr("Outputs"); note: EngineHealth.outputs.note || ""
            Repeater { model: EngineHealth.outputs.rows || []; HealthRow { required property var modelData; required property int index; objectName: "health-output-" + index; of: modelData } }
        }
    }
    Head { visible: EngineHealth.there; text: qsTr("Network and game") }
    Three {
        visible: EngineHealth.there
        HealthCard {
            objectName: "health-devices"; title: qsTr("Devices"); value: EngineHealth.devices.length
            Repeater { model: EngineHealth.devices; HealthRow { required property var modelData; required property int index; objectName: "health-device-" + index; nameWidth: 104; of: modelData } }
        }
        HealthCard {
            id: wifi
            readonly property var w: EngineHealth.wifi
            objectName: "health-wifi"; visible: !!w.title; title: w.title || ""; value: w.value || ""; note: w.note || ""
            Repeater { model: wifi.w.rows || []; HealthRow { required property var modelData; required property int index; objectName: "health-wifi-" + index; of: modelData } }
        }
        Graph { is: "site"; title: qsTr("How old the live data is") }
    }
}
