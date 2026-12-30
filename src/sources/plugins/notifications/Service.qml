// Hands the notifications to Hyprisle and draws nothing itself.
//
// The shell of Omarchy never lets go of org.freedesktop.Notifications while it runs, so Hyprisle cannot own that name without
// restarting it. This takes the place of omarchy.notifications inside of the shell instead: it can be swapped in and out
// while everything runs, and what has not been answered yet goes along. It also answers `omarchy-shell notifications …`,
// which shortcuts and other programs use.
//
// Hyprisle writes this file. A change here is overwritten the next time it starts.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Services.Notifications
import qs.Commons

Item {
  id: service

  // Handed in by the shell.
  property var shell: null
  property var manifest: null

  // Other parts of the shell read this.
  property bool doNotDisturb: false
  // How many Hyprisle has on its strip right now.
  property int shown: 0
  // By their number: those nobody has closed yet, and those Hyprisle only keeps in its list.
  property var live: ({})
  property var old: ({})
  // How often Hyprisle was looked for in vain.
  property int missed: 0

  // Hyprisle writes its own number in here, to see that the shell has not kept an older version of this.
  readonly property string version: "@VERSION@"
  readonly property string runtime: Quickshell.env("XDG_RUNTIME_DIR")

  // ---- Hyprisle ----

  Socket {
    id: line
    path: service.runtime + "/hyprisle-notes.sock"
    parser: SplitParser { onRead: function(text) { service.hear(text) } }
    onConnectionStateChanged: {
      if (connected) service.begin()
      else service.forget()
    }
  }
  Timer {
    interval: 1000
    repeat: true
    triggeredOnStart: true
    running: !line.connected
    onTriggered: {
      line.connected = false
      line.connected = true
      service.missed += 1
      // Nobody would see a notification like this. Omarchy's own come back; Hyprisle takes over again when it starts.
      if (service.missed === 25)
        Util.execArgv(["omarchy-shell", "-q", "shell", "setPluginEnabled", "hyprisle.notifications", "false"])
    }
  }
  function say(what) {
    if (!line.connected) return
    line.write(JSON.stringify(what) + "\n")
    line.flush()
  }
  function begin() {
    missed = 0
    // Another Hyprisle than before knows nothing of those in the list.
    forget()
    say({ hello: 1, quiet: doNotDisturb })
    for (var id in live) tell(live[id])
  }
  function forget() {
    shown = 0
    var gone = old
    old = ({})
    for (var id in gone) if (live[id]) live[id].expire()
  }
  function hear(text) {
    var m
    try { m = JSON.parse(text) } catch (e) { return }
    if (typeof m.count === "number") shown = m.count
    if (typeof m.quiet === "boolean") setDoNotDisturb(m.quiet)
    if (Array.isArray(m.exec)) Util.execArgv(m.exec)
    if (typeof m.open === "string" && /^https?:\/\//.test(m.open)) Qt.openUrlExternally(m.open)
    var n = live[m.id]
    if (!n) return
    if (m.keep) old[m.id] = true
    if (typeof m.invoke === "string") {
      for (var i = 0; i < n.actions.length; i++)
        if (n.actions[i].identifier === m.invoke) { n.actions[i].invoke(); break }
      // One that stays by itself was closed by that already, as a rule.
      if (live[m.id]) live[m.id].dismiss()
    } else if (m.close === "dismissed") n.dismiss()
    else if (m.close === "expired") n.expire()
  }

  // ---- what comes in ----

  NotificationServer {
    id: server
    // Those that came before this was switched on still have a sender that listens.
    keepOnReload: true
    imageSupported: true
    actionsSupported: true
    bodyMarkupSupported: true
    bodyHyperlinksSupported: true
    persistenceSupported: true
    onNotification: function(n) { service.take(n) }
  }
  // The shell still has those from before this was switched on, but does not speak of them again.
  Component.onCompleted: Qt.callLater(function() {
    var there = server.trackedNotifications ? server.trackedNotifications.values : []
    for (var i = 0; i < there.length; i++) service.take(there[i])
  })
  function take(n) {
    var id = n.id
    if (live[id] === n) return
    n.tracked = true
    live[id] = n
    delete old[id]
    n.closed.connect(function(reason) {
      if (service.live[id] !== n) return
      delete service.live[id]
      delete service.old[id]
      service.say({ closed: id })
    })
    // A newer text for the same one changes it in place, one property after the other.
    var queued = false
    var later = function() {
      queued = false
      if (service.live[id] !== n) return
      delete service.old[id]
      service.tell(n)
    }
    var changed = function() {
      if (queued) return
      queued = true
      Qt.callLater(later)
    }
    var all = [n.summaryChanged, n.bodyChanged, n.appNameChanged, n.appIconChanged, n.imageChanged, n.urgencyChanged,
               n.expireTimeoutChanged, n.hintsChanged, n.actionsChanged]
    for (var i = 0; i < all.length; i++) all[i].connect(changed)
    tell(n)
  }
  function cut(value, most) { return typeof value === "string" ? value.slice(0, most) : "" }
  function json(value) { return Array.isArray(value) ? JSON.stringify(value) : cut(value, 32768) }
  function tell(n) {
    if (!line.connected) return
    var hints = n.hints || {}
    var actions = []
    for (var i = 0; i < Math.min(n.actions.length, 16); i++)
      actions.push([String(n.actions[i].identifier), cut(n.actions[i].text, 256)])
    var note = {
      id: n.id, app: cut(n.appName, 256), icon: cut(n.appIcon, 1024), desktop: cut(n.desktopEntry, 256),
      title: cut(n.summary, 2048), body: cut(n.body, 32768), urgency: Number(n.urgency), expire: Number(n.expireTimeout) || 0,
      transient: n.transient === true || hints["transient"] === true || hints["transient"] === 1,
      sticky: hints["omarchy-sticky"] === true || hints["omarchy-sticky"] === 1,
      pid: Number(hints["sender-pid"] || 0) || 0, glyph: cut(hints["omarchy-glyph"], 16),
      exec: json(hints["omarchy-exec-argv"]), buttons: json(hints["omarchy-actions"]), actions: actions, picture: ""
    }
    var image = String(n.image || "")
    if (image.indexOf("image://icon/") === 0) {
      image = image.slice("image://icon/".length)
      if (/^(\/|file:)/i.test(image)) note.picture = image
      else if (!note.icon) note.icon = cut(image, 1024)
    } else if (image.indexOf("image://") === 0) {
      drawings = drawings.concat([{ note: note, image: image }])
      return
    } else note.picture = cut(image, 4096)
    say({ note: note })
  }

  // ---- pictures ----
  //
  // One that came as pixels exists only in here. It is drawn once, where nobody can see it, and saved for Hyprisle.
  property var drawings: []
  property int drawn: 0
  property int tries: 0

  PanelWindow {
    id: desk
    visible: service.drawings.length > 0
    WlrLayershell.layer: WlrLayer.Background
    WlrLayershell.namespace: "hyprisle-pictures"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    exclusionMode: ExclusionMode.Ignore
    anchors { top: true; left: true }
    implicitWidth: 1
    implicitHeight: 1
    color: "transparent"
    mask: Region {}
    Item {
      anchors.fill: parent
      clip: true
      Image {
        id: picture
        width: 64
        height: 64
        cache: false
        fillMode: Image.PreserveAspectCrop
        source: service.drawings.length ? service.drawings[0].image : ""
      }
    }
  }
  Timer {
    interval: 20
    repeat: true
    running: service.drawings.length > 0
    onTriggered: {
      service.tries += 1
      // A picture that will not come is no reason to keep the words back.
      if (service.tries > 25 || picture.status === Image.Error) return service.deliver("")
      if (picture.status !== Image.Ready || !desk.backingWindowVisible) return
      var job = service.drawings[0]
      var file = service.runtime + "/hyprisle-notes/" + (++service.drawn) + ".png"
      var asked = picture.grabToImage(function(r) {
        var saved = r.saveToFile(file)
        if (service.drawings[0] === job) service.deliver(saved ? file : "")
      })
      if (asked) running = false
    }
  }
  function deliver(file) {
    var job = drawings[0]
    tries = 0
    drawings = drawings.slice(1)
    // Its sender may have taken it back meanwhile.
    if (!job || !live[job.note.id]) return
    job.note.picture = file
    say({ note: job.note })
  }

  // ---- do not disturb ----
  //
  // In the file Omarchy keeps it in, so it stays as it is whoever shows the notifications.
  FileView {
    id: quietFile
    path: Quickshell.env("HOME") + "/.local/state/omarchy/notifications/quiet.json"
    atomicWrites: true
    printErrors: false
    onLoaded: {
      var on = false
      try { on = JSON.parse(text()).dnd === true } catch (e) {}
      if (on === service.doNotDisturb) return
      service.doNotDisturb = on
      service.say({ quiet: on })
    }
  }
  function setDoNotDisturb(value) {
    var on = !!value
    if (on === doNotDisturb) return
    doNotDisturb = on
    quietFile.setText(JSON.stringify({ dnd: on }) + "\n")
    say({ quiet: on })
  }

  // ---- omarchy-shell notifications … ----

  function pass(what) {
    if (!line.connected) return "none"
    say(what)
    return "ok"
  }
  function runShortcut(method) {
    if (typeof ipc[method] !== "function") return false
    ipc[method]()
    return true
  }
  ShellIpc {
    id: ipc
    target: "notifications"

    function ping(): string { return "ok" }
    function isDnd(): string { return service.doNotDisturb ? "on" : "off" }
    function toggleDnd(): string {
      service.setDoNotDisturb(!service.doNotDisturb)
      return isDnd()
    }
    function setDnd(value: string): string {
      service.setDoNotDisturb(["true", "1", "on", "yes"].indexOf(String(value || "").toLowerCase()) >= 0)
      return isDnd()
    }
    function act(): string { return service.shown ? service.pass({ run: "act" }) : "none" }
    function dismissOne(): string { return service.shown ? service.pass({ run: "dismiss" }) : "none" }
    function dismissAll(): string { service.pass({ run: "dismissAll" }); return "ok" }
    function invokeLast(): string { return service.shown ? service.pass({ run: "open" }) : "none" }
    function invokeAction(n: int): string { return service.shown ? service.pass({ run: "press", n: n }) : "none" }
    function keyboard(): string { return service.pass({ run: "keyboard" }) === "ok" ? "on" : "none" }
    function showHistory(): string { service.pass({ run: "list" }); return "ok" }
    function expand(): string { return service.pass({ run: "list" }) === "ok" ? "expanded" : "collapsed" }
    function dismiss(summary: string): string {
      var part = String(summary || "")
      for (var id in service.live)
        if (part && String(service.live[id].summary).indexOf(part) >= 0) return service.pass({ run: "dismissLike", text: part })
      return "none"
    }
    function count(): string { return String(service.shown) }
    function probe(): string {
      return JSON.stringify({ toasts: service.shown, doNotDisturb: service.doNotDisturb, expanded: false, keyboardMode: false, hyprisle: line.connected, version: service.version })
    }
  }
}
