pragma Singleton
import QtQuick
import RinkDJ.Core

// The skin's tokens (skins.json), for every view.
QtObject {
    property string skin: AppSettings.skin
    readonly property var t: Util.skin(skin)
    readonly property bool lcars: skin === "lcars"

    readonly property color bg: t.bg
    readonly property color panel: t.panel
    readonly property color panel2: t.panel2
    readonly property color line: t.line
    readonly property color ink: t.ink
    readonly property color strong: t.strong
    readonly property color mute: t.mute
    readonly property color onAcc: t.onAcc
    readonly property color acc: t.acc
    readonly property color home: t.home
    readonly property color away: t.away
    readonly property color pause: t.pause
    readonly property color blue: t.blue
    readonly property color pen: t.pen
    readonly property color warn: t.warn
    readonly property color danger: t.danger
    readonly property color ok: t.ok
    readonly property color warm: t.warm
    readonly property color ice: t.ice
    readonly property color boards: t.boards
    readonly property color rblue: t.rblue
    readonly property color rred: t.rred
    readonly property color led: t.led
    readonly property color sb: t.sb

    readonly property string font: t.font
    readonly property string mono: t.num
    readonly property int caps: t.upper ? Font.AllUppercase : Font.MixedCase
    readonly property real tracking: t.tracking
    readonly property real radius: t.radius
    readonly property real pill: t.pill
    readonly property real gap: t.gap

    /// A slot's colour from its token, such as "--home".
    function tok(name) {
        const k = String(name).replace(/^--/, "")
        return t[k] !== undefined ? t[k] : t.acc
    }
    /// A lane's colour on RCP (#49): its own "#rrggbb", else the colour's name picked by its name ("violet").
    function lane(c) {
        if (/^#[0-9a-fA-F]{6}$/.test(c || "")) return c
        return ({ acc: t.acc, home: t.home, violet: t.pause, pink: t.pen, yellow: t.warn, coral: t.away, ok: t.ok })[c] || t.acc
    }
    function mix(a, b, p) {
        a = Qt.color(a); b = Qt.color(b)
        return Qt.rgba(a.r * p + b.r * (1 - p), a.g * p + b.g * (1 - p), a.b * p + b.b * (1 - p), 1)
    }
    function padBg(c) { return lcars ? c : mix(c, panel, 0.16) }
    function padInk(c) { return lcars ? onAcc : c }
    function pillRadius(h) { return pill > 100 ? h / 2 : pill }
}
