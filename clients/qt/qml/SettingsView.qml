import QtQuick
import RinkDJ.Core

// Where the engine is, the skin, cover art, and the photo credits (DC-02, DC-10, DC-11, DC-12).
Item {
    id: v
    objectName: "view-settings"
    Column {
        width: Math.min(parent.width, 820)
        spacing: 14
        Panel {
            width: parent.width; height: 170
            title: qsTr("Engine")
            accent: Rink.blue
            Column {
                width: parent.width; spacing: 10
                Row { width: parent.width; spacing: 8
                    Field { id: url; objectName: "engine-url"; width: parent.width - connectBtn.width - 8; text: AppSettings.engineUrl; onAccepted: connectBtn.clicked() }
                    Btn { id: connectBtn; objectName: "btn-connect"; height: 40; kind: "acc"; text: qsTr("Connect")
                          onClicked: {
                              const before = AppSettings.engineUrl
                              AppSettings.engineUrl = url.text
                              if (AppSettings.engineUrl === before && url.text.trim() !== "" && !Engine.connected) Engine.toast(qsTr("Trying again…"))
                              url.text = AppSettings.engineUrl
                          } } }
                Txt { objectName: "engine-status"; px: 13; color: Engine.connected ? Rink.ok : Rink.warn
                      text: Engine.connected ? qsTr("Connected to %1 · engine %2").arg(Engine.url).arg(Engine.engineVersion)
                                             : qsTr("Connecting to %1 …").arg(Engine.url) }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("A host name such as nuc.local is enough; the port 7878 and /ws are added.") }
            }
        }
        Panel {
            width: parent.width; height: 150
            title: qsTr("Look")
            accent: Rink.pause
            Column {
                spacing: 14
                Row { spacing: 8
                    Repeater {
                        model: [["lcars", qsTr("LCARS")], ["solarized-dark", qsTr("Solarized Dark")], ["solarized-light", qsTr("Solarized Light")]]
                        Btn { required property var modelData
                              objectName: "skin-" + modelData[0]; text: modelData[1]
                              kind: AppSettings.skin === modelData[0] ? "acc" : ""
                              onClicked: AppSettings.skin = modelData[0] } } }
                Toggle { objectName: "toggle-covers"; on: AppSettings.covers; text: qsTr("Cover art"); onToggled: AppSettings.covers = !AppSettings.covers }
            }
        }
        Panel {
            width: parent.width; height: 250
            title: qsTr("Photo credits")
            accent: Rink.away
            Column {
                width: parent.width; spacing: 4
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("The slot photos come from Wikimedia Commons, resized and toned to each slot's colour, under the licences below.") }
                Repeater {
                    model: [
                        [qsTr("Home goal"), "240112-F-XS730-1006.jpg", "Trevor Cokley (U.S. Air Force Academy)", qsTr("public domain")],
                        [qsTr("Away goal"), "Empty net goal (3376907373).jpg", "mark6mauno", "CC BY 2.0"],
                        [qsTr("Pause music"), "Opening faceoff (458097127).jpg", "mark6mauno", "CC BY-SA 2.0"],
                        [qsTr("Penalty"), "Mora IK vs Leksand in Stockholm 2013-01-05 10.jpg", "Arild Vågen", "CC BY-SA 3.0"],
                        [qsTr("Power play"), "NCAA Hockey- Sacred Heart University at Army (8200644031).jpg", "Tommy Gilligan (U.S. Army)", qsTr("public domain")],
                        [qsTr("Intermission"), "2015 C1C - Ice resurfacer at VTB Ice Palace.JPG", "Voltmetro", "CC0"]
                    ]
                    Txt { required property var modelData
                          width: parent.width; px: 12
                          text: modelData[0] + ": “" + modelData[1] + "” by " + modelData[2] + " · " + modelData[3] }
                }
            }
        }
        Txt { text: qsTr("RinkDJ %1 · GPL-3.0").arg(Qt.application.version); px: 12; color: Rink.mute }
    }
}
