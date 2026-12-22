import QtQuick
import Puckspin.Core

// A part of a song's sound, `from` to `to` s; a flat line for Spotify, which gives none ahead of time. In the Set list's
// timeline and in Media, where it follows the song's level (`gain`, times as loud).
Canvas {
    property string song
    property real from: 0
    property real to: 0
    property color tint
    property real gain: 1
    property int loud: 0 // bars with sound in them
    property var key: [song, from, to, tint, gain, width, height]
    onKeyChanged: requestPaint()
    Connections { target: RcpViews; function onWaveformsChanged() { requestPaint() } }
    onPaint: {
        const c = getContext("2d"), mid = height / 2, n = Math.floor(width / 3)
        c.clearRect(0, 0, width, height)
        c.fillStyle = tint
        const p = n > 0 ? RcpViews.wavePart(song, from, to, n) : []
        let some = 0
        if (!p.length)
            c.fillRect(0, mid - 1, width, 2)
        for (let i = 0; i < p.length; ++i) {
            const h = Math.max(1, Math.min(1, p[i] / 100 * gain) * (height - 4))
            if (p[i] > 0) ++some
            c.fillRect(i * 3, mid - h / 2, 2, h)
        }
        loud = some
    }
}
