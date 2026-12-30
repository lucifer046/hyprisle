// What Omarchy's own menu finds, for the test `the_same_as_omarchy`: node menu_check.js MenuModel.js omarchy-menu.jsonc FOLDER
const fs = require("fs"), M = require(process.argv[2]), text = fs.readFileSync(process.argv[3], "utf8"), dir = process.argv[4]
let seed = 7
const roll = n => (seed = (seed * 48271) % 2147483647) % n
const merged = M.mergeMenuSources(M.parseMenuJsonc(text), [], "Go")
const words = "Zen Browser Photo Editor Map Viewer Music Video Font Tool System Monitor Docker Code Files Mail Calendar Steam Theme Notes Wifi Chrome".split(" ")
const app = i => ({ id: "apps.x" + i, parent: "apps", kind: "app", label: words[roll(words.length)] + (roll(3) ? " " + words[roll(words.length)] : ""), description: roll(2) ? words[roll(words.length)] + " for everybody" : "", aliases: roll(2) ? [words[roll(words.length)], "setup-" + i] : [], searchTerms: [], icon: "", when: "", checked: "", disabled: "", action: "", provider: "", alt: "", target: "", title: "" })
const rows = Array.from({ length: 90 }, (_, i) => app(i))
const all = M.mergeAppRows(merged.items, merged.itemOrder, rows)
const when = {}, checked = {}, disabled = {}
for (const id of merged.itemOrder) {
  const e = merged.items[id]
  if (e.when) when[id] = roll(3) > 0
  if (e.checked) checked[id] = roll(3) === 0
  if (e.disabled) disabled[id] = roll(3) === 0
}
const ids = o => Object.keys(o), { items, itemOrder } = all
fs.writeFileSync(dir + "/live.json", JSON.stringify({ off: ids(when).filter(i => !when[i]), on: ids(checked).filter(i => checked[i]), dim: ids(disabled).filter(i => disabled[i]), rows }))
const seen = e => M.isVisible(items, itemOrder, when, e)
const list = at => {
  const other = M.altVariantIds(items, itemOrder)
  const r = itemOrder.map(i => items[i]).filter(e => e.parent === at && !other[e.id] && seen(e))
  const low = s => s.toLowerCase(), by = (a, b) => (a < b ? -1 : a > b ? 1 : 0)
  return (at === "apps" ? r.sort((a, b) => by(low(a.label), low(b.label)) || by(a.id, b.id)) : r).map(e => e.id)
}
const find = (at, q) => {
  const r = itemOrder.map(i => items[i]).filter(e => e.id !== "root" && M.isDescendantOf(items, e.id, at) && M.matchesQuery(e, q, seen(e) && !M.isDisabled(disabled, e)))
  const sort = v => v.map(e => [M.searchScore(items, e, q), e.id]).sort((a, b) => a[0] - b[0]).map(x => x[1])
  return sort(r.filter(e => e.parent === at)).concat(sort(r.filter(e => e.parent !== at)))
}
const menus = itemOrder.filter(i => items[i].kind === "menu"), asked = new Set(["wi fi", "font size", "to a", "e", "2", "é", "x1", "setup 1"])
for (const i of itemOrder) for (const w of (items[i].label + " " + items[i].description).toLowerCase().split(/\s+/)) for (const n of [2, 4, 99]) if (w) asked.add(w.slice(0, n))
for (const i of itemOrder) asked.add(items[i].label)
const out = menus.map(at => ({ at, words: "", ids: list(at) }))
for (const w of [...asked].filter(w => w.isWellFormed())) {
  out.push({ at: "root", words: w, ids: find("root", w) })
  const at = menus[roll(menus.length)]
  out.push({ at, words: w, ids: find(at, w) })
}
fs.writeFileSync(dir + "/found.json", JSON.stringify(out))
