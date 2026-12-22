import QtQuick
import QtQuick.Controls.Basic
import Puckspin.Core

// A venue's song in Media (#178): its file is at the venue, so it is heard here through the Spotify track the DJ picks for
// it. Spotify is asked only on a press; what it suggests is told with how much longer or shorter it is than the file, and
// nothing is picked before the DJ says so.
Rectangle {
    id: box
    property var song: null
    readonly property bool shown: !!song && !!song.venue
    readonly property bool picked: shown && !!song.track
    readonly property var asked: shown && Venues.search.clip === song.clip ? Venues.search : ({})
    readonly property var tracks: asked.tracks || []
    visible: shown
    height: shown ? inside.height + 20 : 0
    radius: Rink.radius; color: Rink.mix(picked ? Rink.mute : Rink.acc, Rink.panel, .12); border.width: 1; border.color: Rink.mix(picked ? Rink.mute : Rink.acc, Rink.panel, .45)
    Column {
        id: inside
        x: 12; y: 10; width: parent.width - 24; spacing: 8
        Item {
            width: parent.width; height: Math.max(34, says.height)
            Txt {
                id: says
                objectName: "venue-song-says"
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - acts.width - 12; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.ink
                text: box.picked ? qsTr("The venue plays its own file. Here you hear the Spotify track you picked.")
                                 : qsTr("This song is at the venue. You can plan with it now. To hear it here, pick it on Spotify.")
            }
            Row {
                id: acts
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: 8
                Btn { objectName: "venue-song-find"; height: 34; size: 13; kind: box.picked ? "" : "acc"; text: box.picked ? qsTr("Pick another") : qsTr("Find on Spotify")
                      enabled: box.asked.state !== "asking"; onClicked: Venues.find(box.song.clip) }
                Btn { objectName: "venue-song-none"; visible: box.picked; height: 34; size: 13; text: qsTr("Not this one"); onClicked: Venues.match(box.song.clip, "") }
            }
        }
        Txt { objectName: "venue-song-note"; visible: text !== ""; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; text: box.asked.text || ""; color: box.asked.state === "failed" ? Rink.warn : Rink.mute }
        ListView {
            objectName: "venue-song-tracks"
            visible: count > 0
            width: parent.width; height: Math.min(contentHeight, 176); clip: true; boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { }
            model: box.tracks
            delegate: Rectangle {
                id: one
                required property var modelData
                required property int index
                readonly property real off: modelData.longer
                objectName: "venue-song-track-" + index
                property string text: modelData.title
                width: ListView.view.width; height: 44; radius: 7
                color: over.hovered ? Rink.line : "transparent"
                HoverHandler { id: over }
                Column {
                    x: 8; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 220
                    Txt { width: parent.width; text: one.modelData.title; px: 14; font.weight: Font.DemiBold; color: Rink.strong }
                    Txt { width: parent.width; text: one.modelData.artist + (one.modelData.by === "isrc" ? " · " + qsTr("same recording code") : ""); px: 12; color: Rink.mute }
                }
                Txt { objectName: one.objectName + "-off"; anchors.right: take.left; anchors.rightMargin: 12; height: parent.height; px: 12; num: true
                      color: Math.abs(one.off) > .5 ? Rink.warn : Rink.ok
                      text: Math.abs(one.off) < .1 ? qsTr("same length") : (one.off > 0 ? "+" : "−") + Math.abs(one.off).toFixed(1) + " s" }
                Btn { id: take; objectName: one.objectName + "-pick"; anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; height: 32; size: 13; text: qsTr("It is this one")
                      onClicked: Venues.match(box.song.clip, one.modelData.clip) }
            }
        }
    }
}
