// Match launcher metadata after website allocation. The raw activity files stay untouched.
function decorate(report, lookup, iconPath) {
    if (!report?.details) return report
    const cache = new Map()
    function resolve(id) {
        if (cache.has(id)) return cache.get(id)
        const app = lookup(id)
        let url = ""
        for (const icon of app?.icons || []) {
            if (app.id && icon.startsWith("/") && /\.(png|svg)$/i.test(icon))
                url = "file://" + icon.split("/").map(encodeURIComponent).join("/")
            else if (icon && !icon.includes("/")) url = iconPath(icon, true)
            if (url) break
        }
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
                row.appIcon = url
                if (app?.id) {
                    const previous = grouped.get(app.id)
                    if (previous) {
                        previous.seconds += row.seconds
                        continue
                    }
                    if (row.id !== "google-chrome") row.name = app.name || row.name
                    row.id = app.id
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
