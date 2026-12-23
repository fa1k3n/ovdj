import QtQuick
import Ovdj.Core

// What the song list is narrowed to (#134): where the songs come from, their style, tempo and length, and whether a lane
// has them. It is the same for Media and the Set list, until the app closes.
Flickable {
    id: f
    property string name
    readonly property var set: OvcpViews.songFilter
    function put(what, value) { OvcpViews.setSongFilter(what, value) }

    // ---- in words, for the chips when this is closed: what each one takes away with it
    readonly property var said: {
        const out = [], s = set, range = (a, b, unit) => a && b ? a + " – " + b + unit : a ? qsTr("from %1").arg(a) + unit : qsTr("to %1").arg(b) + unit
        if (s.from) out.push({ key: "from", keys: ["from"], text: s.from === "spotify" ? "Spotify" : s.from === "venue" ? qsTr("At the venue") : qsTr("Music folder") })
        if (s.styles) out.push({ key: "styles", keys: ["styles"], text: s.styles.map(n => n || qsTr("No style")).join(", ") })
        if (s.tempoFrom || s.tempoTo) out.push({ key: "tempo", keys: ["tempoFrom", "tempoTo"], text: range(s.tempoFrom, s.tempoTo, " BPM") })
        if (s.lengthFrom || s.lengthTo) out.push({ key: "length", keys: ["lengthFrom", "lengthTo"], text: range(s.lengthFrom ? Util.fmt(s.lengthFrom) : "", s.lengthTo ? Util.fmt(s.lengthTo) : "", "") })
        if (s.used) out.push({ key: "used", keys: ["used"], text: s.used === "in" ? qsTr("In a lane") : qsTr("In no lane") })
        return out
    }
    function words(key) { const w = said.find(x => x.key === key); return w ? w.text : qsTr("any") }

    // a tempo at either end, and a length, is no limit; short songs have more of the line
    readonly property int slow: 60
    readonly property int fast: 200
    readonly property int longest: 480
    function ofLength(sec) { return Math.sqrt(sec / longest) }

    implicitHeight: all.height + 22
    contentHeight: all.height + 22
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    Rectangle { width: f.width; height: f.contentHeight; radius: 10; color: Rink.mix(Rink.bg, Rink.panel, .5); border.width: 1; border.color: Rink.line }

    component Head: Item {
        property alias text: h.text
        property alias value: hv.text
        width: all.width; height: 18
        Txt { id: h; px: 12; font.weight: Font.DemiBold; color: Rink.mute }
        Txt { id: hv; anchors.right: parent.right; px: 12; num: true; font.weight: Font.DemiBold; color: Rink.strong }
    }
    // one of three
    component Three: Row {
        id: three
        property string what
        property var model
        width: all.width
        Repeater {
            model: three.model
            Rectangle {
                id: one
                required property var modelData
                readonly property bool on: (f.set[three.what] || "") === modelData.is
                objectName: f.name + "-" + three.what + "-" + (modelData.is || "all")
                property string text: modelData.text
                width: three.width / three.model.length; height: 28; radius: 6
                color: on ? Rink.mix(Rink.acc, Rink.panel, .3) : press.containsMouse ? Rink.line : "transparent"
                border.width: 1; border.color: on ? Rink.acc : Rink.line
                Row {
                    anchors.centerIn: parent; spacing: 5
                    SourceMark { visible: one.modelData.mark !== undefined; spotify: !!one.modelData.mark; venue: one.modelData.is === "venue"; size: 13; anchors.verticalCenter: parent.verticalCenter }
                    Txt { text: one.modelData.text; px: 13; font.weight: Font.DemiBold; color: one.on ? Rink.strong : Rink.mute }
                }
                MouseArea { id: press; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: f.put(three.what, one.modelData.is) }
            }
        }
    }

    Column {
        id: all
        x: 11; y: 11; width: f.width - 22; spacing: 9
        Column {
            Head { text: qsTr("From") }
            Three { what: "from"; model: [{ is: "", text: qsTr("All") }, { is: "file", text: qsTr("Folder"), mark: false }].concat(Venues.lists.length || f.set.from === "venue" ? [{ is: "venue", text: qsTr("Venue"), mark: false }] : []).concat([{ is: "spotify", text: "Spotify", mark: true }]) }
        }
        Column {
            spacing: 2
            Head { text: qsTr("Style") }
            Flow {
                width: all.width; spacing: 5
                Repeater {
                    model: OvcpViews.styles
                    Rectangle {
                        id: chip
                        required property var modelData
                        readonly property bool on: (f.set.styles || []).includes(modelData.name)
                        objectName: f.name + "-style-" + (modelData.name || "none")
                        width: Math.min(all.width, chipText.implicitWidth + many.implicitWidth + 25); height: 26; radius: 13
                        color: on ? Rink.mix(Rink.acc, Rink.panel, .3) : tap.containsMouse ? Rink.line : "transparent"
                        border.width: 1; border.color: on ? Rink.acc : Rink.line
                        Txt { id: chipText; x: 10; width: Math.min(implicitWidth, all.width - many.implicitWidth - 25); height: parent.height; px: 13; font.weight: Font.Medium; color: chip.on ? Rink.strong : Rink.ink; text: chip.modelData.name || qsTr("None") }
                        Txt { id: many; anchors.left: chipText.right; anchors.leftMargin: 5; height: parent.height; px: 11; num: true; color: Rink.mute; text: chip.modelData.count }
                        MouseArea { id: tap; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                    onClicked: { const now = f.set.styles || [], n = chip.modelData.name; f.put("styles", chip.on ? now.filter(x => x !== n) : now.concat([n])) } }
                    }
                }
            }
        }
        Column {
            Head { text: qsTr("Tempo"); value: f.words("tempo") }
            RangeSlide {
                name: f.name + "-tempo"; width: all.width
                from: f.set.tempoFrom ? (f.set.tempoFrom - f.slow) / (f.fast - f.slow) : 0
                to: f.set.tempoTo ? (f.set.tempoTo - f.slow) / (f.fast - f.slow) : 1
                onMoved: (a, b) => { f.put("tempoFrom", a > 0 ? Math.round(f.slow + a * (f.fast - f.slow)) : 0); f.put("tempoTo", b < 1 ? Math.round(f.slow + b * (f.fast - f.slow)) : 0) }
            }
        }
        Column {
            Head { text: qsTr("Length"); value: f.words("length") }
            RangeSlide {
                name: f.name + "-length"; width: all.width
                from: f.set.lengthFrom ? f.ofLength(f.set.lengthFrom) : 0
                to: f.set.lengthTo ? f.ofLength(f.set.lengthTo) : 1
                function sec(x) { return Math.max(5, Math.round(x * x * f.longest / 5) * 5) }
                onMoved: (a, b) => { f.put("lengthFrom", a > 0 ? sec(a) : 0); f.put("lengthTo", b < 1 ? sec(b) : 0) }
            }
        }
        Column {
            Head { text: qsTr("Used") }
            Three { what: "used"; model: [{ is: "", text: qsTr("All") }, { is: "in", text: qsTr("In a lane") }, { is: "out", text: qsTr("In no lane") }] }
        }
        Item {
            width: all.width; height: 18
            Txt { px: 12; color: Rink.mute; text: qsTr("Spotify gives no style or tempo") }
            Txt { objectName: f.name + "-clear"; anchors.right: parent.right; px: 13; font.weight: Font.DemiBold; color: Rink.acc; text: qsTr("Clear"); visible: f.said.length > 0
                  MouseArea { anchors.fill: parent; anchors.margins: -5; cursorShape: Qt.PointingHandCursor; onClicked: OvcpViews.clearSongFilter() } }
        }
    }
}
