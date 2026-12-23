import QtQuick

// Where the lanes are, under the headings of their groups (#264): one below the other, all of one height. While one is in the
// hand the others make room where it lands, in its own group or another.
QtObject {
    id: g
    property var groups: [] // [{ch, name, lanes: [addr]}]
    property real rowH: 60
    property real space: 6
    property real top: 0    // above the first heading
    property real head: 34  // a heading
    property real none: 44  // where a group has no lane yet
    property var lifted: null // {addr, dy}: the lane in the hand, and how far it is dragged

    function lay(of) {
        const tops = {}, heads = []
        let y = top
        of.forEach(x => {
            heads.push(y)
            y += head
            x.lanes.forEach(a => { tops[a] = y; y += rowH + space })
            if (!x.lanes.length) y += none
        })
        return { tops: tops, heads: heads, height: y }
    }
    readonly property var base: lay(groups)
    // {ch, at, own, lay}: `at` among the other lanes of the group; `own`: where it is already
    readonly property var landing: {
        if (!lifted || base.tops[lifted.addr] === undefined) return null
        const a = lifted.addr, y = base.tops[a] + lifted.dy
        let best = null
        groups.forEach((x, i) => {
            const others = x.lanes.filter(l => l !== a), was = x.lanes.indexOf(a)
            for (let at = 0; at <= others.length; ++at) {
                const l = lay(groups.map((o, k) => ({ lanes: k === i ? [...others.slice(0, at), a, ...others.slice(at)] : o.lanes.filter(q => q !== a) })))
                const d = Math.abs(l.tops[a] - y)
                if (!best || d < best.d) best = { ch: x.ch, at: at, own: at === was, d: d, lay: l }
            }
        })
        return best
    }
    readonly property var now: landing ? landing.lay : base
    function y(addr) { const t = now.tops[addr]; return t === undefined ? 0 : t }
}
