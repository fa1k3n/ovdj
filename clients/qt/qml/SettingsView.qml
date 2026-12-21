import QtQuick
import RinkDJ.Core

// Where the engine is, the Spotify login, the Stream Deck, the skin, cover art, pad text, and the photo credits (DC-02, DC-10, DC-11, DC-12, DC-32, SP-03, SP-05, SD-12).
Item {
    id: v
    objectName: "view-settings"
    readonly property var sp: Engine.spotify
    // this client pressed Log in: open the sign-in page when the engine gives it
    property bool wantLogin: false
    Connections {
        target: Engine
        function onSpotifyChanged() {
            if (v.wantLogin && v.sp.state === "login" && v.sp.url) { v.wantLogin = false; Util.openUrl(v.sp.url) }
            if (v.sp.state !== "login") paste.text = ""
        }
    }
    Flickable {
    anchors.fill: parent
    contentHeight: col.height
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    Column {
        id: col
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
            width: parent.width; height: spCol.height + 60
            title: qsTr("Spotify")
            accent: Rink.ok
            Column {
                id: spCol
                width: parent.width; spacing: 10
                Txt { objectName: "spotify-status"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 14
                      color: v.sp.state === "ready" ? Rink.ok : v.sp.state === "error" ? Rink.warn : Rink.ink
                      text: {
                          const sim = v.sp.sim ? " " + qsTr("(simulated)") : ""
                          switch (v.sp.state) {
                          case "ready": return qsTr("Logged in as %1").arg(v.sp.user || "?") + sim
                          case "login": return qsTr("Sign in to Spotify in the browser that opened.") + sim
                          case "connecting": return qsTr("Connecting to Spotify …") + sim
                          case "error": return (v.sp.text || qsTr("Spotify failed")) + sim
                          case "off": return v.sp.text || qsTr("This engine is built without Spotify")
                          case "out": return qsTr("Not logged in. The engine plays Spotify itself and needs Spotify Premium.") + sim
                          default: return Engine.connected ? qsTr("The engine does not know Spotify; update it") : qsTr("Not connected to the engine")
                          } } }
                Row { spacing: 8
                    visible: v.sp.state !== undefined && v.sp.state !== "off"
                    Btn { objectName: "spotify-login"; kind: "acc"; icon: "play"
                          visible: v.sp.state !== "ready"
                          text: v.sp.state === "login" ? qsTr("Open the sign-in page again") : qsTr("Log in")
                          onClicked: { if (v.sp.state === "login" && v.sp.url) Util.openUrl(v.sp.url); else { v.wantLogin = true; Engine.spotifyLogin() } } }
                    Btn { objectName: "spotify-logout"; visible: v.sp.state === "ready"; text: qsTr("Log out"); onClicked: Engine.spotifyLogout() } }
                Column {
                    width: parent.width; spacing: 6
                    visible: v.sp.state === "login"
                    Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                          text: qsTr("When the browser runs on another computer than both RinkDJ and the engine, it ends up at a page that does not load. Copy its address (it starts with %1) and paste it here.").arg(v.sp.redirect || "http://127.0.0.1:8898/login") }
                    Row { width: parent.width; spacing: 8
                        Field { id: paste; objectName: "spotify-paste"; width: parent.width - pasteBtn.width - 8; placeholderText: (v.sp.redirect || "") + "?code=…"; onAccepted: pasteBtn.clicked() }
                        Btn { id: pasteBtn; objectName: "spotify-paste-done"; height: 40; text: qsTr("Done"); enabled: paste.text.trim() !== ""
                              onClicked: Engine.spotifyCode(paste.text) } } }
            }
        }
        Panel {
            width: parent.width; height: deckCol.height + 60
            title: qsTr("Stream Deck")
            accent: Rink.home
            Column {
                id: deckCol
                width: parent.width; spacing: 10
                Toggle { objectName: "toggle-deck"; on: AppSettings.deck; text: qsTr("Stream Deck"); onToggled: AppSettings.deck = !AppSettings.deck }
                Txt { objectName: "deck-helper-status"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13
                      color: !AppSettings.deck ? Rink.mute : DeckHelper.error ? Rink.warn : DeckHelper.rcpConnected ? Rink.ok : Rink.ink
                      text: {
                          if (!AppSettings.deck) return qsTr("Off")
                          if (DeckHelper.error) return DeckHelper.error
                          if (!DeckHelper.running) return qsTr("Starting …")
                          if (!DeckHelper.rcpConnected) return qsTr("Connecting …")
                          return DeckHelper.deckConnected ? qsTr("Connected · Stream Deck ready") : qsTr("Connected · no Stream Deck plugged in")
                      } }
                Row { spacing: 8
                    visible: AppSettings.deck
                    Repeater {
                        model: [["lcars", qsTr("LCARS")], ["solarized-dark", qsTr("Solarized Dark")], ["solarized-light", qsTr("Solarized Light")]]
                        Btn { required property var modelData
                              objectName: "deckhelper-skin-" + modelData[0]; text: modelData[1]; height: 32
                              kind: DeckHelper.skin === modelData[0] ? "acc" : ""
                              onClicked: DeckHelper.skin = modelData[0] } } }
                Row { spacing: 8
                    visible: AppSettings.deck
                    Repeater {
                        model: [30, 50, 70, 100]
                        Btn { required property var modelData
                              objectName: "deckhelper-bright-" + modelData; text: modelData + " %"; height: 32
                              kind: DeckHelper.brightness === modelData ? "acc" : ""
                              onClicked: DeckHelper.brightness = modelData } } }
                Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("Drives a Stream Deck XL plugged into this computer. Only one program can use the deck: start the engine with --no-deck while this is on.") }
            }
        }
        Panel {
            width: parent.width; height: RcpGame.enabled ? 290 : 150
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
                // the size of the names and songs on In-game's pads (DC-32), with an RCP server
                Row { spacing: 8; visible: RcpGame.enabled
                    Txt { text: qsTr("Pad text"); anchors.verticalCenter: parent.verticalCenter; width: 90 }
                    Repeater {
                        model: [["small", qsTr("Small")], ["medium", qsTr("Medium")], ["large", qsTr("Large")]]
                        Btn { required property var modelData
                              objectName: "padtext-" + modelData[0]; text: modelData[1]; height: 32
                              kind: RcpGame.padText === modelData[0] ? "acc" : ""
                              onClicked: RcpGame.padText = modelData[0] } } }
                // when the sound is lost and a standby output is ready (#60), with an RCP server
                Row { spacing: 8; visible: RcpGame.enabled
                    Txt { text: qsTr("When the sound is lost"); anchors.verticalCenter: parent.verticalCenter; width: 170 }
                    Repeater {
                        model: [["ask", qsTr("Ask")], ["auto", qsTr("Switch at once")]]
                        Btn { required property var modelData
                              objectName: "standby-" + modelData[0]; text: modelData[1]; height: 32
                              kind: RcpGame.standbyMode === modelData[0] ? "acc" : ""
                              onClicked: RcpGame.standbyMode = modelData[0] } } }
                Txt { visible: RcpGame.enabled; width: 640; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 12; color: Rink.mute
                      text: qsTr("If the sound output stops and a standby output is ready (set in default.toml on the server), In-game asks first or switches to the standby at once. Switching back is always yours, with one button. A Bluetooth standby is about 0.2 s behind a wired output, so the music jumps a little when switching.") }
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
                        [qsTr("Break music"), "Opening faceoff (458097127).jpg", "mark6mauno", "CC BY-SA 2.0"],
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
}
