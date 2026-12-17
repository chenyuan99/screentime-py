const assert = require("node:assert/strict")
const {domain, interval} = require("../extension/worker.js")
const tab = {active: true, url: "https://user:pass@docs.Example.org:9090/private?secret=42#private", title: "private"}
assert.equal(domain(tab), "docs.example.org")
assert.equal(domain({...tab, active: false}), null)
assert.equal(domain({...tab, incognito: true}), null)
for (const url of ["file:///tmp/test", "chrome://settings", "chrome-extension://abc/options", "about:blank", "bogus"])
  assert.equal(domain({active: true, url}), null)
const previous = {at: 1000, domain: domain(tab)}
assert.deepEqual(interval(previous, 31000), {domain:"docs.example.org", ms:30000, end:31000})
assert.equal(interval(previous, 80000), null)
assert.equal(interval(previous, 800), null)
assert.equal(interval(undefined, 8000), null)
assert.equal(interval({at: 1000, domain:null}, 2000), null)

// Exercise the real event handlers and native host using a temporary state directory.
const fs = require("node:fs")
const path = require("node:path")
const vm = require("node:vm")
const {spawnSync} = require("node:child_process")
const os = require("node:os")
const temp = fs.mkdtempSync(path.join(os.tmpdir(), "screen-time-test-"))
const options = {env:{...process.env, XDG_STATE_HOME:temp}}
const event = () => ({addListener(fn) {this.fire = fn}})
let idle = false, focused = true, current = tab, clock = Date.now() - 60000
let stored = {}
const messages = []
const chromeMock = {
  action: {setBadgeText(){}, setTitle(){}, onClicked:event()},
  alarms:{onAlarm:event(),create(){}},
  idle: {queryState:()=>idle?"idle":"active",onStateChanged:event(),setDetectionInterval(){}},
  storage:{session:{get:()=>stored,set:v=>stored=v}},
  tabs:{query:()=>[current],onActivated:event(),onUpdated:event()},
  windows:{getLastFocused:()=>({focused,id:1}),onFocusChanged:event(),onRemoved:event()},
  runtime:{onInstalled:event(),onStartup:event(),sendNativeMessage(name, msg){
    assert.equal(name, "org.screentime_py.websites")
    messages.push(msg)
    const body = Buffer.from(JSON.stringify(msg)), header = Buffer.alloc(4)
    header[os.endianness()==="LE"?"writeUInt32LE":"writeUInt32BE"](body.length)
    const result = spawnSync("python3",[path.join(__dirname,"../website_host.py")],
      {...options,input:Buffer.concat([header,body])})
    assert.equal(result.status,0)
    return JSON.parse(result.stdout.subarray(4))
  }}
}
const context = vm.createContext({chrome:chromeMock,Date:{now:()=>clock},URL})
vm.runInContext(fs.readFileSync(path.join(__dirname,"../extension/worker.js"),"utf8"),context)
async function fire(event, ...args) {
  clock += 5000
  event.fire(...args)
  await vm.runInContext("queue",context)
}
async function simulate(){
  await fire(chromeMock.runtime.onInstalled)
  await fire(chromeMock.alarms.onAlarm,{name:"screen-time-tick"})
  current={...tab,url:"https://other.example.com/private"}
  await fire(chromeMock.tabs.onActivated)
  idle=true
  await fire(chromeMock.idle.onStateChanged)
  idle=false
  await fire(chromeMock.idle.onStateChanged)
  focused=false
  await fire(chromeMock.windows.onFocusChanged)
  focused=true
  current={...tab,incognito:true}
  await fire(chromeMock.windows.onFocusChanged)
  await fire(chromeMock.alarms.onAlarm,{name:"screen-time-tick"})
  const folder=path.join(temp,"screentime-py","websites")
  const totals={}
  for (const file of fs.readdirSync(folder).filter(f=>f.endsWith(".json"))) {
    for (const [key,value] of Object.entries(JSON.parse(fs.readFileSync(path.join(folder,file))))) {
      totals[key]=(totals[key]||0)+value
    }
  }
  assert.deepEqual(totals,{"docs.example.org":10000,"other.example.com":10000})
  assert.doesNotMatch(JSON.stringify(messages),/private|pass|secret/)
  console.log("Website worker and native messaging checks passed")
}
simulate().finally(()=>fs.rmSync(temp,{recursive:true,force:true}))
