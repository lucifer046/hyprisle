// Shows changes of the volume and the brightness in Hyprisle, and whether the microphone is on.
//
// This takes the place of omarchy.osd inside of the shell, but it runs that very same code, or the copy of it that somebody has
// made for themselves: whatever is none of these three, such as the touchpad or a program that starts, is still shown there.
// Should Hyprisle not answer, or say that it cannot be seen there now, so are they.
//
// Hyprisle writes this file. A change here is overwritten the next time it starts.
import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons

Item {
  id: root

  // Handed in by the shell.
  property string omarchyPath: Quickshell.env("OMARCHY_PATH") || "/usr/share/omarchy"
  property var shell: null
  property var manifest: null

  readonly property string version: "@VERSION@"
  // The file of a copy that was in use before, or nothing.
  readonly property string theirs: "@THEIRS@"
  property bool broken: false
  readonly property bool opened: !!own.item && own.item.opened === true

  // Scripts come this way. The display in `own` has the same address, and the first one is asked: so that waits for this one.
  ShellIpc {
    id: ear
    target: "osd"
    function show(payloadJson: string): string { return root.open(payloadJson) ? "ok" : "invalid payload: " + payloadJson }
    function close(): string { root.close(); return "ok" }
    function state(): string { return root.opened ? "open" : "closed" }
    function ping(): string { return "ok" }
  }
  Loader {
    id: own
    active: ear.enabled
    source: "file://" + (root.theirs && !root.broken ? root.theirs : root.omarchyPath + "/shell/plugins/osd/Osd.qml")
    onStatusChanged: if (status === Loader.Error && root.theirs) Qt.callLater(function() { root.broken = true })
  }
  // Everything of Omarchy that is used below. If an update has changed it, Hyprisle leaves the display alone.
  function sound() {
    var o = own.item
    return !!o && ["open", "close"].every(function(f) { return typeof o[f] === "function" })
  }
  function probe(arg) { return sound() ? "ready " + version : "waiting" }

  // ---- what it is ----

  // The panel for the sound sends the sign itself instead of its name.
  readonly property var loud: [0xf026, 0xf027, 0xf028, 0xf02cb, 0xf057e, 0xf057f, 0xf0580]
  readonly property var mute: [0xeee8, 0xf075f, 0xf0581]

  // As Hyprisle wants to hear it, or nothing if this is something else.
  function level(p) {
    var value = p.value === undefined || p.value === null || p.value === "" ? NaN : Number(p.value)
    var icon = String(p.icon || "").toLowerCase(), sign = icon.codePointAt(0)
    // That there is no microphone at all comes with another name, and is a message like any other.
    var mic = /^mic(rophone)?(-muted)?$/.exec(icon)
    if (mic) return "mic\t" + (mic[2] ? 1 : 0)
    if (p.message || !isFinite(value)) return ""
    if (icon === "brightness" || icon === "display") return "light\t" + value * 100 / (Number(p.max) || 100)
    var off = /^(volume-)?muted?$/.test(icon) || mute.indexOf(sign) >= 0
    // It may go beyond 100, and is in percent whatever the end of the bar is.
    return off || /^volume(-|$)/.test(icon) || loud.indexOf(sign) >= 0 ? "volume\t" + value + "\t" + (off ? 1 : 0) : ""
  }

  // ---- showing it ----

  property string wish: ""
  // What came while Hyprisle was still asked about the one before. Only the last of them matters.
  property string next: ""
  property bool waits: false
  // Hyprisle has picked up. That it hangs up again is no failure then, although the socket calls it one.
  property bool heard: false

  function open(payload) {
    var p
    try { p = JSON.parse(payload || "{}") || ({}) } catch (e) { return false }
    var what = level(p)
    if (!what) {
      if (own.item) own.item.open(payload)
      return true
    }
    if (waits) {
      next = payload
      return true
    }
    // It stays switched on after Hyprisle has hung up, and would not call again.
    line.connected = false
    line.says = "level\t" + what + "\n"
    wish = payload
    waits = true
    heard = false
    late.restart()
    line.connected = true
    return true
  }
  function close() {
    if (own.item) own.item.close()
  }
  function done() {
    waits = false
    late.stop()
    if (next) Qt.callLater(function() {
      var last = root.next
      root.next = ""
      if (last) root.open(last)
    })
  }
  // The display at the bottom of the screen.
  function openOwn() {
    if (own.item) own.item.open(wish)
    done()
  }
  Socket {
    id: line
    property string says: ""
    path: Quickshell.env("XDG_RUNTIME_DIR") + "/hyprisle.sock"
    // Hyprisle says nothing if it can be seen there, and hangs up.
    parser: SplitParser { onRead: function(text) { if (text && root.waits) root.openOwn() } }
    onConnectionStateChanged: {
      if (connected) {
        root.heard = true
        write(says)
        flush()
      } else if (root.waits && root.heard) {
        root.done()
      }
    }
    onError: if (root.waits && !root.heard) root.openOwn()
  }
  Timer {
    id: late
    interval: 400
    onTriggered: {
      root.heard = false
      line.connected = false
      root.openOwn()
    }
  }
}
