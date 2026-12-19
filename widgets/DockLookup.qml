import QtQuick
import Quickshell
import Quickshell.Io
import "/usr/share/omarchy/shell/plugins/dock/DockModel.js" as Dock

// Loaded optionally. Share Omarchy's installed helpers without starting a second dock.
Item {
    id: lookup
    property bool serve: false
    readonly property var entries: DesktopEntries.applications.values

    function resolve(raw) {
        try {
            return dockEntry(raw)
        } catch (_) {
            // An Omarchy update may change this internal interface.
            const entry = DesktopEntries.heuristicLookup(raw)
            return {id: entry?.id || "", name: entry?.name || "", icons: [entry?.icon || raw]}
        }
    }

    function dockEntry(raw) {
        const key = Dock.normalizeId(raw)
        const entry = DesktopEntries.heuristicLookup(key)
            || DesktopEntries.byId(Dock.claimingEntryId(key, entries) || Dock.webAppEntryId(key, entries))
        // Do not apply standInKey: browsers and terminals need independent time budgets.
        return {
            id: entry?.id || "",
            name: entry?.name || "",
            icons: Dock.iconCandidates(entry?.icon || "", entry?.id || key)
        }
    }

    // One local request per GPUI refresh. No history files or network access.
    SocketServer {
        active: lookup.serve && !!Quickshell.env("XDG_RUNTIME_DIR")
        path: Quickshell.env("XDG_RUNTIME_DIR") + "/screentime-dock-v1.sock"
        handler: Socket {
            id: client
            parser: SplitParser {
                splitMarker: "\n"
                onRead: data => {
                    let answer = []
                    try {
                        const ids = data.length <= 65536 ? JSON.parse(data) : null
                        if (Array.isArray(ids) && ids.length <= 512)
                            answer = ids.map(id => typeof id === "string" && id.length <= 256
                                             ? lookup.resolve(id) : null)
                    } catch (_) { /* invalid request or incompatible dock version */ }
                    client.write(JSON.stringify(answer) + "\n")
                    client.flush()
                    client.connected = false
                }
            }
        }
    }
}
