import QtQuick
import QtQuick.Shapes
import Puckspin.Core

// A slot pad (DC-23): pictogram, state, cover, name and song; a tap plays it, or stops it while it plays (DC-24).
RcpPress {
    id: pad
    required property string addr
    required property string name
    required property string st
    required property string label
    required property bool gone // the file of its next song is (#217)
    required property string song
    required property string title
    required property bool played
    required property string icon
    required property string color
    required property string then
    required property bool beat
    required property bool next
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

    // a mix: the covers of its songs overlap, the one that plays in front (DC-62)
    readonly property var mix: {
        const l = RcpViews.lanes.find(x => x.addr === pad.addr), m = l ? l.mixes.find(x => x.st === "p") || l.mixes.find(x => x.st === "n") : null
        return m && m.songs.length > 1 ? m.songs : []
    }
    Row {
        objectName: "rcp-pad-mix-" + pad.addr
        property int count: pad.mix.length
        visible: count > 0
        anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 9
        readonly property int side: pad.roomy ? 46 : 30
        spacing: -side * .4
        Repeater {
            model: pad.mix.slice(0, 5)
            RcpCover {
                required property var modelData
                required property int index
                z: modelData.st === "p" ? 9 : -index
                song: modelData.clip; side: parent.side; radius: 7
                Rectangle { anchors.fill: parent; anchors.margins: -2; z: -1; radius: 9; color: parent.modelData.st === "p" ? RcpLook.home : RcpLook.panel }
            }
        }
    }

    // what is next on it is in the headphones (#90, #215): a sign, not a button
    Rectangle {
        id: ear
        objectName: "rcp-pad-heard-" + pad.addr
        z: 11
        visible: RcpGame.headphones.from === pad.addr
        anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 9
        width: 30; height: 30; radius: 15; color: RcpLook.pfl
        RcpIcon { anchors.centerIn: parent; size: 17; stroke: 2; name: "headphones"; color: RcpLook.onpfl }
    }

    // what it goes over to (#220): beside its name where the pad is wide, else under it
    LaneThen {
        id: goes
        objectName: "rcp-pad-then-" + pad.addr
        readonly property bool beside: pad.width > 380
        z: 10
        then: ({name: pad.then, onBeat: pad.beat}); most: beside ? 170 : pad.width - 60
        anchors.bottom: parent.bottom; anchors.bottomMargin: 8
        x: beside ? pad.width - width - 12 - (ear.visible ? ear.width + 6 : 0) : 10
    }

    Item {
        id: inside
        anchors.fill: parent
        anchors.leftMargin: pad.small ? 14 : 16; anchors.rightMargin: pad.small ? 14 : 16
        anchors.topMargin: pad.small ? 10 : 11; anchors.bottomMargin: pad.small ? 10 : 12
        // the icon stands out on a light cover too
        Rectangle { visible: !pad.across && pad.song !== "" && !inside.low; anchors.centerIn: ic; width: 40; height: 40; radius: 11; color: RcpLook.panel }
        readonly property bool low: pad.height < 84 // only its name and song have room
        RcpIcon { id: ic; visible: !inside.low; name: pad.icon; color: RcpLook.tok(pad.color); size: 30 }
        Text {
            objectName: "rcp-pad-state-" + pad.addr
            id: state
            x: pad.roomy ? 0 : ic.width + 10; y: pad.roomy ? words.y - height - 2 : 5
            visible: pad.st !== "empty" && !inside.low
            text: pad.label // no time: that is the header's (#163)
            color: pad.gone ? RcpLook.yellow : pad.next ? RcpLook.violet : pad.st === "cued" ? RcpLook.acc : RcpLook.home
            width: Math.min(implicitWidth, parent.width - x); elide: Text.ElideRight
            font.family: RcpLook.font; font.pixelSize: 12; font.weight: Font.Bold; font.letterSpacing: 1
        }
        Column {
            id: words
            anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
            anchors.bottomMargin: goes.visible && !goes.beside ? goes.height + 4 : 0
            anchors.rightMargin: ear.visible ? ear.width : 0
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
