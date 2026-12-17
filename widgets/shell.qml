import QtQuick
import Quickshell
import Quickshell.Wayland

PanelWindow {
    anchors { top: true; right: true }
    margins { top: 54; right: 22 }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Bottom
    WlrLayershell.namespace: "screentime-py"
    color: "transparent"
    implicitWidth: card.implicitWidth
    implicitHeight: card.implicitHeight
    ScreenTime { id: card; anchors.fill: parent }
}
