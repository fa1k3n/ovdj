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

    // the art runs out to the pad's edge and goes out softly under the words: to the left on a wide pad, else downwards
    readonly property bool across: width > height * 1.05
    Rectangle { anchors.fill: parent; radius: 13; color: RcpLook.panel }
    Item {
        anchors.fill: parent; anchors.margins: 1.5; clip: true
        RcpFadeCover {
            objectName: "rcp-pad-cover-" + pad.addr
            visible: pad.song !== ""
            anchors.right: parent.right
            side: Math.min(512, Math.round(pad.across ? parent.height : parent.width))
            // dark words on a light pad need it light under them; light words read on a cover as it is
            soft: !pad.across ? "down" : RcpLook.light ? "corner" : "left"
            radius: 11
            song: pad.song; gray: pad.played
            fade: () => RcpGame.fadeIn(pad.addr)
        }
    }
    Rectangle {
        visible: pad.playing
        x: 1; y: 1; height: parent.height - 2; radius: 12
        width: (parent.width - 2) * (RcpGame.tick, RcpGame.fill(pad.addr))
        color: Qt.rgba(240 / 255, 160 / 255, 80 / 255, .42)
    }
    Rectangle {
        anchors.fill: parent; radius: 13; color: "transparent"
        border.color: pad.playing ? RcpLook.home : RcpLook.line
        border.width: pad.st === "suspended" ? 0 : pad.playing ? 2 : 1.5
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
        // the icon stands out on a light cover too
        Rectangle { visible: !pad.across && pad.song !== ""; anchors.centerIn: ic; width: 40; height: 40; radius: 11; color: RcpLook.panel }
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
        Column {
            id: words
            anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
            spacing: 1
            Text {
                objectName: "rcp-pad-name-" + pad.addr
                width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; style: Text.Outline; styleColor: Qt.alpha(RcpLook.panel, .7)
                text: pad.name
                color: pad.st === "empty" ? RcpLook.emptyName : RcpLook.text
                font.family: RcpLook.font; font.pixelSize: pad.small ? RcpLook.padName - 2 : RcpLook.padName; font.weight: Font.Bold
            }
            Text {
                objectName: "rcp-pad-song-" + pad.addr
                width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; style: Text.Outline; styleColor: Qt.alpha(RcpLook.panel, .7)
                text: pad.title
                color: pad.playing ? RcpLook.playingTrack : RcpLook.mute
                opacity: pad.st === "empty" ? 0.75 : 1
                font.italic: pad.st === "empty"
                font.family: RcpLook.font; font.pixelSize: RcpLook.padTrack; font.weight: Font.Medium
            }
        }
    }
}
