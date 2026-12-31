import QtQuick
import QtQuick.Dialogs
import Ovdj.Core

// Setup › Admin (#232; design/ux/232-saved.png), only on an admin's screen: every song the arena heard, saved for the reports to STIM
// and SAMI; whether that list was changed; a private session; and who else may see this.
Column {
    id: ad
    property bool open: false
    property string what: "game"    // "game", "all" or "days"
    property int game: 0            // 0: the newest
    property bool older: false
    readonly property var games: Admin.games
    readonly property var at: games.find(g => g.game === game) || games[0] || null
    readonly property bool daysOk: Admin.isDay(from.text) && Admin.isDay(to.text) && from.text <= to.text
    // whose songs were played in what is chosen (#403)
    readonly property string span: !open || !at || (what === "days" && !daysOk) ? "" : JSON.stringify([what === "game" ? at.game : 0, what === "days" ? from.text : "", what === "days" ? to.text : ""])
    onSpanChanged: if (span) Admin.sponsorsIn(...JSON.parse(span))
    property string sponsor: ""     // empty: each of them
    readonly property string forOne: Admin.sponsors.some(s => s.name === sponsor) ? sponsor : ""
    spacing: 14
    onOpenChanged: if (open) Admin.refresh()
    Component.onCompleted: if (open) Admin.refresh()

    component Says: Column {
        property var is
        property string name
        visible: !!is.text
        width: parent.width; spacing: 3
        Txt { objectName: name; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: is.bad ? Rink.danger : Rink.ok; text: is.text || "" }
        Txt { objectName: name + "-more"; visible: text !== ""; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: is.bad ? Rink.ink : Rink.warn; text: is.more || "" }
    }
    component Hint: Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute }

    Panel {
        objectName: "admin-played"
        width: parent.width; height: playedCol.height + 60
        title: qsTr("What was played")
        accent: Rink.acc
        Column {
            id: playedCol
            width: parent.width; spacing: 8
            Hint { text: qsTr("Every song the arena hears is written down, for the reports to STIM and SAMI. Choose a game, or some days.") }
            Txt { objectName: "admin-none"; visible: !ad.games.length; px: 14; text: qsTr("No songs have been played yet") }
            Repeater {
                model: ad.older ? ad.games : ad.games.slice(0, 3)
                Rectangle {
                    id: row
                    required property var modelData
                    required property int index
                    readonly property bool on: ad.what === "game" && !!ad.at && ad.at.game === modelData.game
                    property bool checked: on
                    property string text: modelData.shown + " " + modelData.teams + " " + many.text
                    objectName: "admin-game-" + index
                    width: playedCol.width; height: 40; radius: Rink.radius; color: Rink.panel2
                    border.width: on || activeFocus ? 2 : 1; border.color: on || activeFocus ? Rink.acc : Rink.line
                    activeFocusOnTab: true
                    function pick() { ad.what = "game"; ad.game = modelData.game }
                    Keys.onReturnPressed: pick()
                    Keys.onSpacePressed: pick()
                    Txt { id: day; x: 12; width: 100; anchors.verticalCenter: parent.verticalCenter; px: 14; num: true; text: row.modelData.shown }
                    Txt { anchors.left: day.right; anchors.right: many.left; anchors.margins: 10; anchors.verticalCenter: parent.verticalCenter; px: 15; font.weight: Font.DemiBold
                          color: row.modelData.teams ? Rink.strong : Rink.mute; text: row.modelData.teams || qsTr("No teams") }
                    Txt { id: many; anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; px: 13; num: true; color: Rink.mute
                          text: row.modelData.songs === 1 ? qsTr("1 song") : qsTr("%1 songs").arg(row.modelData.songs) }
                    Hit { onClicked: row.pick() }
                }
            }
            Flow { visible: ad.games.length > 0; width: parent.width; spacing: 8
                Btn { objectName: "admin-older"; visible: ad.games.length > 3; height: 32; size: 13; text: ad.older ? qsTr("Fewer games") : qsTr("Older games"); onClicked: ad.older = !ad.older }
                Btn { objectName: "admin-all"; height: 32; size: 13; kind: ad.what === "all" ? "acc" : ""; text: qsTr("All games"); onClicked: ad.what = "all" }
                Btn { objectName: "admin-days"; height: 32; size: 13; kind: ad.what === "days" ? "acc" : ""; text: qsTr("Some days"); onClicked: ad.what = "days" }
                Field { id: from; objectName: "admin-from"; visible: ad.what === "days"; width: 130; height: 32; maximumLength: 10; font.pixelSize: 14
                        text: Qt.formatDate(new Date(), "yyyy-MM-01") }
                Txt { visible: ad.what === "days"; height: 32; px: 14; text: qsTr("to") }
                Field { id: to; objectName: "admin-to"; visible: ad.what === "days"; width: 130; height: 32; maximumLength: 10; font.pixelSize: 14
                        text: Qt.formatDate(new Date(), "yyyy-MM-dd") }
                Txt { objectName: "admin-days-wrong"; visible: ad.what === "days" && !ad.daysOk; height: 32; px: 13; color: Rink.warn; text: qsTr("Write the days as 2026-12-31, the first one first") } }
            Flow { visible: ad.games.length > 0; width: parent.width; spacing: 8
                Btn { objectName: "admin-save"; kind: "acc"; text: qsTr("Save as a spreadsheet…"); enabled: !Admin.busy && (ad.what !== "days" || ad.daysOk); onClicked: saveDlg.ask("CSV") }
                Btn { objectName: "admin-save-text"; text: qsTr("Save as a set list…"); enabled: !Admin.busy && (ad.what !== "days" || ad.daysOk); onClicked: saveDlg.ask("TEXT") } }
            // the report to a sponsor (#403)
            Item { visible: sponsors.visible; width: 1; height: 4 }
            Txt { visible: sponsors.visible; px: 14; font.weight: Font.DemiBold; color: Rink.strong; text: qsTr("For the sponsors") }
            Hint { objectName: "admin-no-sponsor"; visible: sponsors.visible && !Admin.sponsors.length; text: qsTr("Nothing was played for a sponsor then. A song gets its sponsor in Media, and counts from then on.") }
            Flow { id: sponsors; visible: ad.games.length > 0; width: parent.width; spacing: 8
                Btn { objectName: "admin-sponsor-each"; visible: Admin.sponsors.length > 1; height: 32; size: 13; kind: ad.forOne ? "" : "acc"; text: qsTr("All sponsors"); onClicked: ad.sponsor = "" }
                Repeater {
                    model: Admin.sponsors
                    Btn { required property var modelData
                          required property int index
                          objectName: "admin-sponsor-" + index; height: 32; size: 13; kind: ad.forOne === modelData.name || Admin.sponsors.length === 1 ? "acc" : ""; text: modelData.text; onClicked: ad.sponsor = modelData.name }
                } }
            Flow { visible: ad.games.length > 0 && Admin.sponsors.length > 0; width: parent.width; spacing: 8
                Btn { objectName: "admin-save-sponsor"; text: qsTr("Save a sponsor report…"); enabled: !Admin.busy && ad.span !== ""; onClicked: saveDlg.ask("CSV", true) }
                Btn { objectName: "admin-save-sponsor-text"; text: qsTr("Save it as text to print…"); enabled: !Admin.busy && ad.span !== ""; onClicked: saveDlg.ask("TEXT", true) } }
            Says { is: Admin.saved; name: "admin-saved" }
        }
        FileWindow {
            id: saveDlg
            objectName: "admin-save-dialog"
            property string form: "CSV"
            property bool forSponsor: false // not `sponsors`: an id of this page, and an id cannot be set (#431)
            property string whose
            property var of: []
            function ask(format, sponsor) {
                if (visible) return
                form = format; forSponsor = !!sponsor; whose = ad.forOne || (Admin.sponsors.length === 1 ? Admin.sponsors[0].name : "")
                const day = ad.what === "game" ? ad.at.day : ad.what === "days" ? qsTr("%1 to %2").arg(from.text).arg(to.text) : ""
                selectedFile = Util.fileUrl(GameTypes.folder + "/" + (forSponsor ? Admin.sponsorFile(whose, day, format) : Admin.fileName(day, format)))
                of = [ad.what === "game" ? ad.at.game : 0, ad.what === "days" ? from.text : "", ad.what === "days" ? to.text : "", form]
                choose()
            }
            title: forSponsor ? qsTr("Save the sponsor report") : qsTr("Save the songs that were played")
            fileMode: FileDialog.SaveFile
            defaultSuffix: form === "TEXT" ? "txt" : "csv"
            nameFilters: form === "TEXT" ? [qsTr("Text (*.txt)")] : [qsTr("Spreadsheets (*.csv)")]
            onAccepted: {
                forSponsor ? Admin.saveSponsor(whose, ...of, selectedFile) : Admin.save(...of, selectedFile)
            }
        }
    }
    Panel {
        objectName: "admin-check"
        width: parent.width; height: checkCol.height + 60
        title: qsTr("Is the list untouched?")
        accent: Rink.acc
        Column {
            id: checkCol
            width: parent.width; spacing: 8
            Hint { text: qsTr("Finds out whether anything in it was changed or taken away afterwards. With the check sum at the end of an earlier report, also whether that report still holds.") }
            Row { width: parent.width; spacing: 8
                Field { id: sum; objectName: "admin-sum"; width: parent.width - go.width - 8; font.pixelSize: 14; placeholderText: qsTr("Check sum from a report (optional)"); onAccepted: go.clicked() }
                Btn { id: go; objectName: "admin-verify"; height: 40; kind: "acc"; text: qsTr("Check"); enabled: !Admin.busy; onClicked: Admin.check(sum.text) } }
            Says { is: Admin.checked; name: "admin-checked" }
        }
    }
    Panel {
        objectName: "admin-private"
        width: parent.width; height: privateCol.height + 60
        title: qsTr("Private session")
        accent: Admin.closed ? Rink.warn : Rink.acc
        Column {
            id: privateCol
            width: parent.width; spacing: 8
            Toggle { objectName: "toggle-private"; on: Admin.closed; enabled: !OvcpViews.playing; opacity: enabled ? 1 : .5
                     text: on ? qsTr("Private: songs are not written down, until the next new game") : qsTr("Songs are written down")
                     onToggled: Admin.setClosed(!Admin.closed) }
            Hint { objectName: "admin-private-hint"; px: 12
                   text: OvcpViews.playing ? qsTr("Stop the music to change it.") : qsTr("For a training or a party that is not to be reported. The list says that it was off, and when.") }
        }
    }
    Panel {
        objectName: "admin-screens"
        width: parent.width; height: whoCol.height + 60
        title: qsTr("Who may see this")
        accent: Rink.acc
        Column {
            id: whoCol
            width: parent.width; spacing: 8
            Hint { text: qsTr("The computer that runs Engine always may. Other devices only when they are chosen here.") }
            Txt { objectName: "admin-nobody"; visible: !Admin.screens.length; px: 14; text: qsTr("No other devices are paired") }
            Repeater {
                model: Admin.screens
                Rectangle {
                    id: who
                    required property var modelData
                    required property int index
                    objectName: "admin-screen-" + index
                    property string text: modelData.name
                    width: whoCol.width; height: 40; radius: Rink.radius; color: Rink.panel2; border.width: 1; border.color: Rink.line
                    Txt { x: 12; width: parent.width - may.width - 36; anchors.verticalCenter: parent.verticalCenter; px: 15; font.weight: Font.DemiBold; color: Rink.strong
                          text: who.modelData.me ? qsTr("%1 (this computer)").arg(who.modelData.name) : who.modelData.name }
                    Toggle { id: may; objectName: who.objectName + "-may"; anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                             on: who.modelData.admin; text: on ? qsTr("Admin") : qsTr("No"); onToggled: Admin.setAdmin(who.modelData.name, !who.modelData.admin) }
                }
            }
        }
    }
}
