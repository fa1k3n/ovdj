import QtQuick
import Ovdj.Core

// The set list's chosen lane, and what plays it (#120, #164): by ourselves (a preview), from the line, a place in one of its
// songs. One for both views, so that the lane and the line stay when the view is changed. A lane that plays for the arena is
// not wound: Play is its shortcut's press. Times in seconds.
QtObject {
    id: p
    property var pads: []
    // the lane that starts for the arena is chosen, until one is clicked; kept while another page shows (#265)
    property string open: ""
    onOpenChanged: if (open) OvcpViews.chosenLane = open
    readonly property Connections follow: Connections { target: OvcpViews; function onChosenLaneChanged() { p.open = OvcpViews.chosenLane } }
    Component.onCompleted: open = OvcpViews.chosenLane
    readonly property var lane: pads.find(l => l.addr === open) || pads[0] || null
    readonly property string opened: lane ? lane.addr : ""
    // the line was put somewhere: it is to be in sight
    signal moved()

    // the line: {addr, place, sec}, `place` the song's in the lane's plan; without one, where its next press begins
    property var line: null
    property var from: null // where the listening began
    // it plays for the arena, not for us
    readonly property bool live: !!lane && !lane.preview && lane.mixes.some(m => m.st === "p")
    readonly property bool going: !!lane && !!lane.preview
    readonly property var at: (OvcpGame.tick, now())
    readonly property int mix: { const f = at ? find(at.place) : null; return f ? f.mix : -1 }
    onOpenedChanged: { line = null; wound = null; if (from && from.addr !== opened) { OvcpViews.stopPreview(from.addr); from = null } }

    function find(place) {
        for (let m = 0; lane && m < lane.mixes.length; ++m) {
            const i = lane.mixes[m].songs.findIndex(s => s.place === place)
            if (i >= 0) return { mix: m, i: i, song: lane.mixes[m].songs[i], last: i === lane.mixes[m].songs.length - 1 }
        }
        return null
    }
    function now() {
        if (!lane || !lane.mixes.length) return null
        if (going && from && from.addr === opened) {
            const f = find(from.place), sec = OvcpViews.playhead(opened, lane.preview)
            // the songs of its mix from there; on a lane that plays on by itself (AUTO) all of them, and round again (#227)
            const all = !f ? [] : lane.goesOn ? lane.mixes.reduce((a, m) => a.concat(m.songs), []) : lane.mixes[f.mix].songs
            const n = f ? all.findIndex(x => x.place === from.place) : 0
            const s = all.slice(n).concat(lane.goesOn ? all.slice(0, n) : []).find(x => x.clip === lane.preview && sec > x.start - .1 && sec < x.end + .1)
            if (s) return { place: s.place, sec: Math.max(s.start, Math.min(s.end, sec)) }
        }
        const f = line && line.addr === opened ? find(line.place) : null
        if (f) return { place: line.place, sec: Math.max(f.song.start, Math.min(f.song.end, line.sec)) }
        const s = (lane.mixes.find(m => m.st === "n") || lane.mixes[0]).songs[0]
        return { place: s.place, sec: s.start }
    }
    // in its mix, and how long that is
    readonly property var clock: {
        const f = at ? find(at.place) : null
        if (!f) return { at: 0, of: 0 }
        let sec = 0, was = 0, here = 0
        lane.mixes[f.mix].songs.forEach((s, i) => {
            const d = s.end - s.start
            if (i && s.join === "mix") sec -= Math.min(s.joinSec, d, was)
            else if (i && s.join === "delay") sec += s.joinSec
            if (i === f.i) here = sec
            sec += d
            was = d
        })
        return { at: Math.max(0, here + at.sec - f.song.start), of: sec }
    }

    function play(o) {
        let f = find(o.place)
        if (!f) return
        // at the very end there is nothing more to hear: the next song of the mix, or from its start
        if (o.sec > f.song.end - .1) {
            const all = lane.mixes[f.mix].songs, s = all[f.last ? 0 : f.i + 1]
            o = { place: s.place, sec: s.start }
            f = find(o.place)
        }
        from = { addr: opened, place: o.place }
        OvcpViews.listen(opened, o.place, o.sec < f.song.start + .02 ? -1 : o.sec)
    }
    function playPause() {
        if (live) return OvcpGame.listening ? OvcpGame.hearPad(opened) : OvcpGame.space()
        const o = now()
        if (!o) return
        if (!going) return play(o)
        line = { addr: opened, place: o.place, sec: o.sec }
        OvcpViews.stopPreview(opened)
    }
    function put(place, sec) {
        line = { addr: opened, place: place, sec: sec }
        if (going) play(line)
        moved()
    }
    function toStart() { const f = at ? find(at.place) : null; if (f) put(lane.mixes[f.mix].songs[0].place, lane.mixes[f.mix].songs[0].start) }
    function stop() {
        if (going) OvcpViews.stopPreview(opened)
        const f = at ? find(at.place) : null
        if (!f) return
        const s = lane.mixes[f.mix].songs[0]
        line = { addr: opened, place: s.place, sec: s.start }
        moved()
    }
    function jump(by) {
        const f = at ? find(at.place) : null
        if (!f) return
        const all = lane.mixes.reduce((a, m) => a.concat(m.songs), []), i = all.findIndex(s => s.place === at.place)
        const s = by < 0 && at.sec > f.song.start + (going ? 1 : .05) ? f.song : all[i + by]
        if (s) put(s.place, s.start)
    }
    function step(sec) {
        const f = at ? find(at.place) : null
        if (f) put(at.place, Math.max(f.song.start, Math.min(f.song.end, at.sec + sec)))
    }
    // ---- a ShuttlePRO (#384): the line goes `sec` on, through the lane's songs, and is heard in the headphones. On a lane that
    // plays for the arena the wheel goes from where it plays, and the music jumps once, when the wheel rests; the ring leaves the
    // arena alone.
    property var wound: null // on such a lane: {addr, place, clip, sec, lands}
    function playing() {
        for (const m of lane.mixes)
            for (const s of m.songs)
                if (s.st === "p") { const sec = OvcpViews.playhead(opened, s.clip); return sec < 0 ? null : { place: s.place, sec: sec } }
        return null
    }
    function wind(sec, rolls) {
        const o = !lane ? null : !live ? now() : wound ? wound : playing()
        if (!o) return
        const all = lane.mixes.reduce((a, m) => a.concat(m.songs), [])
        let i = all.findIndex(s => s.place === o.place), to = o.sec + sec
        if (i < 0) return
        const stays = live && !rolls
        while (!stays && to > all[i].end && all[i + 1]) { to = all[i + 1].start + to - all[i].end; ++i }
        while (!stays && to < all[i].start && i > 0) { to = all[i - 1].end - (all[i].start - to); --i }
        const s = all[i]
        to = Math.max(s.start, Math.min(s.end - .1, to))
        if (going && !rolls) return put(s.place, to) // it is listened to: it goes on from there
        if (going && !OvcpGame.headphones.lane) OvcpViews.stopPreview(opened)
        from = null
        line = { addr: opened, place: s.place, sec: to }
        if (live) wound = { addr: opened, place: s.place, clip: s.clip, sec: to, lands: !rolls }
        moved()
        if (!stays) Controls.hear(s.clip, to, opened)
    }
    // the wheel rests, or the ring was let go (`rolls`)
    function unwind(rolls) {
        const w = wound
        if (!w || w.lands === rolls) return
        wound = null; line = null
        // still the same song: else it would start one
        if (w.lands && OvcpViews.playhead(w.addr, w.clip) >= 0) OvcpViews.playFrom(w.addr, w.clip, w.sec)
    }
    Component.onDestruction: rest()
    /// The page is left: nothing is heard from it any more.
    function rest() { if (going) OvcpViews.stopPreview(opened); from = null; line = null; wound = null }
}
