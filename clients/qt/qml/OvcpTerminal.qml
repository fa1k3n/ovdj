import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Ovdj.Core

// The hidden OVCP terminal (DC-17 to DC-20): a window of its own onto the app's OVCP connection. It shows every line
// the connection sends and gets, and sends typed lines through it. Never shown on the operator screens.
Window {
    id: term
    title: Names.desktop + " · " + Names.protocol
    width: 980; height: 620
    minimumWidth: 640; minimumHeight: 360
    visible: true
    transientParent: null
    color: c.bg

    // a debug console: one dark look whatever the skin
    readonly property var c: ({
        bg: "#002b36", panel: "#073642", panel2: "#0b4050", line: "#1a4d5a", ink: "#93a1a1", strong: "#eee8d5",
        mute: "#657b83", acc: "#2075b0", onAcc: "#fdf6e3", sentArrow: "#268bd2", ok: "#859900", error: "#dc322f",
        event: "#2aa198", eventBody: "#5e9e98", time: "#586e75", warn: "#b58900", note: "#6c71c4"
    })
    readonly property string mono: "Noto Sans Mono"
    readonly property int maxBody: 40

    property bool paused: false
    property var history: []
    property int histAt: -1
    property string draft: ""
    property var cands: []
    property int candStart: 0
    property int sel: 0
    property bool completing: false

    function kindColor(k) { return k === "ok" ? c.ok : k === "error" ? c.error : k === "event" ? c.event : k === "note" ? c.note : c.strong }
    function arrowColor(k) { return k === "sent" ? c.sentArrow : kindColor(k) }
    function follow() { if (!paused) list.positionViewAtEnd() }
    function setLine(text, cursor) {
        completing = true
        input.text = text
        input.cursorPosition = cursor
        completing = false
    }

    function send() {
        const line = input.text.trim()
        if (line === "") return
        OvcpLog.send(line)
        if (history[history.length - 1] !== line) history.push(line)
        histAt = -1
        cands = []
        setLine("", 0)
        paused = false
        follow()
    }
    function browse(step) {
        if (history.length === 0) return
        if (histAt < 0) { draft = input.text; histAt = history.length }
        histAt = Math.max(0, Math.min(history.length, histAt + step))
        const t = histAt === history.length ? draft : history[histAt]
        if (histAt === history.length) histAt = -1
        setLine(t, t.length)
    }
    function complete() {
        const r = OvcpCompletion.completeLine(input.text, input.cursorPosition)
        setLine(r.line, r.cursor)
        cands = r.candidates.length > 1 ? r.candidates : []
        candStart = r.start
        sel = 0
    }
    function pick(i) {
        const r = OvcpCompletion.applyCandidate(input.text, input.cursorPosition, candStart, cands[i].insert)
        cands = []
        setLine(r.line, r.cursor)
    }

    onVisibleChanged: if (visible) { input.forceActiveFocus(); Qt.callLater(follow) }
    Component.onCompleted: { input.forceActiveFocus(); Qt.callLater(follow) }

    component TBtn: Rectangle {
        id: b
        property string text
        property bool on: false
        /// on: an outline in the warning colour instead of a filled button
        property bool outline: false
        signal clicked()
        width: label.implicitWidth + 20; height: 28; radius: 6
        color: on && !outline ? c.acc : "transparent"
        border.color: on ? (outline ? c.warn : c.acc) : c.line
        Text { id: label; anchors.centerIn: parent; text: b.text; textFormat: Text.PlainText; font.pixelSize: 12
               color: b.on ? (b.outline ? c.warn : c.onAcc) : c.ink }
        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: b.clicked() }
    }

    Item {
        objectName: "term-root"
        anchors.fill: parent

        Rectangle {
            id: bar
            width: parent.width; height: 42; color: c.panel
            Row {
                x: 12; anchors.verticalCenter: parent.verticalCenter; spacing: 10
                Rectangle { width: 8; height: 8; radius: 4; anchors.verticalCenter: parent.verticalCenter; color: Ovcp.connected ? c.ok : c.error }
                Text { text: Names.protocol; color: c.strong; font.bold: true; font.pixelSize: 14; anchors.verticalCenter: parent.verticalCenter }
                Text { objectName: "term-address"; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText
                       text: Ovcp.address + " · " + Ovcp.name + (Ovcp.connected ? "" : " · " + qsTr("not connected"))
                       color: Ovcp.connected ? c.mute : c.error; font.family: term.mono; font.pixelSize: 12 }
            }
            Row {
                anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; spacing: 8
                Row {
                    TBtn { objectName: "term-filter-all"; text: qsTr("All"); on: !OvcpLog.hideTime; onClicked: OvcpLog.hideTime = false }
                    TBtn { objectName: "term-filter-notime"; text: qsTr("No TIME"); on: OvcpLog.hideTime; onClicked: OvcpLog.hideTime = true }
                }
                TBtn { objectName: "term-keepalive"; text: qsTr("Keepalive"); on: OvcpLog.showKeepalive
                       onClicked: OvcpLog.showKeepalive = !OvcpLog.showKeepalive }
                TBtn { objectName: "term-pause"; text: term.paused ? qsTr("Paused ⏸") : qsTr("Pause"); on: term.paused; outline: true
                      onClicked: { term.paused = !term.paused; term.follow() } }
                TBtn { objectName: "term-copy"; text: qsTr("Copy"); onClicked: OvcpLog.copy() }
                TBtn { objectName: "term-clear"; text: qsTr("Clear"); onClicked: OvcpLog.clear() }
            }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: c.line }
        }

        ListView {
            id: list
            objectName: "term-log"
            anchors.top: bar.bottom; anchors.bottom: inputBar.top
            anchors.topMargin: 6; anchors.bottomMargin: 4
            width: parent.width
            clip: true
            model: OvcpLog
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { }
            onCountChanged: Qt.callLater(term.follow)
            delegate: Row {
                id: row
                required property string time
                required property string arrow
                required property string kind
                required property string head
                required property var body
                required property string tag
                readonly property bool inline: body.length === 1
                leftPadding: 12; width: list.width - 12; spacing: 10
                Text { text: row.time; color: c.time; font.family: term.mono; font.pixelSize: 13 }
                Text { text: row.arrow; width: 16; horizontalAlignment: Text.AlignHCenter; color: term.arrowColor(row.kind)
                       font.pixelSize: 15; font.bold: true }
                Column {
                    width: row.width - x - 12
                    Item {
                        width: parent.width; height: headText.height
                        Text {
                            id: headText
                            width: Math.min(implicitWidth, parent.width - tagText.implicitWidth - 12)
                            elide: Text.ElideRight; textFormat: Text.PlainText
                            font.family: term.mono; font.pixelSize: 13; color: term.kindColor(row.kind)
                            text: row.head + (row.inline ? "  " + row.body[0] : "")
                        }
                        // the REQ id, dimmed
                        Text {
                            id: tagText
                            x: headText.width + 12
                            textFormat: Text.PlainText; font.family: term.mono; font.pixelSize: 12; color: c.mute
                            anchors.baseline: headText.baseline
                            text: row.tag
                        }
                    }
                    Repeater {
                        model: row.inline ? [] : row.body.slice(0, term.maxBody)
                        Text { required property string modelData
                               width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; leftPadding: 16
                               font.family: term.mono; font.pixelSize: 13; color: row.kind === "event" ? c.eventBody : c.ink
                               text: modelData }
                    }
                    Text { visible: !row.inline && row.body.length > term.maxBody; leftPadding: 16; color: c.mute
                           font.family: term.mono; font.pixelSize: 13; text: qsTr("… %1 more (Copy has them all)").arg(row.body.length - term.maxBody) }
                }
            }
        }

        Rectangle {
            id: inputBar
            anchors.bottom: foot.top
            width: parent.width; height: 38; color: c.panel
            Rectangle { width: parent.width; height: 1; color: c.line }
            Text { id: prompt; x: 12; anchors.verticalCenter: parent.verticalCenter; text: "ovcp>"; color: c.acc; font.family: term.mono; font.pixelSize: 13 }
            TextInput {
                id: input
                objectName: "term-input"
                anchors.left: prompt.right; anchors.leftMargin: 8; anchors.right: parent.right; anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                color: c.strong; selectionColor: c.acc; selectedTextColor: c.onAcc
                font.family: term.mono; font.pixelSize: 13
                focus: true; clip: true
                onTextChanged: if (!term.completing) term.cands = []
                Keys.onPressed: (e) => {
                    const open = term.cands.length > 0
                    if (e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) {
                        if (open) term.sel = (term.sel + (e.key === Qt.Key_Backtab ? term.cands.length - 1 : 1)) % term.cands.length
                        else term.complete()
                        e.accepted = true
                    } else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) {
                        if (open) term.pick(term.sel); else term.send()
                        e.accepted = true
                    } else if (e.key === Qt.Key_Up) {
                        if (open) term.sel = (term.sel + term.cands.length - 1) % term.cands.length; else term.browse(-1)
                        e.accepted = true
                    } else if (e.key === Qt.Key_Down) {
                        if (open) term.sel = (term.sel + 1) % term.cands.length; else term.browse(1)
                        e.accepted = true
                    } else if (e.key === Qt.Key_Escape) {
                        term.cands = []
                        e.accepted = true
                    }
                }
            }
        }

        Text {
            id: foot
            anchors.bottom: parent.bottom
            width: parent.width; height: 22; leftPadding: 12; verticalAlignment: Text.AlignVCenter
            color: c.mute; font.pixelSize: 11
            text: qsTr("Tab complete · ↑↓ history · Enter send · Esc close the list · Ctrl+Shift+T hide")
            Rectangle { anchors.fill: parent; z: -1; color: c.panel }
        }

        // the candidates, over the log, at the word being completed
        Rectangle {
            id: popup
            objectName: "term-completions"
            visible: term.cands.length > 1
            readonly property int rowH: 24
            // a streaming track shows as "title – artist" (#42): room for it
            width: Math.min(parent.width - 16, term.cands.some(x => x.label) ? 560 : 320)
            height: Math.min(term.cands.length, 10) * rowH + 8
            x: Math.min(parent.width - width - 8, input.x + input.positionToRectangle(term.candStart).x - 10)
            y: inputBar.y - height - 4
            radius: 6; color: c.panel2; border.color: c.line
            ListView {
                id: candList
                anchors.fill: parent; anchors.margins: 4
                clip: true
                model: term.cands
                currentIndex: term.sel
                onCurrentIndexChanged: positionViewAtIndex(currentIndex, ListView.Contain)
                delegate: Rectangle {
                    required property var modelData
                    required property int index
                    objectName: "term-cand-" + index
                    property string text: modelData.label || modelData.insert
                    width: candList.width; height: popup.rowH
                    color: index === term.sel ? c.acc : "transparent"
                    Text { x: 8; anchors.verticalCenter: parent.verticalCenter; text: modelData.label || modelData.insert; textFormat: Text.PlainText
                           width: parent.width - 16 - hintText.contentWidth - 12; elide: Text.ElideRight
                           font.family: term.mono; font.pixelSize: 13; color: index === term.sel ? c.onAcc : c.strong }
                    Text { id: hintText; anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                           width: parent.width * (modelData.label ? 0.3 : 0.5); horizontalAlignment: Text.AlignRight; elide: Text.ElideRight; textFormat: Text.PlainText
                           text: modelData.hint; font.family: term.mono; font.pixelSize: 12; color: index === term.sel ? "#d7e6f0" : c.mute }
                    MouseArea { anchors.fill: parent; onClicked: { term.pick(index); input.forceActiveFocus() } }
                }
            }
        }
    }
}
