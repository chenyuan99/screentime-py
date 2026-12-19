// Run the same launcher matching used by QuickShell against synthetic activity.
const assert = require("node:assert/strict")
const fs = require("node:fs")
const path = require("node:path")
const vm = require("node:vm")
const source = fs.readFileSync(path.join(__dirname, "../widgets/AppCatalog.js"), "utf8")
const decorate = vm.runInNewContext(source + "\ndecorate")
const entries = [
    {id: "org.example.Draw", name: "Drawing Studio", command: ["/usr/bin/draw"],
        startupClass: "DrawWindow", icon: "studio"},
    {id: "google-chrome", name: "Google Chrome", icon: "google-chrome"},
    {id: "first", name: "First", command: ["shared"]},
    {id: "second", name: "Second", command: ["shared"]}
]
const details = Array.from({length: 8}, () => ({activity: [
    {id: "google-chrome", name: "Chrome · Other", seconds: 20, kind: "app"},
    {id: "DrawWindow", name: "Drawwindow", seconds: 15, kind: "app"},
    {id: "org.example.draw.desktop", seconds: 10, kind: "app"},
    {id: "draw", seconds: 5, kind: "app"},
    {id: "shared", name: "Shared", seconds: 4, kind: "app"},
    {id: "draw", name: "Website", seconds: 3, kind: "site"}
]}))
const report = decorate({details}, entries, () => null, name => "icon:" + name)
for (const day of report.details) {
    assert.deepEqual(Array.from(day.activity, row => row.name),
                     ["Drawing Studio", "Chrome · Other", "Shared", "Website"])
    assert.equal(day.activity[0].seconds, 30)
    assert.equal(day.activity[0].appIcon, "icon:studio")
    assert.equal(day.activity.reduce((sum, row) => sum + row.seconds, 0), 57)
}
assert.equal(report.topActivity.length, 3)
console.log("QuickShell app matching and totals passed")
