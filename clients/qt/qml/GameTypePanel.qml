import QtQuick
import QtQuick.Dialogs
import QtCore
import RinkDJ.Core

// Settings › Game type on RCP (#49, #65), as the web screen's Setup › Game type (design/ux/49-gametype-*.png): the
// pads now; a game type shipped with the app or a file, previewed, then loaded once confirmed; this setup saved as
// a file. Complexity stays here, never on In-game.
Panel {
    id: gt
    objectName: "gametype"
    title: qsTr("Game type")
    accent: Rink.acc
    height: col.height + 60
    readonly property var p: GameTypes.preview
    readonly property string docs: StandardPaths.writableLocation(StandardPaths.DocumentsLocation)

    FileDialog {
        id: openDlg
        title: qsTr("Load a game type")
        nameFilters: [qsTr("Game types (*.json)")]
        currentFolder: gt.docs
        onAccepted: GameTypes.loadFile(selectedFile)
    }
    FileDialog {
        id: saveDlg
        title: qsTr("Save this setup")
        fileMode: FileDialog.SaveFile
        nameFilters: [qsTr("Game types (*.json)")]
        currentFolder: gt.docs
        onAccepted: GameTypes.save(saveName.text, selectedFile)
    }

    Column {
        id: col
        width: parent.width
        spacing: 12
        Txt { width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.mute
              text: qsTr("The pads of a game and the songs prepared on them. Load one before the game, save yours to use again next week.") }

        // the preview: what loading would do, then Load or Cancel; or what was loaded; or why it was not
        Rectangle {
            id: prev
            objectName: "gametype-preview"
            visible: !!gt.p.kind
            width: parent.width; height: visible ? prevCol.height + 28 : 0
            radius: Rink.radius
            color: Rink.panel2
            border.width: 1; border.color: gt.p.kind === "error" ? Rink.danger : Rink.acc
            Column {
                id: prevCol
                x: 14; y: 14; width: parent.width - 28
                spacing: 8
                Txt { objectName: "gametype-preview-head"; u: true; px: 11; font.weight: Font.DemiBold; color: Rink.mute
                      text: gt.p.kind === "error" ? (gt.p.title || qsTr("Not loaded")) : gt.p.kind === "done" ? qsTr("Loaded") : qsTr("Load this game type?") }
                Txt { objectName: "gametype-preview-name"; visible: gt.p.kind !== "error"; text: gt.p.name || ""; px: 20; font.weight: Font.Bold; color: Rink.strong }
                Txt { visible: !!gt.p.description && gt.p.kind === "preview"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone
                      text: gt.p.description || ""; px: 13; color: Rink.ink }
                Txt { visible: gt.p.kind === "preview"; u: true; px: 11; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("The pads after") }
                Flow { visible: gt.p.kind === "preview"; width: parent.width; spacing: 8
                    Repeater { model: gt.p.after || []
                        LaneChip { required property var modelData; name: modelData.name; icon: modelData.icon; tint: modelData.color; pad: modelData.pad; added: true } } }
                Txt { visible: gt.p.kind === "preview" && (gt.p.gone || []).length > 0; u: true; px: 11; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("Gone") }
                Flow { visible: gt.p.kind === "preview" && (gt.p.gone || []).length > 0; width: parent.width; spacing: 8
                    Repeater { model: gt.p.gone || []
                        LaneChip { required property var modelData; name: modelData.name; icon: modelData.icon; tint: modelData.color; pad: modelData.pad; gone: true } } }
                Txt { objectName: "gametype-missing"; visible: (gt.p.missing || []).length > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.warn
                      text: {
                          const n = (gt.p.missing || []).length
                          const s = n === 1 ? qsTr("1 song is") : qsTr("%1 songs are").arg(n)
                          return s + (gt.p.kind === "done" ? qsTr(" not in this computer's music folder: they show as missing on their pads.")
                                                           : qsTr(" not in this computer's music folder: they will show as missing on their pads."))
                      } }
                Txt { visible: (gt.p.missing || []).length > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 11; color: Rink.mute
                      text: (gt.p.missing || []).join(" · ") }
                Txt { visible: gt.p.kind === "done" && (gt.p.missing || []).length === 0; text: qsTr("Every song was found."); px: 13; color: Rink.ink }
                Txt { objectName: "gametype-error"; visible: gt.p.kind === "error" || !!gt.p.mustStop; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.danger
                      text: gt.p.kind === "error" ? (gt.p.error || "") : qsTr("Stop the music first: a game type loads only while nothing plays.") }
                Row { spacing: 8
                    Btn { objectName: "gametype-confirm"; visible: gt.p.kind === "preview"; kind: "acc"; enabled: !gt.p.mustStop && !GameTypes.busy
                          text: qsTr("Load %1").arg(gt.p.name || ""); onClicked: GameTypes.confirm() }
                    Btn { objectName: "gametype-cancel"; text: gt.p.kind === "preview" ? qsTr("Cancel") : qsTr("Close"); onClicked: GameTypes.cancel() } }
            }
        }

        // now
        Txt { text: qsTr("Now"); px: 15; font.weight: Font.DemiBold; color: Rink.strong }
        Txt { objectName: "gametype-now"; text: GameTypes.nowText; px: 13; color: Rink.mute }
        Flow { width: parent.width; spacing: 8
            Repeater { model: GameTypes.now
                LaneChip { required property var modelData; name: modelData.name; icon: modelData.icon; tint: modelData.color; pad: modelData.pad } } }
        Rectangle { width: parent.width; height: 1; color: Rink.line }

        // the game types shipped, and from a file
        Repeater {
            model: GameTypes.shipped
            Item {
                required property var modelData
                required property int index
                width: col.width; height: 52
                Column { width: parent.width - 140; anchors.verticalCenter: parent.verticalCenter
                    Txt { text: modelData.name; px: 15; font.weight: Font.DemiBold; color: Rink.strong }
                    Txt { width: parent.width; text: modelData.description || ""; px: 12; color: Rink.mute } }
                Btn { objectName: "gametype-load-" + index; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; height: 34; size: 13
                      readonly property bool oneClick: !!modelData.standard && GameTypes.now.length === 0
                      kind: oneClick ? "acc" : ""; text: oneClick ? qsTr("Load") : qsTr("Load…")
                      onClicked: GameTypes.loadShipped(modelData.file) }
            }
        }
        Item {
            width: col.width; height: 52
            Column { width: parent.width - 180; anchors.verticalCenter: parent.verticalCenter
                Txt { text: qsTr("From a file"); px: 15; font.weight: Font.DemiBold; color: Rink.strong }
                Txt { text: qsTr("A game type saved here or shared by another club (.json)."); px: 12; color: Rink.mute } }
            Btn { objectName: "gametype-file"; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; height: 34; size: 13
                  text: qsTr("Choose a file…"); onClicked: openDlg.open() }
        }
        Rectangle { width: parent.width; height: 1; color: Rink.line }

        // save
        Item {
            width: col.width; height: 52
            Column { width: parent.width - 340; anchors.verticalCenter: parent.verticalCenter
                Txt { text: qsTr("Save this setup"); px: 15; font.weight: Font.DemiBold; color: Rink.strong }
                Txt { width: parent.width; text: qsTr("The pads, their colours and settings, and the songs on them, as a file."); px: 12; color: Rink.mute } }
            Field { id: saveName; objectName: "gametype-name"; width: 190; anchors.right: saveBtn.left; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                    placeholderText: qsTr("My game type"); text: RcpViews.session.name || "" }
            Btn { id: saveBtn; objectName: "gametype-save"; anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; height: 34; size: 13
                  text: qsTr("Save file")
                  onClicked: { saveDlg.selectedFile = "file://" + gt.docs + "/" + GameTypes.fileName(saveName.text); saveDlg.open() } }
        }
    }
}
