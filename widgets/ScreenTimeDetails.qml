import QtQuick
import QtQuick.Controls
import Quickshell

Rectangle {
    id: panel
    required property var report
    property int day: 6
    property bool sites: false
    signal dismiss()
    signal openStayFocusd(bool profile)

    readonly property var current: report?.details?.[day] ?? null
    readonly property var entries: current ? (sites ? current.sites : current.apps) : []
    readonly property real total: current ? (sites ? current.web : current.total) : 0
    readonly property real earlier: current ? Math.max(0, current.total - current.focused) : 0
    readonly property color muted: "#b7bfd5"
    readonly property color accent: sites ? "#89dfce" : "#c6b7ff"
    readonly property bool narrow: width < 500
    readonly property int margin: narrow ? 15 : 24
    readonly property var paletteColors: ["#bca5ff", "#8bcaff", "#79d6c2", "#ffb288", "#f29cc0", "#9faaff"]
    radius: 24
    color: "#222737"
    border.color: "#495168"
    clip: true
    Keys.onEscapePressed: dismiss()
    onDayChanged: list.positionViewAtBeginning()
    onSitesChanged: { search.clear(); list.positionViewAtBeginning() }

    function duration(t) {
        const hours = Math.floor(t / 3600), mins = Math.floor(t / 60) % 60
        if (hours) return hours + "h " + mins + "m"
        if (mins) return mins + "m " + Math.floor(t % 60) + "s"
        return t > 0 && t < 1 ? "<1s" : Math.floor(t) + "s"
    }

    function iconFor(id) {
        if (!/^[a-zA-Z0-9._-]+$/.test(id)) return ""
        const key = id.replace(/\.desktop$/, "")
        const entry = DesktopEntries.byId(key)
        for (const name of [entry?.icon, key, key.toLowerCase()]) {
            if (!name) continue
            const url = Quickshell.iconPath(name, true)
            if (url) return url
        }
        return ""
    }

    function websiteIcon(host) {
        if (host.toLowerCase() === "music.youtube.com") return Qt.resolvedUrl("youtube-music.png")
        if (host === "youtube.com") return report?.youtubeIcon || iconFor("youtube")
        const cached = report?.websiteIcons?.[host]
        if (typeof cached === "string" && cached.startsWith("data:image/png;base64,")) return cached
        const installed = report?.webAppIcons?.[host]
        if (typeof installed === "string") return iconFor(installed)
        if (/(^|\.)(youtube\.com|youtu\.be|youtube-nocookie\.com)$/i.test(host))
            return report?.youtubeIcon || iconFor("youtube")
        return ""
    }

    component Label: Text {
        textFormat: Text.PlainText
        font.family: "Noto Sans"
        font.pixelSize: 14
        color: "#f6f6ff"
        elide: Text.ElideRight
        maximumLineCount: 1
    }
    component Chip: Rectangle {
        id: button
        required property string title
        property bool chosen: false
        signal clicked()
        height: 32
        radius: 10
        color: chosen ? panel.accent : mouse.containsMouse ? "#495169" : "#343b50"
        border.color: activeFocus ? "#a7caff" : "transparent"
        activeFocusOnTab: true
        Accessible.name: title
        Accessible.role: Accessible.Button
        Accessible.onPressAction: clicked()
        Keys.onReturnPressed: clicked()
        Keys.onSpacePressed: clicked()
        Label {
            anchors.centerIn: parent
            text: button.title
            font.bold: true
            font.pixelSize: panel.narrow ? 11 : 13
            color: button.chosen ? "#211f35" : "#e2e7f8"
        }
        MouseArea {
            id: mouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: button.clicked()
        }
    }

    MouseArea { anchors.fill: parent }
    Item {
        id: body
        anchors.fill: parent
        anchors.margins: panel.margin
        Label {
            y: 1
            text: "Screen Time"
            font.pixelSize: panel.narrow ? 18 : 22
            font.bold: true
        }
        Row {
            anchors.right: parent.right
            spacing: 6
            Chip {
                width: panel.narrow ? 47 : 70; title: "Apps"; chosen: !panel.sites
                onClicked: panel.sites = false
            }
            Chip {
                width: panel.narrow ? 66 : 88; title: "Websites"; chosen: panel.sites
                onClicked: panel.sites = true
            }
            Chip {
                width: 32; title: "✕"
                Accessible.name: "Close"
                onClicked: panel.dismiss()
            }
        }
        Row {
            y: 51; spacing: 4
            Repeater {
                model: panel.report?.week ?? []
                Chip {
                    required property int index
                    required property var modelData
                    width: (body.width - 28) / 8
                    title: index === 6 ? "Today" : modelData.day
                    chosen: panel.day === index
                    onClicked: panel.day = index
                }
            }
            Chip {
                width: (body.width - 28) / 8
                title: panel.narrow ? "7d" : "7 days"
                chosen: panel.day === 7
                onClicked: panel.day = 7
            }
        }
        Label {
            y: 98; text: panel.current?.title ?? "Loading…"
            font.pixelSize: 13; color: panel.muted
        }
        Label {
            y: 115; text: panel.duration(panel.total)
            font.pixelSize: 29; font.bold: true
        }
        Label {
            y: 132; anchors.right: parent.right
            text: panel.entries.length + (panel.sites ? " websites" : " apps")
            color: panel.muted
        }
        Rectangle {
            id: strip
            y: 167; width: parent.width; height: 9
            radius: 4; color: "#404860"
            Row {
                spacing: 0
                Repeater {
                    model: panel.entries.slice(0, 6)
                    Rectangle {
                        required property int index
                        required property var modelData
                        width: panel.total ? strip.width * modelData.seconds / panel.total : 0
                        height: strip.height
                        radius: 3
                        color: panel.paletteColors[index]
                    }
                }
            }
        }
        Label {
            y: 185; width: parent.width
            font.pixelSize: 12; color: panel.muted
            text: panel.sites ? "Website time is separate from the app total."
                : panel.earlier > 0.01 ? panel.duration(panel.earlier) + " before per-app tracking began"
                : "Ranked by time in focus"
        }
        TextField {
            id: search
            y: 216; width: parent.width; height: 36
            placeholderText: panel.sites ? "Search websites" : "Search apps"
            leftPadding: 12; color: "#ffffff"; placeholderTextColor: panel.muted
            font.pixelSize: 14
            background: Rectangle {
                radius: 9; color: "#303749"
                border.color: search.activeFocus ? panel.accent : "#424b62"
            }
            onTextChanged: list.positionViewAtBeginning()
            Keys.onEscapePressed: panel.dismiss()
        }
        ListView {
            id: list
            anchors.top: search.bottom
            anchors.topMargin: 9
            anchors.bottom: footer.top
            anchors.bottomMargin: 8
            width: parent.width
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            readonly property string query: search.text.toLowerCase().trim()
            model: panel.entries.filter(e => !query ||
                [e.name, e.id, ...(e.domains || [])].join(" ").toLowerCase().includes(query))
            delegate: Item {
                id: row
                required property int index
                required property var modelData
                readonly property real share: panel.total ? modelData.seconds / panel.total : 0
                readonly property int rank: list.query ? panel.entries.indexOf(modelData) : index
                readonly property color tint: rank >= 0 && rank < 6 ? panel.paletteColors[rank] : "#8995b1"
                HoverHandler { id: pointer; enabled: panel.sites }
                width: list.width - 12
                height: 51
                Rectangle {
                    y: 8; width: 34; height: 34; radius: 10
                    color: "#363e53"
                    Image {
                        id: icon
                        anchors.fill: parent
                        anchors.margins: 3
                        sourceSize.width: 32; sourceSize.height: 32
                        fillMode: Image.PreserveAspectFit
                        source: panel.sites ? panel.websiteIcon(row.modelData.id) : panel.iconFor(row.modelData.id)
                    }
                    Label {
                        anchors.centerIn: parent
                        visible: icon.status !== Image.Ready
                        text: row.modelData.name.charAt(0).toUpperCase()
                        font.bold: true; color: row.tint
                    }
                }
                Label {
                    id: appName
                    x: 46; y: 4; width: Math.min(implicitWidth, parent.width - 145)
                    text: row.modelData.name
                    font.bold: true
                }
                Label {
                    x: appName.x + appName.width + 10; y: 6
                    width: Math.max(0, parent.width - x - 92)
                    visible: panel.sites && pointer.hovered
                    color: panel.muted
                    font.pixelSize: 12
                    text: (row.modelData.domains || [row.modelData.id]).join(", ")
                }
                Label {
                    anchors.right: parent.right; y: 4
                    text: panel.duration(row.modelData.seconds)
                }
                Rectangle {
                    x: 46; y: 31; width: parent.width - 100; height: 6
                    color: "#394156"; radius: 3
                    Rectangle {
                        width: Math.max(2, parent.width * row.share)
                        height: 6; radius: 3; color: row.tint
                    }
                }
                Label {
                    anchors.right: parent.right; y: 25
                    font.pixelSize: 12; color: panel.muted
                    text: row.share < .01 ? "<1%" : Math.round(row.share * 100) + "%"
                }
            }
        }
        Label {
            anchors.centerIn: list
            width: list.width
            visible: list.count === 0
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap; maximumLineCount: 3
            color: panel.muted
            text: list.query ? "No matches" : !panel.report ? "Screen time unavailable"
                : panel.sites && !panel.report.connected ? "Enable the Screen Time extension in Chrome to see websites."
                : panel.sites ? "No websites recorded for this period" : "No apps recorded for this period"
        }
        Item {
            id: footer
            width: parent.width
            anchors.bottom: parent.bottom
            height: panel.report?.stayfocusd ? 48 : 0
            visible: height > 0
            Rectangle { width: parent.width; height: 1; color: "#424a5e" }
            Label {
                y: 21; text: "StayFocusd"
                color: panel.muted; font.bold: true
            }
            Row {
                anchors.bottom: parent.bottom; anchors.right: parent.right
                spacing: 7
                Chip { width: panel.narrow ? 94 : 122; title: "Dashboard ↗"; onClicked: panel.openStayFocusd(false) }
                Chip { width: panel.narrow ? 68 : 91; title: "Profile ↗"; onClicked: panel.openStayFocusd(true) }
            }
        }
    }
}
