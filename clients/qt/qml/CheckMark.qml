import QtQuick
import Ovdj.Core

// How a thing is in the check before a game (#401): a tick, a triangle, a ring, or a dash for what is not used. Never by its colour alone.
OvcpIcon {
    property string is: "ok"
    stroke: 2
    name: is === "ok" ? "check" : is === "warn" ? "warn" : is === "bad" ? "bad" : "no"
    color: tone(is)
    function tone(s) { return s === "ok" ? OvcpLook.ok : s === "warn" ? OvcpLook.yellow : s === "bad" ? OvcpLook.danger : OvcpLook.mute }
}
