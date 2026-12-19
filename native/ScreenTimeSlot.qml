import QtQuick
import Quickshell
import Quickshell.Io

// Reserve a cell in a top-right column. Let Wayland route clicks through
// the host's input mask to the native surface behind it.
Item {
    id: slot
    width: 368
    height: 148
    required property int topMargin
    required property int rightMargin
    required property real zoom
    readonly property int offsetY: Math.round(y * zoom)
    readonly property string position: [topMargin + offsetY, rightMargin, zoom.toFixed(5)].join(" ")
    property bool active: false

    Loader {
        source: "DockLookup.qml"
        onLoaded: item.serve = true
    }

    Component.onCompleted: {
        active = true
        settle.restart()
    }
    Component.onDestruction: {
        active = false
        card.running = false
    }
    onPositionChanged: if (active) settle.restart()

    Timer {
        id: settle
        interval: 300
        onTriggered: {
            if (!slot.active || slot.zoom <= 0) return
            if (card.running) {
                card.running = false
                settle.restart()
                return
            }
            card.command = ["setpriv", "--pdeathsig", "TERM",
                Quickshell.env("HOME") + "/.local/bin/screentime-gpui",
                "--widget", "--slot", ...slot.position.split(" ")]
            card.running = true
        }
    }
    Process {
        id: card
        onExited: (code, status) => {
            if (slot.active && (code !== 0 || status !== 0) && !settle.running)
                retry.restart()
        }
        onStarted: retry.stop()
    }
    Timer {
        id: retry
        interval: 5000
        onTriggered: if (slot.active && !card.running) settle.restart()
    }
}
