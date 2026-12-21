import QtQuick
import QtQuick.Shapes
import RinkDJ.Core

// A slot pad (DC-23): pictogram, state, cover, name and song; a tap plays it, or stops it while it plays (DC-24).
RcpPress {
    id: pad
    required property string addr
    required property string name
    required property string st
    required property string label
    required property string song
    required property string title
    required property bool played
    required property string icon
    required property string color
    objectName: "rcp-pad-" + addr
    key: "pad:" + addr
    property string text: name
    readonly property bool playing: st === "playing"
    // tall enough for a large cover: the state then stands over the name, out of its way
    readonly property bool roomy: height >= 180
    readonly property bool small: (Window.window ? Window.window.height : 800) < 800
    onTapped: RcpGame.tapPad(addr)

    Rectangle {
        anchors.fill: parent; radius: 13; clip: true
        color: RcpLook.panel
        border.color: pad.playing ? RcpLook.home : RcpLook.line
        border.width: pad.st === "suspended" ? 0 : pad.playing ? 2 : 1.5
        Rectangle {
            visible: pad.playing
            x: 1; y: 1; height: parent.height - 2; radius: 12
            width: (parent.width - 2) * (RcpGame.tick, RcpGame.fill(pad.addr))
            color: Qt.rgba(240 / 255, 160 / 255, 80 / 255, .42)
        }
    }
    // covered or paused: a dashed edge
    Shape {
        visible: pad.st === "suspended"
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: RcpLook.home; strokeWidth: 1.5; fillColor: "transparent"
            strokeStyle: ShapePath.DashLine; dashPattern: [4, 3]
            PathRectangle { x: 0.75; y: 0.75; width: pad.width - 1.5; height: pad.height - 1.5; radius: 13 }
        }
    }

    Item {
        id: inside
        anchors.fill: parent
        anchors.leftMargin: pad.small ? 14 : 16; anchors.rightMargin: pad.small ? 14 : 16
        anchors.topMargin: pad.small ? 10 : 11; anchors.bottomMargin: pad.small ? 10 : 12
        RcpIcon { id: ic; name: pad.icon; color: RcpLook.tok(pad.color); size: 30 }
        Text {
            objectName: "rcp-pad-state-" + pad.addr
            id: state
            x: pad.roomy ? 0 : ic.width + 10; y: pad.roomy ? words.y - height - 2 : 5
            visible: pad.st !== "empty"
            text: pad.st === "cued" ? "CUED" : (RcpGame.tick, RcpGame.leftText(pad.addr, pad.label))
            color: pad.st === "cued" ? RcpLook.acc : RcpLook.home
            font.family: RcpLook.font; font.pixelSize: 12; font.weight: Font.Bold; font.letterSpacing: 1
        }
        RcpFadeCover {
            objectName: "rcp-pad-cover-" + pad.addr
            visible: pad.song !== ""
            anchors.right: parent.right
            // as large as the pad leaves room for, beside the icon and over the words
            side: Math.floor(pad.roomy ? Math.max(46, Math.min(words.y - state.height - 10, inside.width - ic.width - 8))
                                       : Math.max(44, Math.min(words.y - 6, inside.width - ic.width - 100)))
            radius: 10
            song: pad.song; gray: pad.played
            fade: () => RcpGame.fadeIn(pad.addr)
        }
        Column {
            id: words
            anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
            spacing: 1
            Text {
                objectName: "rcp-pad-name-" + pad.addr
                width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText
                text: pad.name
                color: pad.st === "empty" ? RcpLook.emptyName : RcpLook.text
                font.family: RcpLook.font; font.pixelSize: pad.small ? RcpLook.padName - 2 : RcpLook.padName; font.weight: Font.Bold
            }
            Text {
                objectName: "rcp-pad-song-" + pad.addr
                width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText
                text: pad.title
                color: pad.playing ? RcpLook.playingTrack : RcpLook.mute
                opacity: pad.st === "empty" ? 0.75 : 1
                font.italic: pad.st === "empty"
                font.family: RcpLook.font; font.pixelSize: RcpLook.padTrack; font.weight: Font.Medium
            }
        }
    }
}
