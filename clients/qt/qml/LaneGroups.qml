import QtQuick

// Where the lanes are, under the headings of their groups (#264): one below the other, all of one height. While one is in the
// hand the others make room where it lands, in its own group or another.
QtObject {
    id: g
    property var groups: [] // [{ch, name, lanes: [addr]}]
    property real rowH: 60
    property real space: 6
    property real top: 0    // above the first heading
    property real head: 42  // a heading, and some room above its first lane (#317)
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
        const a = lifted.addr, y = base.tops[a] + lifted.dy, mid = y + rowH / 2
        // the group whose heading its middle is past, as they lie on the screen
        let i = 0
        base.heads.forEach((h, k) => { if (mid > h + head / 2) i = k })
        const x = groups[i], others = x.lanes.filter(l => l !== a), was = x.lanes.indexOf(a)
        const at = n => lay(groups.map((o, k) => ({ lanes: k === i ? [...others.slice(0, n), a, ...others.slice(n)] : o.lanes.filter(q => q !== a) })))
        let n = 0, l = at(0)
        if (was < 0) {
            // in another: before the first lane whose upper half it is over (#310)
            n = others.filter(o => base.tops[o] + rowH / 2 < mid - 2).length
            l = at(n)
        } else {
            for (let k = 1; k <= others.length; ++k) {
                const to = at(k)
                if (Math.abs(to.tops[a] - y) < Math.abs(l.tops[a] - y)) { n = k; l = to }
            }
        }
        return { ch: x.ch, at: n, own: n === was, lay: l }
    }
    readonly property var now: landing ? landing.lay : base
    function y(addr) { const t = now.tops[addr]; return t === undefined ? 0 : t }
}
