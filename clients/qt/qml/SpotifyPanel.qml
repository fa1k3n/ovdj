import QtQuick
import Ovdj.Core

// Setup › Spotify: the login of OV DJ Engine, whose account it is, and the Client ID it is made with. A portable box is lent out (#733): there
// a login belongs to the device that made it, and that device alone says whether it is kept.
Panel {
    id: v
    readonly property var sp: OvcpViews.spotify
    readonly property string st: sp.state || ""
    readonly property bool boxed: sp.keep !== undefined && sp.keep !== null
    readonly property bool mine: OvcpViews.spotifyMine
    // whether it can be logged in to at all: not before Widevine is there (SP-18)
    readonly property bool can: st !== "" && !["off", "module", "fetching"].includes(st)
    readonly property bool here: st === "login" && mine
    readonly property string sim: sp.sim ? " " + qsTr("(simulated)") : ""
    readonly property bool full: Ovcp.access !== "readonly"
    readonly property bool holds: ["ready", "connecting", "error"].includes(st) && (!boxed || !!sp.device) || !!sp.keep
    onHereChanged: if (!here) paste.text = ""
    height: col.height + 2 * pad
    accent: Rink.ok

    component Words: Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute }

    Column {
        id: col
        width: parent.width; spacing: 14
        Item {
            width: parent.width; height: Math.max(said.height, 40)
            Image { id: mark; width: 32; height: 32; anchors.verticalCenter: parent.verticalCenter; source: "image://ovcpmark/spotify/32/9ab0b5"; opacity: v.st === "ready" ? 1 : .45 }
            Column {
                id: said
                anchors.left: mark.right; anchors.leftMargin: 14; anchors.right: out.visible ? out.left : parent.right; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter
                spacing: 2
                Words {
                    objectName: "spotify-status"
                    px: 20; font.weight: Font.Bold; color: v.st === "error" ? Rink.warn : Rink.strong
                    text: {
                        switch (v.st) {
                        case "ready": return qsTr("Spotify: %1's account").arg(v.sp.user || "?") + v.sim
                        case "login": return (v.mine ? qsTr("Sign in on Spotify's page") : qsTr("%1 is logging in to Spotify").arg(v.sp.device)) + v.sim
                        case "connecting": return qsTr("Connecting to Spotify …") + v.sim
                        case "error": return qsTr("Spotify failed") + v.sim
                        case "module": return qsTr("Spotify needs Widevine")
                        case "fetching": return qsTr("Fetching Widevine from Google …")
                        case "off": return qsTr("No Spotify")
                        case "out": return qsTr("Not logged in") + v.sim
                        default: return Ovcp.connected ? qsTr("Engine does not say how Spotify is") : qsTr("Not connected to Engine")
                        } } }
                Words {
                    objectName: "spotify-more"
                    px: 14; visible: text !== ""
                    text: {
                        if (v.st === "ready") return !v.boxed || !v.sp.device ? "" : v.mine ? qsTr("This device's Spotify") : qsTr("Logged in from %1").arg(v.sp.device)
                        if (v.st === "login") return v.mine ? qsTr("It opened in the browser.") : ""
                        if (v.st === "off") return v.sp.text || qsTr("Engine is built without Spotify")
                        return v.sp.text || (v.st === "out" ? qsTr("Engine plays Spotify itself and needs Spotify Premium.") : "")
                    } }
            }
            Btn { id: out; objectName: "spotify-logout"; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; height: 40
                  visible: v.holds; enabled: v.full; text: qsTr("Log out"); onClicked: OvcpViews.spotifyLogout() }
        }
        // on a box: whether the login stays, for the device that it belongs to
        Item {
            objectName: "spotify-keep"
            readonly property bool on: !!v.sp.keep
            visible: v.boxed && v.mine && v.holds
            width: parent.width; height: Math.max(44, why.height)
            Rectangle {
                id: box
                width: 24; height: 24; radius: 6; color: parent.on ? Rink.acc : "transparent"; border.width: 2; border.color: parent.on ? Rink.acc : Rink.mute
                Txt { anchors.centerIn: parent; visible: box.parent.on; text: "✓"; px: 16; font.weight: Font.Bold; color: Rink.accInk }
            }
            Column {
                id: why
                anchors.left: box.right; anchors.leftMargin: 12; anchors.right: parent.right
                spacing: 2
                Txt { height: 24; text: qsTr("Keep me logged in on this box"); px: 14; font.weight: Font.DemiBold; color: Rink.strong }
                Words { objectName: "spotify-keep-why"
                        text: v.sp.keep ? qsTr("You stay logged in until you log out or this device is forgotten. After a restart Spotify is back when this device connects.")
                                        : qsTr("Off: you are logged out when the box restarts, after 6 hours without a Spotify song, and when this device has been away for 4 hours.") }
            }
            Hit { onClicked: OvcpViews.spotifyKeep(!parent.on) }
        }
        Words { objectName: "spotify-others"; visible: v.boxed && !v.mine && v.st === "ready"
                text: qsTr("%1 decides whether it stays logged in. Anyone with full access can log out.").arg(v.sp.device) }
        // what Spotify allows, said before it is turned on; one line of it stays (SP-14)
        Rectangle {
            objectName: "spotify-rules"
            property string text: head.text
            visible: v.can || v.st === "module"
            width: parent.width; height: rules.height + 24; radius: 8
            color: Rink.mix(Rink.warn, Rink.panel, .1); border.width: 1; border.color: Rink.mix(Rink.warn, Rink.panel, .5)
            Column {
                id: rules
                x: 14; y: 12; width: parent.width - 28; spacing: 6
                Words { id: head; px: 14; font.weight: Font.Bold; color: Rink.strong
                        text: qsTr("Spotify is for private listening. Use your own files at games.") }
                Repeater {
                    model: v.st === "ready" || v.here ? [] : [
                        qsTr("Spotify allows personal, non-commercial use. It is not licensed for playing in public, such as in an arena."),
                        qsTr("Its rules do not let an app mix or overlap its songs with other sound. %1's crossfades and sound effects do that.").arg(Names.product),
                        qsTr("Its rules do not let an app analyse its songs. %1 does not measure them: no landscape and no level meter.").arg(Names.product),
                        qsTr("Spotify can shut off an app or an account that breaks its rules, also in the middle of a game.")]
                    Words { required property string modelData; maximumLineCount: 3; color: Rink.ink; text: "•  " + modelData }
                }
                Txt { objectName: "spotify-rules-link"; text: qsTr("Spotify's own rules (developer.spotify.com/policy)"); px: 12; color: Rink.acc; font.underline: lk.containsMouse
                      Hit { id: lk; onClicked: Util.openUrl("https://developer.spotify.com/policy") } }
            }
        }
        Btn { objectName: "spotify-fetch"; kind: "acc"; visible: v.st === "module"; enabled: v.full; text: qsTr("I understand, fetch it from Google"); onClicked: OvcpViews.spotifyFetch() }
        Rectangle { visible: v.can && !v.here; width: parent.width; height: 1; color: Rink.line }
        Column {
            id: ids
            readonly property string had: v.sp.app || ""
            readonly property string typed: app.text.trim()
            readonly property bool fits: /^[0-9A-Za-z]{32}$/.test(typed)
            onHadChanged: app.text = had
            Component.onCompleted: app.text = had
            visible: v.can && !v.here
            width: parent.width; spacing: 6
            Txt { text: qsTr("Client ID of your Spotify app"); px: 14; font.weight: Font.DemiBold; color: Rink.strong }
            Row {
                width: parent.width; spacing: 8
                Field { id: app; objectName: "spotify-app"; width: parent.width - save.width - 8; enabled: v.full; maximumLength: 64; placeholderText: qsTr("32 letters and digits"); onAccepted: if (save.enabled) save.clicked() }
                Btn { id: save; objectName: "spotify-app-save"; height: 40; text: ids.had ? qsTr("Change") : qsTr("Save"); enabled: v.full && ids.fits && ids.typed !== ids.had
                      onClicked: OvcpViews.spotifyApp(ids.typed) }
            }
            Words { objectName: "spotify-app-note"
                    readonly property bool other: v.holds && ids.typed !== ids.had
                    color: other ? Rink.warn : Rink.mute
                    textFormat: Text.StyledText; linkColor: Rink.acc
                    onLinkActivated: u => Util.openUrl(u)
                    HoverHandler { enabled: parent.hoveredLink !== ""; cursorShape: Qt.PointingHandCursor }
                    text: other ? qsTr("Another Client ID logs out whoever is logged in.")
                                : qsTr("Make an app at developer.spotify.com, give it the redirect URI %1, and copy its Client ID here.").arg(v.sp.redirect || "").replace("developer.spotify.com", "<a href=\"https://developer.spotify.com/dashboard\">developer.spotify.com</a>") + (v.boxed ? " " + qsTr("Once for each box.") : "") }
        }
        Btn { objectName: "spotify-login"; kind: "acc"; icon: "play"
              visible: v.can && v.st !== "ready" && v.st !== "connecting"
              enabled: v.full && (!!v.sp.app || !!v.sp.sim)
              text: v.here ? qsTr("Open the sign-in page again") : qsTr("I understand, log in")
              onClicked: { if (v.here && v.sp.url) Util.openUrl(v.sp.url); else OvcpViews.spotifyLogin() } }
        Column {
            width: parent.width; spacing: 6
            visible: v.here
            Words { text: qsTr("When the browser runs on another computer than both %2 and Engine, it ends up at a page that does not load. Copy its address (it starts with %1) and paste it here.").arg(v.sp.redirect || "http://127.0.0.1:8898/login").arg(Names.desktop) }
            Row { width: parent.width; spacing: 8
                Field { id: paste; objectName: "spotify-paste"; width: parent.width - pasteBtn.width - 8; placeholderText: (v.sp.redirect || "") + "?code=…"; onAccepted: pasteBtn.clicked() }
                Btn { id: pasteBtn; objectName: "spotify-paste-done"; height: 40; text: qsTr("Done"); enabled: paste.text.trim() !== ""
                      onClicked: OvcpViews.spotifyCode(paste.text) } } }
    }
}
