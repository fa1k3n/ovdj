import QtQuick
import Ovdj.Core

// Where a song comes from (#134): a folder for the music folder, Spotify's mark for Spotify, an arena for a venue's song
// (#178); a dot when the venue planned for does not have it. `badge`: on a dark dot, over
// a cover; with Spotify, whose account plays it (#733). Its name shows while the mouse is on it, by whoever has a place for it (`over`).
Item {
    id: mark
    property bool spotify: false
    property bool venue: false
    property bool away: false
    property bool badge: false
    property real size: 14
    readonly property alias over: mouse.hovered
    readonly property string text: (spotify ? ["Spotify", OvcpViews.spotifyAccount].filter(x => x).join(" · ") : venue ? qsTr("At the venue") : qsTr("Music folder")) + (away ? " · " + qsTr("not at %1").arg(Venues.planned.venue || qsTr("the venue")) : "")
    width: badge ? size + 7 : size; height: width
    HoverHandler { id: mouse }
    Rectangle { visible: mark.badge; anchors.fill: parent; radius: width / 2; color: "#e80b1a20" }
    Image { anchors.centerIn: parent; width: mark.size; height: width; source: "image://ovcpmark/" + (mark.spotify ? "spotify" : mark.venue ? "venue" : "folder") + "/" + Math.round(mark.size) + "/" + String(mark.badge ? "#9ab0b5" : Rink.mute).slice(-6) }
    Rectangle { visible: mark.away; anchors.right: parent.right; anchors.top: parent.top; anchors.margins: -2; width: 7; height: 7; radius: 4; color: Rink.warn; border.width: 1; border.color: OvcpLook.bg }
}
