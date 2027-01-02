import QtQuick
import Ovdj.Core

// What starting from a game type would do, over the page (#49, #351): the lanes after and those gone, the songs that are missing,
// and what would be lost; then what was loaded, or why it was not.
Item {
    id: v
    readonly property var p: GameTypes.preview
    objectName: "gametype-preview"
    visible: !!p.kind
    onVisibleChanged: if (visible) no.forceActiveFocus()
    Keys.onEscapePressed: GameTypes.cancel()
    Rectangle { anchors.fill: parent; color: OvcpLook.bg; opacity: .6 }
    MouseArea { anchors.fill: parent; hoverEnabled: true; onWheel: w => w.accepted = true }
    Rectangle {
        anchors.centerIn: parent
        width: Math.min(620, parent.width - 24); height: Math.min(parent.height - 16, prevCol.height + 92); radius: 12
        color: OvcpLook.menu; border.width: 1; border.color: v.p.kind === "error" ? Rink.danger : OvcpLook.line
        MouseArea { anchors.fill: parent }
        Flickable {
            x: 20; y: 18; width: parent.width - 40; height: parent.height - y - 66; contentHeight: prevCol.height; clip: true; boundsBehavior: Flickable.StopAtBounds
            Column {
                id: prevCol
                width: parent.width; spacing: 8
                Txt { objectName: "gametype-preview-head"; u: true; px: 11; font.weight: Font.DemiBold; color: Rink.mute
                      text: v.p.kind === "error" ? (v.p.title || qsTr("Not loaded")) : v.p.kind === "done" ? qsTr("Loaded") : qsTr("Start from this game type?") }
                Txt { objectName: "gametype-preview-name"; visible: v.p.kind !== "error"; text: v.p.name || ""; px: 20; font.weight: Font.Bold; color: Rink.strong }
                Txt { visible: !!v.p.description && v.p.kind === "preview"; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone
                      text: v.p.description || ""; px: 13; color: Rink.ink }
                Txt { objectName: "gametype-unsaved"; visible: v.p.kind === "preview" && !!v.p.unsaved; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone
                      text: qsTr("The changes to %1 are not saved and will be lost.").arg(v.p.unsaved || ""); px: 13; color: Rink.warn }
                Txt { objectName: "gametype-ends"; visible: v.p.kind === "preview" && !!v.p.ends; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone
                      text: qsTr("It is a new game: the score, the clock and the game followed are cleared."); px: 13; color: Rink.warn }
                Txt { objectName: "gametype-deck"; visible: v.p.kind === "preview" && !!v.p.deck; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone
                      text: qsTr("The Stream Deck's keys change too."); px: 13; color: Rink.ink }
                Txt { visible: v.p.kind === "preview"; u: true; px: 11; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("The shortcuts after") }
                Flow { visible: v.p.kind === "preview"; width: parent.width; spacing: 8
                    Repeater { model: v.p.after || []
                        LaneChip { required property var modelData; name: modelData.name; icon: modelData.icon; tint: modelData.color; added: true } } }
                Txt { visible: v.p.kind === "preview" && (v.p.gone || []).length > 0; u: true; px: 11; font.weight: Font.DemiBold; color: Rink.mute; text: qsTr("Gone") }
                Flow { visible: v.p.kind === "preview" && (v.p.gone || []).length > 0; width: parent.width; spacing: 8
                    Repeater { model: v.p.gone || []
                        LaneChip { required property var modelData; name: modelData.name; icon: modelData.icon; tint: modelData.color; gone: true } } }
                Txt { objectName: "gametype-missing"; visible: (v.p.missing || []).length > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.warn
                      text: {
                          const n = (v.p.missing || []).length
                          const s = n === 1 ? qsTr("1 song is") : qsTr("%1 songs are").arg(n)
                          return s + (v.p.kind === "done" ? qsTr(" not in this computer's music folder: they show as missing on their shortcuts.")
                                                          : qsTr(" not in this computer's music folder: they will show as missing on their shortcuts."))
                      } }
                Txt { visible: (v.p.missing || []).length > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 11; color: Rink.mute
                      text: (v.p.missing || []).join(" · ") }
                Txt { objectName: "gametype-check"; visible: (v.p.check || []).length > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.warn
                      text: qsTr("Check the points of: %1. The file here is another version than the one heard at home, so it plays whole.").arg((v.p.check || []).join(" · ")) }
                Txt { objectName: "gametype-uncovered"; visible: (v.p.uncovered || []).length > 0; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.ink
                      text: (v.p.uncovered || []).length === 1 ? qsTr("1 song is from Spotify, as no file here covers it.") : qsTr("%1 songs are from Spotify, as no file here covers them.").arg((v.p.uncovered || []).length) }
                Txt { visible: v.p.kind === "done" && (v.p.missing || []).length === 0; text: v.p.venue && (v.p.uncovered || []).length === 0 ? qsTr("Every song is a file on this computer.") : qsTr("Every song was found."); px: 13; color: Rink.ink }
                Txt { objectName: "gametype-error"; visible: v.p.kind === "error" || !!v.p.mustStop; width: parent.width; wrapMode: Text.WordWrap; elide: Text.ElideNone; px: 13; color: Rink.danger
                      text: v.p.kind === "error" ? (v.p.error || "") : qsTr("Music plays: it is cut when you start from this game type.") }
            }
        }
        Row { anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 16; spacing: 10
            Btn { id: no; objectName: "gametype-cancel"; text: v.p.kind === "preview" ? qsTr("Cancel") : qsTr("Close"); onClicked: GameTypes.cancel() }
            Btn { objectName: "gametype-confirm"; visible: v.p.kind === "preview"; kind: v.p.mustStop ? "red" : "acc"; enabled: !GameTypes.busy
                  text: v.p.mustStop ? qsTr("Stop the music and start") : qsTr("Start from %1").arg(v.p.name || ""); onClicked: GameTypes.confirm() } }
    }
}
