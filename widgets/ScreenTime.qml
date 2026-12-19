import QtQuick
import "AppCatalog.js" as Apps
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

Rectangle {
    id: card
    implicitWidth: 368
    implicitHeight: 148
    radius: 21
    color: "#292f40"
    border.color: "#414b5f"

    property int page: 0
    readonly property color accent: "#c6b7ff"
    readonly property color muted: "#becbdd"
    property var report: null
    readonly property bool ready: !!report && !report.error
    readonly property var bars: !ready ? [] : page === 0 ? report.hours : report.week
    readonly property real peak: !ready ? 1 : page === 0
        ? Math.max(3600, ...report.hours) : Math.max(1, ...report.week.map(d => d.seconds))

    function duration(seconds) {
        if (!seconds) return "0 min"
        if (seconds < 60) return "<1 min"
        const minutes = Math.floor(seconds / 60)
        return minutes < 60 ? minutes + " min" : Math.floor(minutes / 60) + "h " + minutes % 60 + "m"
    }

    Loader { id: dock; source: "DockLookup.qml" }

    function lookupApp(id) {
        const match = dock.item?.resolve(id)
        if (match?.id) return match
        const key = id.replace(/\.desktop$/, "")
        let entry = dock.item ? null : DesktopEntries.heuristicLookup(key)
        if (!entry) {
            const entries = DesktopEntries.applications.values.filter(
                e => (e.command?.[0] || "").split("/").pop() === key)
            if (entries.length === 1) entry = entries[0]
        }
        return entry ? {id: entry.id, name: entry.name, icons: [entry.icon || entry.id]} : match
    }

    IdleMonitor { id: idle; timeout: 120; respectInhibitors: false }
    Process {
        id: reader
        command: ["python3", "-B", Quickshell.shellPath("screen_time.py")]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    card.report = Apps.decorate(JSON.parse(text), id => card.lookupApp(id),
                                                name => Quickshell.iconPath(name, true))
                } catch (error) {
                    card.report = {error: "Cannot load screen time"}
                }
            }
        }
    }
    Timer {
        interval: 30000
        repeat: true
        running: true
        onTriggered: reader.running = true
    }

    component Label: Text {
        textFormat: Text.PlainText
        color: "#f4f7ff"
        font.family: "Noto Sans"
        font.pixelSize: 13
        elide: Text.ElideRight
    }
    Label {
        x: 17; y: 12
        font.pixelSize: 16
        font.bold: true
        text: "Screen Time  ›"
        color: card.accent
    }
    Row {
        id: tabs
        anchors.right: parent.right
        anchors.rightMargin: 13
        y: 9
        spacing: 3
        Repeater {
            model: ["Today", "Top", "Week"]
            Rectangle {
                id: tab
                required property int index
                required property string modelData
                width: 56; height: 27; radius: 12
                color: card.page === index ? card.accent : hover.hovered ? "#40485e" : "transparent"
                Label {
                    anchors.centerIn: parent
                    font.pixelSize: 12
                    font.bold: true
                    text: tab.modelData
                    color: card.page === tab.index ? "#232138" : card.muted
                }
                HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
                TapHandler {
                    onTapped: {
                        card.page = tab.index
                        reader.running = true
                    }
                }
            }
        }
    }

    Label {
        x: 17; y: 73
        visible: !card.ready
        text: card.report ? card.report.error || "" : "Loading…"
        color: card.muted
    }
    Item {
        anchors.fill: parent
        visible: card.ready && card.page !== 1
        Label {
            x: 17; y: 37
            font.pixelSize: 23
            font.bold: true
            text: card.ready ? card.duration(card.page === 0 ? card.report.today : card.report.weekly) : ""
        }
        Label {
            anchors.right: parent.right
            anchors.rightMargin: 17
            y: 48
            font.pixelSize: 12
            color: card.muted
            text: !card.ready ? "" : card.page === 2 ? "Last 7 days"
                : !card.report.available ? "Waiting for tracker" : idle.isIdle ? "Idle" : "Today"
        }
        Row {
            x: 17; y: 74
            spacing: card.page === 0 ? 4 : 9
            Repeater {
                model: card.page === 1 ? [] : card.bars
                Rectangle {
                    id: bar
                    required property int index
                    required property var modelData
                    readonly property real seconds: typeof modelData === "number" ? modelData : modelData.seconds
                    width: card.page === 0 ? 10 : 40
                    height: 42; radius: 3
                    color: "#373e54"
                    Rectangle {
                        anchors.bottom: parent.bottom
                        width: parent.width
                        radius: 3
                        height: bar.seconds ? Math.max(3, 42 * bar.seconds / card.peak) : 0
                        color: card.ready && bar.index === (card.page === 0 ? card.report.hour : 6)
                            ? "#91cefa" : "#b5a1fa"
                    }
                }
            }
        }
        Repeater {
            model: !card.ready ? [] : card.page === 0 ? ["12 AM", "6 AM", "12 PM", "6 PM"]
                : card.report.week.map(d => d.day)
            Label {
                required property int index
                required property string modelData
                x: 17 + index * (card.page === 0 ? 84 : 49)
                y: 120; width: 40
                horizontalAlignment: card.page === 0 ? Text.AlignLeft : Text.AlignHCenter
                text: modelData
                font.pixelSize: 11
                color: card.muted
            }
        }
    }
    Column {
        visible: card.ready && card.page === 1
        x: 17; y: 44
        spacing: 5
        Label {
            visible: card.ready && !card.report.topActivity.length
            color: card.muted
            text: "Waiting for activity"
        }
        Repeater {
            model: card.ready ? card.report.topActivity : []
            Item {
                id: entry
                required property var modelData
                required property int index
                width: 334; height: 27
                Image {
                    id: logo
                    width: 16; height: 16
                    source: entry.modelData.appIcon || ""
                    sourceSize.width: 32; sourceSize.height: 32
                    fillMode: Image.PreserveAspectFit
                }
                Label {
                    x: logo.status === Image.Ready ? 22 : 0
                    width: 238 - x
                    text: entry.modelData.name
                }
                Label {
                    anchors.right: parent.right
                    text: card.duration(entry.modelData.seconds)
                    color: card.muted
                }
                Rectangle {
                    y: 21; width: parent.width; height: 4; radius: 2
                    color: "#373e54"
                    Rectangle {
                        width: card.ready ? Math.max(3, parent.width * entry.modelData.seconds / Math.max(1, card.report.today)) : 0
                        height: parent.height; radius: 2
                        color: ["#b5a1fa", "#91cefa", "#85dbc7"][entry.index]
                    }
                }
            }
        }
    }

    function openDetails() {
        reader.running = true
        popup.active = true
    }

    // Leave the three compact tab buttons independent.
    MouseArea {
        anchors.fill: parent
        anchors.topMargin: 37
        cursorShape: Qt.PointingHandCursor
        onClicked: card.openDetails()
    }
    MouseArea {
        width: tabs.x; height: 37
        cursorShape: Qt.PointingHandCursor
        onClicked: card.openDetails()
    }
    Loader {
        id: popup
        active: false
        sourceComponent: PanelWindow {
            id: overlay
            screen: card.QsWindow.window ? card.QsWindow.window.screen : null
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "screentime-details"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
            color: "#77090b14"
            MouseArea {
                anchors.fill: parent
                onClicked: popup.active = false
            }
            ScreenTimeDetails {
                id: details
                anchors.centerIn: parent
                width: Math.min(620, parent.width - 32)
                height: Math.min(670, parent.height - 32)
                report: card.ready ? card.report : null
                day: card.page === 2 ? 7 : 6
                focus: true
                onDismiss: popup.active = false
                onOpenStayFocusd: profile => {
                    const url = "chrome-extension://laankejkbhbdhmipfmgcngdelahlfoji/options.html#/"
                    Quickshell.execDetached(["google-chrome-stable", "--profile-directory=Default",
                                            url + (profile ? "profile" : "")])
                    popup.active = false
                }
            }
        }
    }
}
