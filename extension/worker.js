// Only the previous host and timer live in session memory. Never persist URLs.
const host = "org.screentime_py.websites"
const alarm = "screen-time-tick"

function domain(tab) {
  if (!tab?.active || tab.incognito) return null
  try {
    const url = new URL(tab.url)
    if (!["http:", "https:"].includes(url.protocol)) return null
    return url.hostname.toLowerCase().replace(/\.$/, "") || null
  } catch {
    return null
  }
}

function interval(previous, now) {
  const ms = now - previous?.at
  // Drop long gaps caused by suspend, browser shutdown or a delayed alarm.
  if (!previous?.domain || !(ms > 0 && ms <= 65000)) return null
  return {domain: previous.domain, ms, end: now}
}

async function focusedDomain() {
  if (await chrome.idle.queryState(120) !== "active") return null
  try {
    const win = await chrome.windows.getLastFocused()
    if (!win.focused || win.incognito || win.state === "minimized") return null
    const [tab] = await chrome.tabs.query({active: true, windowId: win.id})
    return domain(tab)
  } catch {
    return null  // no browser windows
  }
}

async function send(message) {
  const reply = await chrome.runtime.sendNativeMessage(host, message)
  if (!reply?.ok) throw new Error("helper unavailable")
  await chrome.action.setBadgeText({text: ""})
  await chrome.action.setTitle({title: "Screen Time · Local tracking enabled"})
}

async function update(reset) {
  const now = Date.now()
  const {previous} = await chrome.storage.session.get("previous")
  const next = {at: now, domain: await focusedDomain()}
  await chrome.storage.session.set({previous: next})
  const active = reset ? null : interval(previous, now)
  if (active || reset) await send(active || {ping: true})
}

let queue = Promise.resolve()
function tick(reset = false) {
  queue = queue.then(() => update(reset)).catch(async () => {
    await chrome.action.setBadgeText({text: "!"})
    await chrome.action.setTitle({title: "Screen Time · Check the desktop helper"})
  })
}

function start() {
  chrome.idle.setDetectionInterval(120)
  chrome.alarms.create(alarm, {periodInMinutes: 0.5})
  tick(true)
}

if (typeof chrome !== "undefined") {
  chrome.runtime.onInstalled.addListener(start)
  chrome.runtime.onStartup.addListener(start)
  chrome.alarms.onAlarm.addListener(a => { if (a.name === alarm) tick() })
  chrome.windows.onFocusChanged.addListener(() => tick())
  chrome.windows.onRemoved.addListener(() => tick())
  chrome.tabs.onActivated.addListener(() => tick())
  chrome.tabs.onUpdated.addListener((_id, change, tab) => {
    if (tab.active && change.url) tick()
  })
  chrome.idle.onStateChanged.addListener(() => tick())
  chrome.action.onClicked.addListener(() => tick())
}
if (typeof module !== "undefined") module.exports = {domain, interval}
