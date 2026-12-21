import QtQuick

// A song's cover (image://rcpart), rounded; gray when the song has played in its lane already (DC-23).
Image {
    id: cover
    property string song: ""
    property bool gray: false
    property int radius: 8
    property int side: 46
    source: song ? "image://rcpart/" + side + "/" + radius + "/" + (gray ? 1 : 0) + "/" + encodeURIComponent(song) : ""
}
