.pragma library
// Which songs the first-time tour (#295) puts in the main shortcuts that are empty.

const MAIN = ["home goal", "away goal", "penalty", "break music", "intermission"]
// What a server without a music folder has instead (ovcp/src/main.rs): names and lengths, no sound.
const DEMO = ["goals/rock-the-rink", "goals/away-horn", "pause/warmup-mix", "pause/organ-loop", "sfx/make-some-noise"]
// The words of a folder, a name or a style that say where a song belongs, and how many songs a shortcut gets.
const FITS = {
    "home goal": { words: /home|goal|mål/i, not: /away|borta/i, n: 3 },
    "away goal": { words: /away|borta/i, not: /home|hemma/i, n: 1 },
    "penalty": { words: /penalt|utvis/i, n: 2 },
    "break music": { words: /break|pause|paus|avbrott/i, n: 6, long: true },
    "intermission": { words: /intermission|period|warm|pause|paus/i, n: 6, long: true }
}

function areDemo(songs) { return songs.length > 0 && songs.every(s => DEMO.indexOf(s.clip) >= 0) }

/// For each shortcut of `lanes` (their English names) the clips it gets, of `songs` ({clip, title, style, length}); songs in `taken` only
/// where there are no others. A song that fits by its folder or name goes first, and nothing is used twice while others are left.
function choose(lanes, songs, taken) {
    const used = {}
    for (const c of taken) used[c] = true
    const names = lanes.map(l => l.toLowerCase())
    const out = names.map(() => [])
    const says = s => s.clip + " " + s.title + " " + (s.style || "")
    const fits = (s, f) => f.words.test(says(s)) && !(f.not && f.not.test(says(s)))
    const long = (s, f) => !f.long || !s.length || s.length >= 45 // no horn in the break
    const take = (i, s) => { out[i].push(s.clip); used[s.clip] = true }
    // what fits first, in every shortcut, so that none takes another's
    names.forEach((n, i) => { const f = FITS[n]; for (const s of songs) if (f && out[i].length < f.n && !used[s.clip] && fits(s, f) && long(s, f)) take(i, s) })
    // then one each of the rest, round after round, from all over the list
    for (let round = 0; round < 6; ++round)
        names.forEach((n, i) => {
            const f = FITS[n]
            if (!f || out[i].length > round || out[i].length >= f.n) return
            const rest = songs.filter(s => !used[s.clip] && long(s, f) && !/sfx|effect|jingle/i.test(s.clip))
            if (rest.length) take(i, rest[Math.floor((i + 1) * rest.length / (names.length + 1))])
        })
    // too few songs: one that fits, or any, a second time
    names.forEach((n, i) => {
        const f = FITS[n]
        if (!f || out[i].length || !songs.length) return
        const s = songs.find(s => fits(s, f)) || songs.find(s => long(s, f)) || songs[0]
        out[i].push(s.clip)
    })
    return out
}
