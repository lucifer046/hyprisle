// Opens the clipboard history in Hyprisle.
//
// This takes the place of omarchy.clipboard inside of the shell, but it runs that very same code: what is copied is still
// recorded, kept and thrown away by Omarchy, in Omarchy's own file. Only the window is another one. Should Hyprisle not
// answer, the window of Omarchy opens as before.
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
    source: "file://" + root.omarchyPath + "/shell/plugins/clipboard/Clipboard.qml"
    onLoaded: if ("omarchyPath" in item) item.omarchyPath = root.omarchyPath
  }
  // Everything of Omarchy that is used below. If an update has changed it, Hyprisle leaves the clipboard alone.
  function sound() {
    var o = own.item
    return !!o && Array.isArray(o.history) && ["open", "close", "entryKey", "pruneRemovedImages", "saveHistory"].every(function(f) { return typeof o[f] === "function" })
  }
  function probe(arg) { return sound() ? "ready " + version : "waiting" }

  // ---- opening ----

  property string wish: ""
  property bool waits: false
  // Hyprisle has picked up. That it hangs up again is no failure then, although the socket calls it one.
  property bool heard: false

  function open(payload) {
    if (waits) return
    // It stays switched on after Hyprisle has hung up, and would not call again.
    line.connected = false
    wish = payload || "{}"
    waits = true
    heard = false
    late.restart()
    line.connected = true
  }
  function close() {
    if (opened) own.item.close()
  }
  // Omarchy's own window.
  function openOwn(arg) {
    waits = false
    late.stop()
    if (own.item) own.item.open(wish || "{}")
  }
  Socket {
    id: line
    path: Quickshell.env("XDG_RUNTIME_DIR") + "/hyprisle.sock"
    // Hyprisle says nothing if all went well, and hangs up.
    parser: SplitParser { onRead: function(text) { if (text && root.waits) root.openOwn("") } }
    onConnectionStateChanged: {
      if (connected) {
        root.heard = true
        write("panel\tclipboard\n")
        flush()
      } else {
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

  // ---- what Hyprisle asks for ----

  // The same number in Hyprisle: FNV-1a over what makes an entry that entry. So the right one goes, even if something was
  // copied in between.
  function mark(entry) {
    var key = own.item.entryKey(entry), h = 0x811c9dc5
    for (var i = 0; i < key.length; i++) h = Math.imul(h ^ key.charCodeAt(i), 0x01000193)
    return h >>> 0
  }
  function keep(next) {
    var before = own.item.history
    own.item.history = next
    own.item.pruneRemovedImages(before, next)
    own.item.saveHistory()
  }
  function remove(which) {
    if (!sound() || own.item.historyLoaded !== true) return "waiting"
    var all = own.item.history
    var next = all.filter(function(e) { return root.mark(e) !== Number(which) })
    if (next.length === all.length) return "gone"
    keep(next)
    return "ok"
  }
  function clear(arg) {
    if (!sound() || own.item.historyLoaded !== true) return "waiting"
    keep([])
    return "ok"
  }
}
