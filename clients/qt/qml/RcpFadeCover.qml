import QtQuick
import Puckspin.Core

// A cover that crossfades with the sound: when the next song comes in over a MIX, its cover does so over the same time.
Item {
    id: fc
    property string song: ""
    property bool gray: false
    property int radius: 8
    property int side: 46
    property string soft: ""
    // asked when the song changes: the crossfade it came in with, ms; 0 changes at once
    property var fade: () => 0
    readonly property alias source: now.source
    readonly property alias real: now.real
    readonly property alias fading: anim.running
    property string was: ""
    width: side; height: side
    onSongChanged: {
        const ms = was && song ? fade() : 0
        anim.stop()
        old.song = ms > 0 ? was : ""
        if (ms > 0) { anim.duration = ms; anim.start() }
        was = song
    }
    Component.onCompleted: was = song
    RcpCover { id: now; song: fc.song; gray: fc.gray; radius: fc.radius; side: fc.side; soft: fc.soft }
    RcpCover { id: old; visible: anim.running; radius: fc.radius; side: fc.side; soft: fc.soft }
    NumberAnimation { id: anim; target: old; property: "opacity"; from: 1; to: 0; onFinished: old.song = "" }
}
