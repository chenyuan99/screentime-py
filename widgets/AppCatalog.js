// Match launcher metadata after website allocation. The raw activity files stay untouched.
function decorate(report, entries, byId, iconPath) {
    if (!report?.details) return report
    const aliases = new Map()
    function alias(key, entry, rank) {
        if (!key) return
        key = key.toLowerCase()
        const prev = aliases.get(key)
        if (!prev || prev.rank < rank) aliases.set(key, {entry, rank})
        else if (prev.rank === rank && prev.entry?.id !== entry.id) prev.entry = null
    }
    function host(id) {
        const match = /^chrome-([^/]+?)__/.exec(id || "")
        return match ? "chrome-" + match[1] + "__" : ""
    }
    for (const e of entries) {
        alias(e.id, e, 5)
        alias(e.startupClass, e, 4)
        alias(host(e.startupClass), e, 1)
        alias(e.name, e, 3)
        const cmd = e.command || []
        for (const arg of cmd)
            if (arg.startsWith("--app-id=")) alias(arg.slice(9), e, 4)
        const bin = (cmd[0] || "").split("/").pop()
        if (!["env", "flatpak", "sh", "bash", "electron", "python3", "omarchy-launch-webapp"].includes(bin)) {
            alias(bin, e, 2)
            if (e.runInTerminal) alias("org.omarchy." + bin, e, 3)
        }
        if (e.id.includes(".")) alias(e.id.split(".").pop(), e, 1)
    }
    const cache = new Map()
    function resolve(id) {
        if (cache.has(id)) return cache.get(id)
        const raw = id.replace(/\.desktop$/i, "")
        const key = raw.toLowerCase()
        const match = aliases.get(key) || aliases.get(key.replace(/^org\.omarchy\./, "omarchy-"))
                     || aliases.get(host(key))
        const app = match ? match.entry : byId(raw)
        const icon = app?.icon
        let url = ""
        if (icon?.startsWith("/") && /\.(png|svg)$/i.test(icon))
            url = "file://" + icon.split("/").map(encodeURIComponent).join("/")
        else if (icon && !icon.includes("/")) url = iconPath(icon, true)
        const result = {app, url}
        cache.set(id, result)
        return result
    }
    for (const day of report.details) {
        const grouped = new Map()
        const rows = []
        for (const row of day.activity) {
            if (row.kind !== "site") {
                const {app, url} = resolve(row.id)
                if (app) {
                    const previous = grouped.get(app.id)
                    if (previous) {
                        previous.seconds += row.seconds
                        continue
                    }
                    if (row.id !== "google-chrome") row.name = app.name || row.name
                    row.id = app.id
                    row.appIcon = url
                    grouped.set(app.id, row)
                }
            }
            rows.push(row)
        }
        day.activity = rows.sort((a, b) => b.seconds - a.seconds)
    }
    report.topActivity = report.details[6].activity.slice(0, 3)
    return report
}
