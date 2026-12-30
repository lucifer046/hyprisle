// Opens the menu of Omarchy in Hyprisle.
//
// This takes the place of omarchy.menu inside of the shell, but it runs that very same code: which programs there are, which
// conditions are met, what an entry does and how a program is started or removed is still up to Omarchy. Hyprisle reads the file
// of the menu and shows it. Should Hyprisle not answer, the window of Omarchy opens as before; so it does for the questions
// that tools of Omarchy ask with it, and for the list of shortcuts.
//
// Hyprisle writes this file. A change here is overwritten the next time it starts.
import QtQuick
import Quickshell
import Quickshell.Io

Item {
  id: root

  // Handed in by the shell.
  property string omarchyPath: Quickshell.env("OMARCHY_PATH") || "/usr/share/omarchy"
  property var shell: null
  property var manifest: null

  readonly property string version: "@VERSION@"
  // The shell asks this to know whether a shortcut opens or closes. Hyprisle decides that for its own panel.
  readonly property bool opened: !!own.item && own.item.opened === true

  Loader {
    id: own
    source: "file://" + root.omarchyPath + "/shell/plugins/menu/Menu.qml"
    onLoaded: {
      if ("omarchyPath" in item) item.omarchyPath = root.omarchyPath
      if ("shell" in item) item.shell = root.shell
    }
  }
  onShellChanged: if (own.item && "shell" in own.item) own.item.shell = shell

  // Everything of Omarchy that is used below. If an update has changed it, Hyprisle leaves the menu alone.
  function sound() {
    var o = own.item
    return !!o && !!o.appLibrary && !!o.items && Array.isArray(o.itemOrder) && !!o.whenResults && !!o.checkedResults && !!o.disabledResults
      && ["open", "close", "item", "runAction", "evaluateGuards", "invalidateVolatileProvider", "loadProviderForMenu", "loadProvidersForSearch"].every(function(f) { return typeof o[f] === "function" })
  }
  function probe(arg) { return sound() && own.item.rowsLoaded === true ? "ready " + version : "waiting" }

  // ---- opening ----

  property string wish: ""
  property bool waits: false
  // Hyprisle has picked up. That it hangs up again is no failure then, although the socket calls it one.
  property bool heard: false
  // Hyprisle shows the menu, as far as we know, and wants to hear what changes.
  property bool shows: false

  function open(payload) {
    if (waits) return
    wish = payload || "{}"
    var p = ({})
    try { p = JSON.parse(wish) || ({}) } catch (e) { }
    if (p.mode || !sound()) {
      openOwn("")
      return
    }
    // The last answers are good enough to begin with; what is different is told a moment later.
    own.item.loadProviderForMenu("apps")
    own.item.evaluateGuards()
    if (typeof own.item.appLibrary.refreshIcons === "function") own.item.appLibrary.refreshIcons()
    // It stays switched on after Hyprisle has hung up, and would not call again.
    line.connected = false
    line.says = "menu\t" + String(p.initialMenu || p.menu || "root").replace(/\s/g, " ") + "\t" + live() + "\n"
    waits = true
    heard = false
    late.restart()
    line.connected = true
  }
  function close() {
    if (opened) own.item.close()
    else if (shows) tell("menu-close")
  }
  // Omarchy's own window.
  function openOwn(arg) {
    waits = false
    shows = false
    late.stop()
    if (own.item) own.item.open(wish || "{}")
  }
  Socket {
    id: line
    property string says: ""
    path: Quickshell.env("XDG_RUNTIME_DIR") + "/hyprisle.sock"
    // Hyprisle says nothing if all went well, and hangs up.
    parser: SplitParser { onRead: function(text) { if (text && root.waits) root.openOwn("") } }
    onConnectionStateChanged: {
      if (connected) {
        root.heard = true
        write(says)
        flush()
      } else {
        if (root.waits) root.shows = true
        root.waits = false
        late.stop()
      }
    }
    onError: if (root.waits && !root.heard) root.openOwn("")
  }
  Timer {
    id: late
    interval: 700
    onTriggered: {
      line.connected = false
      root.openOwn("")
    }
  }

  // ---- what is not in the file ----

  function live() {
    var o = own.item, rows = []
    for (var i = 0; i < o.itemOrder.length; i++) {
      var e = o.items[o.itemOrder[i]]
      if (!e || (e.kind !== "app" && !e.providerMenu)) continue
      var app = e.kind === "app"
      rows.push({
        id: e.id, parent: e.parent, kind: e.kind, icon: e.icon, label: e.label, description: e.description, aliases: e.aliases,
        searchTerms: (e.searchTerms || []).concat(e.snapshotTitle ? [e.snapshotTitle] : []),
        appIcon: app ? e.appIcon : "", picture: app ? String(o.appLibrary.iconSource(e.appIcon) || "") : ""
      })
    }
    function those(all, yes) { return Object.keys(all).filter(function(id) { return all[id] === yes }) }
    return JSON.stringify({ off: those(o.whenResults, false), on: those(o.checkedResults, true), dim: those(o.disabledResults, true), rows: rows })
  }
  Connections {
    target: own.item
    ignoreUnknownSignals: true
    function onItemsChanged() { if (root.shows || root.waits) more.restart() }
    function onDisabledResultsChanged() { if (root.shows || root.waits) more.restart() }
  }
  // Many things change at once.
  Timer {
    id: more
    interval: 40
    onTriggered: {
      if (root.waits) restart()
      else if (root.shows && root.sound()) root.tell("menu-more\t" + root.live())
    }
  }
  function tell(text) {
    news.connected = false
    news.says = text + "\n"
    news.connected = true
  }
  Socket {
    id: news
    property string says: ""
    path: line.path
    // It says so once nobody looks at the menu any more.
    parser: SplitParser { onRead: function(text) { if (text) root.shows = false } }
    onConnectionStateChanged: if (connected) { write(says); flush() }
    onError: { }
  }

  // ---- what Hyprisle asks for ----

  // The list of a menu that is not in the file, or with no name all of them, for the search.
  function fill(id) {
    if (!sound()) return "waiting"
    if (id) {
      own.item.invalidateVolatileProvider(id)
      own.item.loadProviderForMenu(id)
    } else {
      own.item.loadProvidersForSearch()
    }
    return "ok"
  }
  function run(id) {
    var e = sound() ? own.item.item(id) : null
    if (!e || !e.action) return "gone"
    // Omarchy would open its own window for this.
    var again = /^omarchy-shell shell summon omarchy\.menu(?: '([^']*)')?$/.exec(e.action)
    if (again) open(again[1] || "{}")
    else own.item.runAction(e.action)
    return "ok"
  }
  function app(id) {
    var e = sound() ? own.item.item(id) : null
    return e && e.kind === "app" ? e : null
  }
  function launch(id) {
    var e = app(id)
    if (!e) return "gone"
    own.item.appLibrary.launch(e.appId, e.label)
    return "ok"
  }
  function remove(id) {
    var e = app(id)
    if (!e) return "gone"
    own.item.appLibrary.remove(e.appId, e.label)
    return "ok"
  }
}
