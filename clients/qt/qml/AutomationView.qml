import QtQuick
import QtQuick.Controls.Basic
import Ovdj.Core

// What the engine does by itself (#335): the automations at the left, on or off, and at the right the settings of the one chosen,
// the scripts to make one of, or a script as it is written. Under them what they did.
Item {
    id: v
    objectName: "view-automation"
    property bool adding: false // the scripts to choose from are shown
    property bool here: true // kept while another page is shown (#416)
    onHereChanged: if (!here) adding = false
    readonly property var one: Automations.chosen
    readonly property var reading: Automations.reading
    readonly property string shows: reading.id ? "script" : one.script ? "one" : adding || !Automations.instances.length ? "scripts" : ""

    // whose a field's value is, and its key: on two lines, as a script's name may have spaces
    function oneOf(whose) { return whose.slice(0, whose.indexOf("\n")) }

    component Note: Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute }

    Panel {
        id: left
        width: Math.round(parent.width * 0.42); height: parent.height
        title: qsTr("Automations · %1").arg(Automations.instances.length)
        Btn { objectName: "auto-add"; anchors.right: parent.right; y: -30; height: 32; size: 13; kind: "acc"; text: qsTr("+ Add"); enabled: Automations.known
              onClicked: { Automations.drop(); v.adding = true } }
        Note { objectName: "auto-note"; y: 14; visible: !Automations.known || !Automations.instances.length
               text: !Automations.known ? qsTr("Engine has no automation: it is older than this app, or it cannot be reached.")
                                        : qsTr("Nothing runs by itself yet. Choose what is to be done at the right.") }
        ListView {
            id: list
            objectName: "auto-list"
            anchors.fill: parent; anchors.topMargin: 12
            clip: true; spacing: 6; boundsBehavior: Flickable.StopAtBounds
            model: Rows { of: Automations.instances.length }
            delegate: Rectangle {
                id: row
                required property int index
                readonly property var it: Automations.instances[index] || ({})
                readonly property bool current: v.one.id === it.id && v.shows === "one"
                readonly property string named: "auto-" + (index + 1)
                objectName: named
                width: Math.floor(list.width); height: 62; radius: Rink.radius
                color: current ? Rink.panel2 : "transparent"
                border.width: 1; border.color: current ? Rink.acc : Rink.line
                Hit { onClicked: Automations.choose(row.it.id) }
                Toggle { id: sw; objectName: row.named + "-on"; x: 12; anchors.verticalCenter: parent.verticalCenter; on: !!row.it.on; onToggled: Automations.setOn(row.it.id, !row.it.on) }
                Column {
                    anchors.left: sw.right; anchors.leftMargin: 6; anchors.right: fired.left; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                    spacing: 2
                    Txt { objectName: row.named + "-name"; width: parent.width; px: 16; font.weight: Font.DemiBold; color: Rink.strong; text: row.it.title || "" }
                    Txt { objectName: row.named + "-says"; width: parent.width; px: 13; visible: text !== ""; color: row.it.error ? Rink.danger : Rink.mute
                          text: row.it.error ? qsTr("Off: %1").arg(row.it.error) : row.it.says || "" }
                }
                Txt { id: fired; objectName: row.named + "-fired"; anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                      num: !!row.it.fired; px: 13; color: Rink.mute; text: row.it.fired || qsTr("Not yet") }
            }
        }
    }

    Panel {
        id: right
        anchors.left: left.right; anchors.leftMargin: 14; anchors.right: parent.right
        height: parent.height - logPanel.height - 14
        title: v.shows === "script" ? v.reading.file : v.shows === "one" ? (v.one.id ? v.one.title : qsTr("New: %1").arg(v.one.title)) : v.shows === "scripts" ? qsTr("Add an automation") : qsTr("Settings")

        Note { visible: v.shows === ""; y: 14; text: qsTr("Choose one at the left to see and change its settings.") }

        // ---------- the scripts to choose from ----------
        Item {
            anchors.fill: parent; visible: v.shows === "scripts" && Automations.known
            ListView {
                id: scripts
                anchors.fill: parent; anchors.topMargin: 12; anchors.bottomMargin: where.height + 8
                clip: true; spacing: 8; boundsBehavior: Flickable.StopAtBounds
                model: Automations.scripts
                delegate: Rectangle {
                    id: s
                    required property var modelData
                    width: scripts.width; height: Math.max(56, words.height + 18); radius: Rink.radius
                    color: "transparent"; border.width: 1; border.color: Rink.line
                    Column {
                        id: words
                        x: 12; anchors.verticalCenter: parent.verticalCenter; width: s.width - buttons.width - 36; spacing: 2
                        Txt { objectName: "script-" + s.modelData.id + "-name"; width: parent.width; px: 15; font.weight: Font.DemiBold; color: Rink.strong; text: s.modelData.title }
                        Note { objectName: "script-" + s.modelData.id + "-about"; color: s.modelData.error ? Rink.danger : Rink.mute
                               text: s.modelData.error ? qsTr("It cannot be used: %1").arg(s.modelData.error)
                                   : (s.modelData.shipped ? "" : qsTr("Your own: %1.lua").arg(s.modelData.id) + (s.modelData.about ? " · " : "")) + s.modelData.about }
                    }
                    Row {
                        id: buttons
                        anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; spacing: 6
                        Btn { objectName: "script-" + s.modelData.id + "-show"; height: 32; size: 13; text: qsTr("Show"); onClicked: Automations.read(s.modelData.id) }
                        Btn { objectName: "script-" + s.modelData.id + "-add"; height: 32; size: 13; kind: "acc"; text: qsTr("Choose"); enabled: !s.modelData.error; onClicked: Automations.begin(s.modelData.id) }
                    }
                }
            }
            Note { id: where; objectName: "auto-folder"; anchors.bottom: parent.bottom; px: 12; visible: Automations.folder !== ""; wrapMode: Text.Wrap
                   text: qsTr("Your own scripts are kept in %1 on the computer that runs Engine; change them there.").arg(Automations.folder) }
        }

        // ---------- the settings ----------
        Item {
            anchors.fill: parent; visible: v.shows === "one"
            Btn { objectName: "auto-script"; anchors.right: parent.right; y: -30; height: 32; size: 13; text: qsTr("Show the script"); onClicked: Automations.read(v.one.script) }
            Flickable {
                id: flick
                objectName: "auto-settings"
                anchors.fill: parent; anchors.topMargin: 12; anchors.bottomMargin: 46
                contentHeight: fields.height; clip: true; boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: flick.contentHeight > flick.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }
                Column {
                    id: fields
                    width: flick.width - 12; spacing: 14
                    Note { objectName: "auto-error"; visible: !!v.one.error; color: Rink.danger; text: qsTr("It is off: %1").arg(v.one.error || "") }
                    Note { visible: !v.one.id && !!v.one.about; text: v.one.about || "" }
                    Column {
                        visible: !!v.one.id; width: parent.width; spacing: 5
                        Txt { px: 13; color: Rink.mute; text: qsTr("Name") }
                        TypedField { objectName: "auto-name"; width: Math.min(360, parent.width); implicitHeight: 34; font.pixelSize: 15; maximumLength: 60; placeholderText: v.one.plain || ""
                                value: v.one.own || ""; whose: v.one.whose || ""
                                onTyped: (text, whose) => Automations.rename(text, whose)
                                onDone: v.forceActiveFocus() }
                    }
                    Repeater {
                        // the rows stay while a value changes, so that a field keeps the keys
                        model: Rows { of: (v.one.fields || []).length }
                        Column {
                            id: f
                            required property int index
                            readonly property var is: (v.one.fields || [])[index] || ({ of: [] })
                            readonly property string named: "auto-set-" + is.key
                            // the row stays when another automation is chosen, and may be another setting then
                            readonly property string whose: (v.one.whose || "") + "\n" + (is.key || "")
                            function keyOf(whose) { return whose.slice(whose.indexOf("\n") + 1) }
                            width: fields.width; spacing: 5
                            Txt { px: 13; color: Rink.mute; visible: f.is.type !== "toggle"; text: f.is.label || "" }
                            Flow {
                                visible: f.is.type === "lane"; width: parent.width; spacing: 6
                                Btn { objectName: f.named + "-none"; visible: !!f.is.optional; height: 32; size: 13; text: qsTr("None"); kind: f.is.value ? "" : "acc"; onClicked: Automations.set(f.is.key, null) }
                                Repeater {
                                    model: f.is.type === "lane" ? OvcpViews.lanes.filter(l => l.addr !== f.is.but) : []
                                    Btn { required property var modelData
                                          objectName: f.named + "-" + modelData.addr; height: 32; size: 13; text: modelData.name; mark: modelData.icon || "music"; tint: Rink.lane(modelData.color)
                                          kind: f.is.value === modelData.addr ? "acc" : ""; onClicked: Automations.set(f.is.key, modelData.addr) }
                                }
                            }
                            Flow {
                                visible: f.is.type === "choice"; width: parent.width; spacing: 6
                                Repeater {
                                    model: f.is.of
                                    Btn { required property var modelData
                                          objectName: f.named + "-" + modelData.value; height: 32; size: 13; text: modelData.label; kind: f.is.value === modelData.value ? "acc" : ""
                                          onClicked: Automations.set(f.is.key, modelData.value) }
                                }
                            }
                            Row {
                                visible: f.is.type === "seconds" || f.is.type === "number"; spacing: 6
                                Btn { objectName: f.named + "-less"; width: 34; height: 32; size: 16; text: "−"; onClicked: Automations.step(f.is.key, -1) }
                                ValueField { name: f.named; wide: 84; label: ""; anchors.verticalCenter: parent.verticalCenter; value: f.is.text || ""
                                             whose: f.whose; onTyped: (t, whose) => Automations.type(f.keyOf(whose), t, v.oneOf(whose)); onStepped: by => Automations.step(f.is.key, by); onDone: v.forceActiveFocus() }
                                Btn { objectName: f.named + "-more"; width: 34; height: 32; size: 16; text: "+"; onClicked: Automations.step(f.is.key, 1) }
                            }
                            ValueField { visible: f.is.type === "text" || f.is.type === "time"; name: f.named + "-text"; label: ""; wide: f.is.type === "time" ? 84 : Math.min(360, f.width); value: f.is.text || ""
                                         whose: f.whose; onTyped: (t, whose) => Automations.set(f.keyOf(whose), t === "" ? null : t, v.oneOf(whose)); onDone: v.forceActiveFocus() }
                            PlayersList { visible: f.is.type === "players"; width: parent.width; key: f.is.key || ""; named: f.named; side: f.is.side || ""; players: f.is.type === "players" && f.is.value ? f.is.value : [] }
                            Toggle { objectName: f.named + "-toggle"; visible: f.is.type === "toggle"; on: f.is.value === true; text: f.is.label || ""; onToggled: Automations.set(f.is.key, !on) }
                        }
                    }
                }
            }
            Btn { objectName: "auto-remove"; visible: !!v.one.id; anchors.bottom: parent.bottom; anchors.right: parent.right; height: 34; size: 13; border.color: Rink.danger; text: qsTr("Remove")
                  onClicked: { Automations.remove(v.one.id); v.adding = false } }
            Row {
                visible: v.shows === "one" && !v.one.id; anchors.bottom: parent.bottom; anchors.right: parent.right; spacing: 8
                Txt { anchors.verticalCenter: parent.verticalCenter; visible: !v.one.ready; px: 13; color: Rink.mute; text: qsTr("Choose what is missing first") }
                Btn { objectName: "auto-cancel"; height: 34; size: 13; text: qsTr("Cancel"); onClicked: Automations.drop() }
                // what is typed and not taken yet belongs to it
                Btn { objectName: "auto-make"; height: 34; size: 13; kind: "acc"; enabled: !!v.one.ready; text: qsTr("Add it"); onClicked: { v.forceActiveFocus(); v.adding = false; Automations.add() } }
            }
        }

        // ---------- a script as it is written ----------
        Item {
            anchors.fill: parent; visible: v.shows === "script"
            Btn { objectName: "script-back"; anchors.right: parent.right; y: -30; height: 32; size: 13; text: qsTr("Back"); onClicked: Automations.closeReading() }
            Note { id: whose; objectName: "script-whose"; y: 12
                   text: v.reading.shipped ? qsTr("It came with the program and cannot be changed.")
                                           : qsTr("It is your own, kept in %1 on the computer that runs Engine; change it there.").arg(Automations.folder) }
            Rectangle {
                anchors.fill: parent; anchors.topMargin: whose.y + whose.height + 10
                color: Rink.bg; radius: Rink.radius; border.width: 1; border.color: Rink.line
                Flickable {
                    id: code
                    anchors.fill: parent; anchors.margins: 10; clip: true; boundsBehavior: Flickable.StopAtBounds
                    contentWidth: lines.implicitWidth; contentHeight: lines.implicitHeight
                    TextEdit { id: lines; objectName: "script-text"; readOnly: true; selectByMouse: true; textFormat: TextEdit.PlainText; color: Rink.ink; selectionColor: Rink.acc; selectedTextColor: Rink.accInk
                               font.family: OvcpLook.mono; font.pixelSize: 13; text: v.reading.text || "" }
                    ScrollBar.vertical: ScrollBar {}
                    ScrollBar.horizontal: ScrollBar {}
                }
            }
        }
    }

    // the alerts there have been (#414), beside what else the scripts did
    Panel {
        id: logPanel
        anchors.left: right.left; anchors.bottom: parent.bottom
        width: Math.round((right.width - 12) * 0.45)
        height: Math.round(Math.max(130, parent.height * 0.24))
        title: qsTr("Alerts")
        LogList { objectName: "auto-alerts"; named: "auto-alert-"; names: false; model: Automations.alerted }
        Note { visible: !Automations.alerted.length; text: qsTr("No alerts yet.") }
    }
    Panel {
        anchors.left: logPanel.right; anchors.leftMargin: 12; anchors.right: right.right; anchors.bottom: parent.bottom; height: logPanel.height
        title: qsTr("What they did")
        LogList { objectName: "auto-log"; named: "auto-log-"; model: Automations.log }
        Note { visible: !Automations.log.length; text: qsTr("Nothing yet.") }
    }

    component LogList: ListView {
        id: logs
        property string named
        property bool names: true
        anchors.fill: parent
        clip: true; boundsBehavior: Flickable.StopAtBounds
        delegate: Row {
            id: l
            required property var modelData
            required property int index
            width: logs.width; height: 24; spacing: 12
            Txt { width: 62; height: parent.height; num: true; px: 12; color: Rink.mute; text: l.modelData.time }
            Txt { objectName: logs.named + l.index + "-name"; visible: logs.names; width: Math.min(230, logs.width * 0.35); height: parent.height; px: 13; font.weight: Font.DemiBold; color: Rink.strong; text: l.modelData.title }
            Txt { objectName: logs.named + l.index; width: parent.width - x; height: parent.height; px: 13; color: l.modelData.bad ? Rink.danger : Rink.mute; text: l.modelData.text }
        }
        ScrollBar.vertical: ScrollBar {}
    }
}
