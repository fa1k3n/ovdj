import QtQuick

// Where a song comes from (#134): a folder for the music folder, Spotify's mark for Spotify. `badge`: on a dark dot, over
// a cover. Its name shows while the mouse is on it, by whoever has a place for it (`over`).
Item {
    id: mark
    property bool spotify: false
    property bool badge: false
    property real size: 14
    readonly property alias over: mouse.hovered
    readonly property string text: spotify ? "Spotify" : qsTr("Music folder")
    width: badge ? size + 7 : size; height: width
    HoverHandler { id: mouse }
    Rectangle { visible: mark.badge; anchors.fill: parent; radius: width / 2; color: "#e80b1a20" }
    Image { anchors.centerIn: parent; width: mark.size; height: width; source: "image://rcpmark/" + (mark.spotify ? "spotify" : "folder") + "/" + Math.round(mark.size) + "/" + String(mark.badge ? "#9ab0b5" : Rink.mute).slice(-6) }
}
