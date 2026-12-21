import QtQuick
import RinkDJ.Core

// A song as a line (#94): its waveform (a file's; Spotify gives no sound ahead of time), the part that plays between two
// handles to drag, as in video editing, and where it plays now. A click plays from there. A handle clicked is moved by the
// arrow keys, a tenth of a second at a time (a second with Shift). Times in seconds.
Item {
    id: tl
    property real length: 0
    property real start: 0
    property real end: 0          // 0: to the song's end
    property real head: -1
    property var peaks: []        // 0 to 100
    property color tint: Rink.acc
    signal seek(real at)
    signal moveStart(real at)
    signal moveEnd(real at)       // at the song's length: to its end
    signal stepStart(real by)
    signal stepEnd(real by)

    readonly property int grip: 14
    readonly property real w: width - 2 * grip
    // the handles where they are, or are dragged to
    readonly property real a: startGrip.at >= 0 ? startGrip.at : start
    readonly property real b: endGrip.at >= 0 ? endGrip.at : end > 0 ? end : length
    function xOf(s) { return length > 0 ? grip + w * Math.max(0, Math.min(1, s / length)) : grip }
    function sOf(x) { return length > 0 ? Math.max(0, Math.min(length, (x - grip) / w * length)) : 0 }

    // the times stand over the handles, inside the line, and never over each other
    Txt { id: aTag; objectName: "start-value"; text: qsTr("Start %1").arg(Util.fmt1(tl.a)); num: true; px: 13; font.weight: Font.DemiBold; color: Rink.warn
          x: Math.max(0, Math.min(tl.xOf(tl.a) - tl.grip, tl.width - width - bTag.width - 14)) }
    Txt { id: bTag; objectName: "end-value"; text: tl.end > 0 || endGrip.at >= 0 ? qsTr("End %1").arg(Util.fmt1(tl.b)) : qsTr("To the end"); num: true; px: 13; font.weight: Font.DemiBold; color: Rink.warn
          x: Math.max(aTag.x + aTag.width + 14, Math.min(tl.xOf(tl.b) + tl.grip - width, tl.width - width)) }

    Rectangle {
        id: box
        y: 22; width: parent.width; height: parent.height - 44
        radius: Rink.radius
        color: Rink.bg
        border.width: 1; border.color: Rink.line
        Canvas {
            id: wave
            objectName: "waveform"
            readonly property int bars: tl.peaks.length
            readonly property string text: bars + " bars"   // for the tests
            anchors.fill: parent
            property var key: [tl.peaks, tl.a, tl.b, tl.length, tl.tint, width, height, Rink.skin]
            onKeyChanged: requestPaint()
            onPaint: {
                const c = getContext("2d"), mid = height / 2
                c.clearRect(0, 0, width, height)
                if (tl.length <= 0) return
                const from = tl.xOf(tl.a), to = tl.xOf(tl.b), off = Rink.mix(Rink.mute, Rink.bg, 0.35)
                if (!bars) {
                    c.fillStyle = off
                    c.fillRect(tl.grip, mid - 2, tl.w, 4)
                    c.fillStyle = tl.tint
                    c.fillRect(from, mid - 2, to - from, 4)
                    return
                }
                const n = Math.max(1, Math.floor(tl.w / 3))
                for (let i = 0; i < n; ++i) {
                    let v = 0
                    const k = Math.floor(i * bars / n), l = Math.max(k + 1, Math.floor((i + 1) * bars / n))
                    for (let j = k; j < l; ++j) v = Math.max(v, tl.peaks[j])
                    const x = tl.grip + i * tl.w / n, h = Math.max(2, v / 100 * (height - 20))
                    c.fillStyle = x >= from && x < to ? tl.tint : off
                    c.fillRect(x, mid - h / 2, 2, h)
                }
            }
        }
        MouseArea {
            objectName: "track-line"
            anchors.fill: parent
            enabled: tl.length > 0
            cursorShape: Qt.PointingHandCursor
            onClicked: m => tl.seek(Math.min(tl.sOf(m.x), tl.length - 0.1))
        }
        // the frame round the part that plays
        Rectangle { x: startGrip.x; width: endGrip.x + endGrip.width - x; height: 3; color: Rink.warn; visible: tl.length > 0 }
        Rectangle { x: startGrip.x; width: endGrip.x + endGrip.width - x; height: 3; anchors.bottom: parent.bottom; color: Rink.warn; visible: tl.length > 0 }

        component Grip: Rectangle {
            id: g
            property real rest: 0         // where it is when not dragged
            property real at: -1          // where it is dragged to, else -1
            property real lo: 0
            property real hi: 0
            signal moved(real to)
            signal stepped(real by)
            width: tl.grip; height: parent.height
            radius: Math.min(6, Rink.radius)
            color: Rink.warn
            visible: tl.length > 0
            Row { anchors.centerIn: parent; spacing: 2
                Rectangle { width: 2; height: 16; color: Rink.bg } Rectangle { width: 2; height: 16; color: Rink.bg } }
            Rectangle { anchors.fill: parent; anchors.margins: -3; radius: g.radius + 3; color: "transparent"; border.color: Rink.strong; border.width: 2; visible: g.activeFocus }
            activeFocusOnTab: true
            Keys.onPressed: e => {
                if (e.key !== Qt.Key_Left && e.key !== Qt.Key_Right) return
                e.accepted = true
                stepped((e.key === Qt.Key_Left ? -1 : 1) * (e.modifiers & Qt.ShiftModifier ? 1 : 0.1))
            }
            MouseArea {
                anchors.fill: parent; anchors.margins: -5
                preventStealing: true
                cursorShape: Qt.SizeHorCursor
                property real off: 0
                property real downX: 0
                property bool dragging: false
                onPressed: m => { g.forceActiveFocus(); const p = mapToItem(box, m.x, 0).x; downX = p; off = tl.xOf(g.rest) - p; dragging = false }
                onPositionChanged: m => {
                    if (!pressed) return
                    const p = mapToItem(box, m.x, 0).x
                    if (!dragging && Math.abs(p - downX) < 3) return
                    dragging = true
                    g.at = Math.max(g.lo, Math.min(g.hi, tl.sOf(p + off)))
                }
                // sent once, when it is let go: Spotify is asked no more than that
                onReleased: { if (dragging && g.at >= 0) g.moved(g.at); g.at = -1 }
                onCanceled: g.at = -1
            }
        }
        Grip { id: startGrip; objectName: "start-grip"; x: tl.xOf(tl.a) - width; rest: tl.start; lo: 0; hi: Math.max(0, tl.b - 0.5)
               onMoved: to => tl.moveStart(to); onStepped: by => tl.stepStart(by) }
        Grip { id: endGrip; objectName: "end-grip"; x: tl.xOf(tl.b); rest: tl.end > 0 ? tl.end : tl.length; lo: Math.min(tl.length, tl.a + 0.5); hi: tl.length
               onMoved: to => tl.moveEnd(to); onStepped: by => tl.stepEnd(by) }
    }
    Rectangle { objectName: "playhead"; visible: tl.head >= 0 && tl.length > 0; x: tl.xOf(tl.head) - 1; y: box.y - 4; width: 2; height: box.height + 8; color: Rink.strong }
    Txt { objectName: "now-value"; visible: tl.head >= 0; text: tl.head >= 0 ? Util.fmt1(tl.head) : "–"; num: true; px: 13; font.weight: Font.DemiBold; color: Rink.strong
          anchors.bottom: parent.bottom; x: Math.max(0, Math.min(tl.width - width, tl.xOf(tl.head) - width / 2)) }
}
