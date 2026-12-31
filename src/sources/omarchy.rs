//! What belongs to Omarchy: its bar, the widgets somebody has put there, its switches.
use super::run::{self, words};
use super::{thread, Msg, Post};
use crate::draw::signs::Sign;
use serde_json::Value;
use skia_safe::Image;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// What somebody has on the bar of Omarchy.
#[derive(Clone, Debug, Default)]
pub struct Bar {
    /// The last word of every widget, in their order. A copy that somebody has made of one ends in the same word.
    pub kinds: Vec<String>,
    pub extras: Vec<Extra>,
}
/// Something that has a panel in Omarchy and no pill of its own here.
#[derive(Clone, Debug)]
pub struct Extra {
    pub id: String,
    pub name: String,
    pub sign: Sign,
    /// The picture it brings itself.
    pub image: Option<Image>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Switches {
    pub quiet: bool,
    pub night: bool,
    pub awake: bool,
    pub update: bool,
    pub camera: bool,
    pub reminders: u64,
    /// Programs may become root, or somebody may log in, without a password.
    pub sudo: bool,
    pub login: bool,
}

fn home(rest: &str) -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(rest)
}
fn settings() -> Value {
    let own = std::fs::read_to_string(home(".config/omarchy/shell.json")).ok();
    let text = own.or_else(|| std::fs::read_to_string("/usr/share/omarchy/config/omarchy/shell.json").ok()).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}
fn widgets(v: &Value) -> Vec<&Value> {
    let l = &v["bar"]["layout"];
    ["left", "centerBegin", "center", "centerEnd", "right", "tray"].iter().flat_map(|s| l[*s].as_array().into_iter().flatten()).collect()
}
fn id(w: &Value) -> &str {
    w.as_str().or(w["id"].as_str()).unwrap_or("")
}
/// These are pills, or parts of one. A copy that somebody has made of one ends in the same word.
const OURS: [&str; 19] = [
    "menu",
    "workspaces",
    "active-window",
    "indicators",
    "clock",
    "weather",
    "system-update",
    "tray",
    "keyboard-layout",
    "system-stats",
    "bluetooth",
    "network",
    "audio",
    "monitor",
    "power",
    "media",
    "spacer",
    "microphone",
    "battery",
];
fn kinds_of(v: &Value) -> Vec<String> {
    let mut all: Vec<String> = vec![];
    for k in widgets(v).into_iter().map(id).filter(|i| !i.is_empty()).map(|i| i.split_once('.').map_or(i, |x| x.1)) {
        if !all.iter().any(|a| a == k) {
            all.push(k.into());
        }
    }
    all
}
fn extras_of(v: &Value, about: impl Fn(&str) -> (Option<String>, Option<Sign>, Option<Image>)) -> Vec<Extra> {
    let kind = |i: &str| i.split_once('.').map_or(i, |x| x.1).to_string();
    let rest = widgets(v).into_iter().map(id).filter(|i| !i.is_empty() && !OURS.contains(&kind(i).as_str()));
    let sign = |k: &str| match k {
        "agents" => Sign::Agents,
        "camera" => Sign::Camera,
        "mv7plus" => Sign::Mic,
        "assistant" => Sign::Sparkles,
        "elsewhen" => Sign::Globe,
        "tailscale" => Sign::Shield,
        "dropbox" => Sign::Box,
        "speedtest" | "disk-speedtest" => Sign::Fast,
        _ => Sign::Puzzle,
    };
    rest.map(|i| {
        let (name, own, image) = about(i);
        let known = Some(sign(&kind(i))).filter(|s| *s != Sign::Puzzle);
        Extra { id: i.into(), name: name.unwrap_or_else(|| crate::logic::i18n::capital(&kind(i).replace('-', " "))), sign: known.or(own).unwrap_or(Sign::Puzzle), image }
    })
    .collect()
}
pub fn bar() -> Bar {
    let v = settings();
    Bar { kinds: kinds_of(&v), extras: extras_of(&v, about) }
}
/// What a widget is called, and its icon: a picture that somebody has put into our folder for it, or that it brings along, or the
/// first sign it writes on its button.
fn about(i: &str) -> (Option<String>, Option<Sign>, Option<Image>) {
    let dir = home(".config/omarchy/plugins").join(i);
    let about: Value = std::fs::read_to_string(dir.join("manifest.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let name = about["barWidget"]["displayName"].as_str().or(about["name"].as_str()).map(String::from);
    let ours = crate::config::config_dir().join("icons");
    let given = about["icon"].as_str().unwrap_or("");
    let mut files: Vec<PathBuf> = ["svg", "png"].iter().map(|e| ours.join(format!("{i}.{e}"))).collect();
    // Only a file of the plugin itself, and no way out of its folder.
    let plain = |p: &str| p.contains('.') && std::path::Path::new(p).components().all(|c| matches!(c, std::path::Component::Normal(_)));
    files.extend(plain(given).then(|| dir.join(given)));
    files.extend(["icon.svg", "icon.png"].map(|f| dir.join(f)));
    let image = files.iter().filter(|f| f.is_file()).find_map(|f| super::apps::load(f));
    let code = about["entryPoints"]["barWidget"].as_str().filter(|p| plain(p)).and_then(|p| std::fs::read_to_string(dir.join(p)).ok());
    let mut letters = given.chars();
    let sign = letters.next().filter(|_| letters.next().is_none()).or_else(|| written(&code.unwrap_or_default())).map(Sign::of);
    (name, sign, image)
}
/// The sign on the button in the bar, if it is always the same one.
fn written(code: &str) -> Option<char> {
    let button = &code[code.find("BarIconButton {").or_else(|| code.find("WidgetButton {"))?..];
    let text = button.lines().take(12).find_map(|l| l.trim().strip_prefix("text:"))?.trim();
    let mut inside = text.strip_prefix('"')?.strip_suffix('"')?.chars();
    let c = inside.next().filter(|c| matches!(*c as u32, 0xE000..=0xF8FF | 0xF0000..=0xFFFFF))?;
    inside.next().is_none().then_some(c)
}
/// The cities of its world clock, and how many minutes they are ahead of UTC right now.
pub fn cities() -> Vec<(String, i64)> {
    let v = settings();
    let all = widgets(&v).into_iter().find(|w| id(w).ends_with(".elsewhen")).and_then(|w| w["cities"].as_array());
    all.into_iter()
        .flatten()
        .filter_map(|c| {
            let zone = c["zone"].as_str().filter(|z| z.chars().all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c)))?;
            let o = std::process::Command::new("date").arg("+%z").env("TZ", zone).output().ok()?;
            Some((c["name"].as_str()?.to_string(), ahead(String::from_utf8_lossy(&o.stdout).trim())?))
        })
        .collect()
}
/// `+0530` → 330
fn ahead(t: &str) -> Option<i64> {
    let (sign, n) = (if t.starts_with('-') { -1 } else { 1 }, t.get(1..5)?.parse::<i64>().ok()?);
    Some(sign * (n / 100 * 60 + n % 100))
}

/// Open or close a panel of Omarchy.
/// The agents that somebody has switched off in the settings of its widget.
pub fn agents_off() -> Vec<String> {
    agents_off_of(&settings())
}
fn agents_off_of(v: &Value) -> Vec<String> {
    let all = widgets(v).into_iter().find(|w| id(w).ends_with(".agents")).and_then(|w| w["providers"].as_object());
    all.into_iter().flatten().filter(|(_, p)| p["enabled"] == false).map(|(name, _)| name.clone()).collect()
}
pub fn panel(id: &str) {
    run::go(words(&["omarchy-shell", "-q", "shell", "toggle", id, "{}"]));
}
pub fn menu(which: &str) {
    run::go(words(&["omarchy-shell", "-q", "shell", "toggle", "omarchy.menu", &format!("{{\"menu\":\"{which}\"}}")]));
}

/// Written down while the bar of Omarchy is hidden because of us, so that one that somebody has hidden stays hidden. It is
/// kept over a restart of the computer, because what Omarchy remembers is kept too.
fn mark() -> PathBuf {
    crate::config::state_dir().join("bar-hidden")
}
fn off() -> PathBuf {
    home(".local/state/omarchy/toggles/bar-off")
}
/// Hiding and showing takes several steps, and more than one thread asks for it.
fn alone() -> MutexGuard<'static, ()> {
    static BAR: Mutex<()> = Mutex::new(());
    BAR.lock().unwrap_or_else(|e| e.into_inner())
}
/// `high`: how much room our strip takes, so that the notifications and panels of Omarchy open below it.
pub fn hide_bar(high: i32) {
    let _alone = alone();
    if !run::exists("omarchy-toggle-bar") || (off().exists() && !mark().exists()) {
        return;
    }
    let _ = std::fs::create_dir_all(crate::config::state_dir());
    if std::fs::write(mark(), "").is_ok() {
        // The height comes first: see `keep_hidden`.
        make_room(Some(high));
        run::ask(&["omarchy-toggle-bar", "on"]);
        keep_hidden();
    }
}
pub fn show_bar() {
    let _alone = alone();
    if mark().exists() {
        make_room(None);
        run::ask(&["omarchy-toggle-bar", "off"]);
        let _ = std::fs::remove_file(mark());
    }
}
/// Omarchy hides its bar by moving it up by its own height. When its height changes after that, it asks for room at the edge again,
/// and if our strip was there first, as after a login, Hyprland puts it below the room of our strip: back on the screen, on top of
/// us. So look for a while after everything that can change it. Hiding it once more puts it right.
pub fn keep_hidden() {
    static LAST: AtomicU32 = AtomicU32::new(0);
    if !mark().exists() {
        return;
    }
    let me = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    thread("bar", move || {
        // The shell may still be starting, and it takes a moment until it has read its settings.
        for wait in [400, 600, 1000, 2000, 4000] {
            std::thread::sleep(Duration::from_millis(wait));
            let _alone = alone();
            // Somebody else looks now, or the bar may be seen again.
            if LAST.load(Ordering::Relaxed) != me || !mark().exists() || !off().exists() {
                return;
            }
            let get = |what: &str| super::desk::ask(what).and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or_default();
            if in_sight(&get("j/layers"), &get("j/monitors")) {
                run::ask(&["omarchy-toggle-bar", "off"]);
                std::thread::sleep(Duration::from_millis(200));
                run::ask(&["omarchy-toggle-bar", "on"]);
            }
        }
    });
}
/// Is any part of the bar of Omarchy on its screen?
fn in_sight(layers: &Value, monitors: &Value) -> bool {
    let n = |v: &Value| v.as_f64().unwrap_or(0.0);
    monitors.as_array().into_iter().flatten().any(|m| {
        let scale = Some(n(&m["scale"])).filter(|s| *s > 0.0).unwrap_or(1.0);
        let (mut w, mut h) = (n(&m["width"]) / scale, n(&m["height"]) / scale);
        if m["transform"].as_i64().is_some_and(|t| t % 2 == 1) {
            std::mem::swap(&mut w, &mut h);
        }
        let (x, y) = (n(&m["x"]), n(&m["y"]));
        let levels = m["name"].as_str().and_then(|name| layers[name]["levels"].as_object());
        levels.into_iter().flat_map(|l| l.values()).filter_map(Value::as_array).flatten().filter(|l| l["namespace"] == BAR).any(|l| {
            // Less than one pixel is only rounding.
            let over = |from: f64, long: f64, start: f64, all: f64| (from + long).min(start + all) - from.max(start) >= 1.0;
            over(n(&l["x"]), n(&l["w"]), x, w) && over(n(&l["y"]), n(&l["h"]), y, h)
        })
    })
}
/// What Hyprland calls the bar of Omarchy.
pub const BAR: &str = "omarchy-bar";

/// One of our plugins for the shell of Omarchy, in the place of its own. See the files in `plugin/` for why.
pub struct Plugin {
    pub id: &'static str,
    file: &'static str,
    about: &'static str,
    code: &'static str,
    /// How to ask whether it works.
    ask: &'static [&'static str],
    /// What stays with Omarchy without it.
    what: &'static str,
}
pub const NOTES: Plugin = Plugin {
    id: "hyprisle.notifications",
    file: "Service.qml",
    about: include_str!("plugins/notifications/manifest.json"),
    code: include_str!("plugins/notifications/Service.qml"),
    ask: &["omarchy-shell", "notifications", "probe"],
    what: "notifications",
};
pub const CLIPS: Plugin = Plugin {
    id: "hyprisle.clipboard",
    file: "Clipboard.qml",
    about: include_str!("plugins/clipboard/manifest.json"),
    code: include_str!("plugins/clipboard/Clipboard.qml"),
    ask: &["omarchy-shell", "shell", "call", "hyprisle.clipboard", "probe", ""],
    what: "clipboard",
};
pub const MENU: Plugin = Plugin {
    id: "hyprisle.menu",
    file: "Menu.qml",
    about: include_str!("plugins/menu/manifest.json"),
    code: include_str!("plugins/menu/Menu.qml"),
    ask: &["omarchy-shell", "shell", "call", "hyprisle.menu", "probe", ""],
    what: "menu",
};
pub const LEVELS: Plugin = Plugin {
    id: "hyprisle.osd",
    file: "Osd.qml",
    about: include_str!("plugins/osd/manifest.json"),
    code: include_str!("plugins/osd/Osd.qml"),
    ask: &["omarchy-shell", "shell", "call", "hyprisle.osd", "probe", ""],
    what: "volume and brightness",
};
impl Plugin {
    /// Its files. The shell remembers code by the name of its file, and what is in a folder, so a new version gets a new one.
    fn files(&self) -> (String, [(String, String); 2]) {
        let code = self.code.replace("\"@THEIRS@\"", &Value::from(if self.id == LEVELS.id { theirs() } else { String::new() }).to_string());
        let version = format!("{:08x}", code.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)));
        let name = format!("v-{version}/{}", self.file);
        let all = [(name.clone(), code.replace("@VERSION@", &version)), ("manifest.json".into(), self.about.replace(self.file, &name))];
        (version, all)
    }
    fn dir(&self) -> PathBuf {
        home(".config/omarchy/plugins").join(self.id)
    }
    fn on(&self, v: &Value) -> bool {
        v["plugins"].as_array().is_some_and(|a| a.iter().any(|p| id(p) == self.id))
    }
    fn switch(&self, on: bool) -> bool {
        turn(self.id, on)
    }
    /// Put it where the shell looks for it. The answer: whether something is new there.
    fn install(&self) -> std::io::Result<bool> {
        let (_, files) = self.files();
        let mut new = false;
        for (name, text) in &files {
            let file = self.dir().join(name);
            if !std::fs::read_to_string(&file).is_ok_and(|t| t == *text) {
                std::fs::create_dir_all(file.parent().unwrap_or(&file))?;
                std::fs::write(&file, text)?;
                new = true;
            }
        }
        for old in std::fs::read_dir(self.dir())?.flatten() {
            let name = old.file_name().to_string_lossy().into_owned();
            if name.starts_with("v-") && !files[0].0.starts_with(&name) {
                // Nothing but this one file was ever put there.
                let _ = std::fs::remove_file(old.path().join(self.file));
                let _ = std::fs::remove_dir(old.path());
            }
        }
        Ok(new)
    }
    /// From now on this comes to us. The shell may still be starting, so it can take a while.
    fn take(&self, mut new: bool) -> bool {
        let (version, _) = self.files();
        let mut failed = 0;
        for _ in 0..60 {
            if new {
                // The shell has to find the files first, and let go of the version before.
                self.switch(false);
                run::ask(&["omarchy-shell", "shell", "rescanPlugins"]);
                std::thread::sleep(Duration::from_millis(400));
            }
            if self.switch(true) {
                for _ in 0..25 {
                    if run::ask(self.ask).is_some_and(|t| t.contains(&version)) {
                        return true;
                    }
                    std::thread::sleep(Duration::from_millis(60));
                }
                // Something is wrong with it. Until it works Omarchy has to do this.
                self.switch(false);
                failed += 1;
                if failed == 3 {
                    break;
                }
            }
            new = true;
            std::thread::sleep(Duration::from_millis(600));
        }
        eprintln!("hyprisle: our plugin does not run in the shell of Omarchy, so this stays with Omarchy: {}", self.what);
        false
    }
}
fn manifest(id: &str) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(home(".config/omarchy/plugins").join(id).join("manifest.json")).ok()?).ok()
}
/// The displays for the volume that somebody has made out of Omarchy's, and that are on. The shell does not switch one copy off
/// for another, so theirs would go on beside ours.
fn copies_of(v: &Value, manifest: impl Fn(&str) -> Option<Value>) -> Vec<String> {
    let on = v["plugins"].as_array().into_iter().flatten().map(id).filter(|i| *i != LEVELS.id && !i.contains('/'));
    on.filter(|i| manifest(i).is_some_and(|m| m["omarchy"]["clonedFrom"] == "omarchy.osd")).map(String::from).collect()
}
/// Their names, while they are off because of us. Kept over a restart of the computer, as what the shell remembers is.
fn copies() -> PathBuf {
    crate::config::state_dir().join("osd-before")
}
/// The file of the one that was on before: what we do not show, it still does.
fn theirs() -> String {
    let file = |id: &str| Some(home(".config/omarchy/plugins").join(id).join(manifest(id)?["entryPoints"]["panel"].as_str()?)).filter(|f| f.is_file());
    std::fs::read_to_string(copies()).ok().and_then(|t| t.lines().find_map(file)).map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()
}
fn turn(id: &str, on: bool) -> bool {
    run::ask(&["omarchy-shell", "shell", "setPluginEnabled", id, if on { "true" } else { "false" }]).is_some_and(|t| t.trim() == "ok")
}
/// They are on again, once ours is off.
fn copies_back() {
    let Ok(all) = std::fs::read_to_string(copies()) else { return };
    // Without the shell this has to wait for the next time. One that somebody has removed does not come back.
    if all.lines().filter(|i| manifest(i).is_some()).all(|i| turn(i, true)) {
        let _ = std::fs::remove_file(copies());
    }
}
/// The notifications, the shortcuts for the clipboard and the menu, and changes of the volume come to us, as far as somebody
/// wants that.
pub fn take(notes: bool, clips: bool, menu: bool, levels: bool, post: &Post) {
    if !run::exists("omarchy-shell") {
        return;
    }
    let before = settings();
    if ![NOTES, CLIPS, MENU, LEVELS].iter().any(|p| p.on(&before)) {
        let _ = std::fs::create_dir_all(crate::config::state_dir());
        let _ = std::fs::copy(home(".config/omarchy/shell.json"), crate::config::state_dir().join("shell.json.before"));
    }
    let others = if levels { copies_of(&before, manifest) } else { vec![] };
    if !others.is_empty() {
        // Before our files, because the path to theirs is in there.
        let _ = std::fs::create_dir_all(crate::config::state_dir());
        if let Err(e) = std::fs::write(copies(), others.join("\n")) {
            eprintln!("hyprisle: {}: {e}", copies().display());
        }
    }
    // All files first: the shell reads everything again when it finds something new.
    let ready = |p: &Plugin, wanted: bool| match wanted.then(|| p.install()) {
        Some(Err(e)) => {
            eprintln!("hyprisle: {}: {e}", p.dir().display());
            None
        }
        r => r.and_then(Result::ok),
    };
    let (first, second, third, fourth) = (ready(&NOTES, notes), ready(&CLIPS, clips), ready(&MENU, menu), ready(&LEVELS, levels));
    if let Some(new) = first {
        let theirs = new || !NOTES.on(&before);
        if NOTES.take(new) && theirs {
            // Omarchy writes its cards down when it lets go.
            std::thread::sleep(Duration::from_millis(300));
            super::notes::cards(post);
        }
    }
    if let Some(new) = second {
        let ours = CLIPS.take(new);
        let _ = post.send(Msg::Clips(super::clips::Told::Ours(ours)));
    }
    if let Some(new) = third {
        let ours = MENU.take(new);
        let _ = post.send(Msg::Menu(super::menu::Told::Ours(ours)));
    }
    if let Some(new) = fourth {
        // They have the same address in the shell, so theirs lets go of it first.
        for i in &others {
            turn(i, false);
        }
        let ours = LEVELS.take(new);
        if !ours {
            copies_back();
        }
        let _ = post.send(Msg::LevelsOurs(ours));
    }
}
/// What is ours or Omarchy's, by the names of the settings: one after the other, because each takes a moment.
pub fn share(post: Post) -> Sender<(&'static str, bool, i32)> {
    let (tx, rx) = channel::<(&'static str, bool, i32)>();
    super::thread("share", move || {
        for (what, ours, high) in rx {
            let drop = |p: &Plugin| {
                if p.on(&settings()) {
                    p.switch(false);
                }
            };
            match (what, ours) {
                ("replace_bar", true) => hide_bar(high),
                ("replace_bar", false) => show_bar(),
                ("replace_dock", true) => super::dock::hide(),
                ("replace_dock", false) => {
                    super::dock::show();
                    super::dock::shown();
                }
                ("switcher", true) => super::alttab::take(&post),
                ("switcher", false) => {
                    super::alttab::give_back();
                    let _ = post.send(Msg::AltTab(super::alttab::Who::Omarchy));
                }
                (_, true) => take(what == "notifications", what == "clipboard", what == "menu", what == "levels", &post),
                ("notifications", false) => {
                    super::notes::leave_cards();
                    drop(&NOTES);
                }
                ("clipboard", false) => {
                    drop(&CLIPS);
                    let _ = post.send(Msg::Clips(super::clips::Told::Ours(false)));
                }
                ("menu", false) => {
                    drop(&MENU);
                    let _ = post.send(Msg::Menu(super::menu::Told::Ours(false)));
                }
                ("levels", false) => {
                    drop(&LEVELS);
                    copies_back();
                    let _ = post.send(Msg::LevelsOurs(false));
                }
                _ => {}
            }
        }
    });
    tx
}
/// Omarchy does all of it itself again. Without its shell there is nothing to do: should Hyprisle not come back, the plugins
/// notice that by themselves.
pub fn give_back() {
    let now = settings();
    for p in [MENU, CLIPS, LEVELS].iter().filter(|p| p.on(&now)) {
        p.switch(false);
    }
    copies_back();
    if NOTES.on(&now) {
        super::notes::leave_cards();
        NOTES.switch(false);
    }
}

const FROM: &str = "# >>> hyprisle: the height of its strip, only while it runs";
const TO: &str = "# <<< hyprisle";
/// Omarchy keeps its notifications and panels as far from the edge as its bar is high, also while that is hidden.
fn make_room(high: Option<i32>) {
    let file = home(".config/omarchy/shell.toml");
    let there = file.exists();
    let Ok(old) = (if there { std::fs::read_to_string(&file) } else { Ok(String::new()) }) else { return };
    let new = with_room(&old, high);
    if new == old {
        return;
    }
    if high.is_some() && there {
        let _ = std::fs::write(crate::config::state_dir().join("shell.toml.before"), &old);
    }
    let done = if new.is_empty() { std::fs::remove_file(&file) } else { std::fs::write(&file, new) };
    if let Err(e) = done {
        eprintln!("hyprisle: {}: {e}", file.display());
    }
}
/// The file with our lines in it, or without them.
fn with_room(old: &str, high: Option<i32>) -> String {
    let mut lines: Vec<&str> = vec![];
    let mut ours = false;
    // Only a part that is complete is ours to take out.
    let whole = old.find(FROM).is_some_and(|i| old[i..].contains(TO));
    for l in old.split_inclusive('\n') {
        match l.trim() {
            FROM if whole => ours = true,
            TO if ours => ours = false,
            _ if !ours => lines.push(l),
            _ => {}
        }
    }
    let Some(high) = high else { return lines.concat() };
    let own = |l: &&str| l.trim_start().split('=').next().is_some_and(|k| k.trim() == "size-horizontal");
    if lines.iter().any(own) {
        // Somebody has decided this already.
        return lines.concat();
    }
    // It grows with the size of the text, which is 12 as a rule.
    let text = lines.iter().find_map(|l| l.trim().strip_prefix("base-size")?.trim().strip_prefix('=')?.trim().parse::<i32>().ok()).filter(|n| *n > 0).unwrap_or(12);
    let line = format!("size-horizontal = {}\n", (high * 12 + text / 2) / text);
    if lines.last().is_some_and(|l| !l.ends_with('\n')) {
        // A last line without an end would run into ours, and could not be told apart later.
        return lines.concat();
    }
    match lines.iter().position(|l| l.trim() == "[bar]") {
        Some(i) => lines[..=i].concat() + &format!("{FROM}\n{line}{TO}\n") + &lines[i + 1..].concat(),
        None => lines.concat() + &format!("{FROM}\n[bar]\n{line}{TO}\n"),
    }
}
/// The widget of a kind that is on the bar: somebody may use a copy of the one that comes with Omarchy.
pub fn widget(kind: &str) -> String {
    let v = settings();
    let found = widgets(&v).into_iter().map(id).find(|i| i.split_once('.').is_some_and(|x| x.1 == kind));
    found.map_or_else(|| format!("omarchy.{kind}"), String::from)
}

pub fn switches(update: bool) -> Switches {
    let quiet = run::ask(&["omarchy-shell", "-q", "notifications", "isDnd"]).is_some_and(|t| ["on", "true"].contains(&t.trim()));
    let night = run::ask(&["omarchy-toggle-nightlight", "--status"]).and_then(|t| serde_json::from_str::<Value>(&t).ok()).is_some_and(|v| v["enabled"] == true);
    let reminders = run::ask(&["omarchy-reminder", "show", "--json"]).and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["count"].as_u64()).unwrap_or(0);
    let sudo = run::ask(&["omarchy-sudo-passwordless", "--active"]).is_some();
    let login = run::ask(&["omarchy-setup-security-passwordless-login", "--active"]).is_some();
    Switches { reminders, sudo, login, quiet, night, awake: home(".local/state/omarchy/indicators/stay-awake").exists(), update, camera: camera() }
}
/// Does a program of ours look through a camera?
fn camera() -> bool {
    let of = |p: PathBuf| std::fs::read_dir(p.join("fd")).into_iter().flatten().flatten().any(|f| std::fs::read_link(f.path()).is_ok_and(|l| l.to_string_lossy().starts_with("/dev/video")));
    let calm = |p: &PathBuf| std::fs::read_to_string(p.join("comm")).is_ok_and(|c| ["wireplumber", "pipewire"].contains(&c.trim()));
    let number = |e: &std::fs::DirEntry| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit());
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter(number).map(|e| e.path()).any(|p| !calm(&p) && of(p))
}
/// Look at the switches: now and then, when somebody asks, and when a camera is opened.
pub fn watch(post: Post) -> std::sync::mpsc::Sender<()> {
    let (tx, rx) = std::sync::mpsc::channel();
    let wake = tx.clone();
    thread("cameras", move || {
        use inotify::{Inotify, WatchMask};
        let Ok(mut i) = Inotify::init() else { return };
        let mut any = false;
        for e in std::fs::read_dir("/dev").into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("video")) {
            any |= i.watches().add(e.path(), WatchMask::OPEN | WatchMask::CLOSE).is_ok();
        }
        let _ = i.watches().add(home(".local/state/omarchy/indicators"), WatchMask::CREATE | WatchMask::DELETE).map(|_| any = true);
        let mut buffer = [0u8; 4096];
        while any && i.read_events_blocking(&mut buffer).is_ok() {
            std::thread::sleep(Duration::from_millis(400));
            if wake.send(()).is_err() {
                return;
            }
        }
    });
    let told = post.clone();
    thread("bar", move || {
        use inotify::{Inotify, WatchMask};
        let Ok(mut i) = Inotify::init() else { return };
        // The size of the text is in there too, and the bar grows with it.
        if i.watches().add(home(".config/omarchy"), WatchMask::MOVED_TO | WatchMask::CLOSE_WRITE).is_err() {
            return;
        }
        let mut buffer = [0u8; 4096];
        while let Ok(events) = i.read_events_blocking(&mut buffer) {
            let names: Vec<_> = events.filter_map(|e| e.name.map(|n| n.to_os_string())).collect();
            if names.iter().any(|n| n == "shell.toml") {
                keep_hidden();
            }
            // Somebody has put something on the bar, or taken it away.
            if names.iter().any(|n| n == "shell.json") && (told.send(Msg::Bar(bar())).is_err() || told.send(Msg::Cities(cities())).is_err()) {
                return;
            }
        }
    });
    thread("omarchy", move || {
        let mut update = (std::time::Instant::now(), run::ask(&["omarchy-update-available"]).is_some());
        let mut last = None;
        loop {
            if update.0.elapsed() > Duration::from_secs(6 * 3600) {
                update = (std::time::Instant::now(), run::ask(&["omarchy-update-available"]).is_some());
            }
            let now = switches(update.1);
            if last.as_ref() != Some(&now) {
                last = Some(now.clone());
                if post.send(Msg::Switches(now)).is_err() {
                    return;
                }
            }
            let _ = rx.recv_timeout(Duration::from_secs(5 * 60));
            while rx.try_recv().is_ok() {}
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn what_has_no_pill_keeps_its_panel() {
        let v = json!({"bar": {"layout": {"left": ["omarchy.menu"], "right": [{"id": "me.audio"}, {"id": "some.assistant"}, {"id": "omarchy.agents"}, {"id": "x.my-thing"}, {}]}}});
        let e = extras_of(&v, |i| ((i == "some.assistant").then(|| "Helper".into()), (i == "x.my-thing").then_some(Sign::Star), None));
        assert_eq!(e.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["Helper", "Agents", "My thing"]);
        assert_eq!(e.iter().map(|e| e.sign).collect::<Vec<_>>(), [Sign::Sparkles, Sign::Agents, Sign::Star]);
        assert_eq!(kinds_of(&v), ["menu", "audio", "assistant", "agents", "my-thing"]);
        assert!(extras_of(&json!(null), |_| (None, None, None)).is_empty() && kinds_of(&json!(null)).is_empty());
    }
    #[test]
    fn the_sign_of_a_widget_is_read_from_its_button() {
        let one = "Panel {\n  Text { text: \"\u{F0415}\" }\n  BarIconButton {\n    id: button\n    text: \"\u{F04CE}\"\n  }\n}";
        assert_eq!(written(one).map(Sign::of), Some(Sign::Star));
        for none in ["", "BarIconButton {\n text: root.icon\n}", "BarIconButton {\n text: \"on\"\n}", "BarIconButton {\n text: \"\"\n}"] {
            assert_eq!(written(none), None, "{none}");
        }
    }
    #[test]
    fn the_settings_of_omarchy_come_back_as_they_were() {
        for old in ["", "[font]\nbase-size = 12\n", "[bar]\ntext = \"#fff\"\n\n[font]\nbase-size = 15\n"] {
            let new = with_room(old, Some(51));
            let v: toml::Table = toml::from_str(&new).unwrap();
            let want = if old.contains("15") { 41 } else { 51 };
            assert_eq!(v["bar"]["size-horizontal"].as_integer(), Some(want), "{new}");
            assert_eq!(with_room(&new, Some(51)), new, "only once");
            assert_eq!(with_room(&new, None), old);
        }
        for own in ["[bar]\nsize-horizontal = 30\n", "[font]\nbase-size = 12", &format!("{FROM}\n[font]\n")] {
            assert!(with_room(own, None) == own && !with_room(own, Some(51)).contains(" = 51\n[font]"));
        }
        assert_eq!(with_room("[bar]\nsize-horizontal = 30\n", Some(51)), "[bar]\nsize-horizontal = 30\n");
    }
    #[test]
    fn a_hidden_bar_that_is_back_on_the_screen_is_found() {
        let screens = json!([
            {"name": "eDP-2", "x": 0, "y": 0, "width": 2880, "height": 1800, "scale": 2.0, "transform": 0},
            {"name": "DP-1", "x": 0, "y": -1920, "width": 1920, "height": 1080, "scale": 1.0, "transform": 1},
        ]);
        let seen = |screen: &str, name: &str, x: i32, y: i32, w: i32, h: i32| {
            let layer = json!({"x": x, "y": y, "w": w, "h": h, "namespace": name});
            in_sight(&json!({screen: {"levels": {"0": [], "2": [layer]}}}), &screens)
        };
        assert!(seen("eDP-2", BAR, 0, 0, 1440, 35), "below the room of our strip, on top of us");
        assert!(!seen("eDP-2", BAR, 0, -35, 1440, 35), "hidden, although another screen is above");
        assert!(!seen("eDP-2", "hyprisle", 0, 0, 1440, 860), "that is us");
        assert!(!seen("eDP-2", BAR, 0, 900, 1440, 35) && !seen("eDP-2", BAR, -35, 0, 35, 900) && !seen("eDP-2", BAR, 1440, 0, 35, 900), "at the other edges");
        assert!(seen("DP-1", BAR, 0, -35, 1080, 35) && !seen("DP-1", BAR, 1080, -1920, 35, 1920), "a screen that is turned");
        assert!(!in_sight(&json!(null), &json!(null)));
    }
    #[test]
    fn a_new_version_of_a_plugin_has_a_new_name() {
        for (p, kind) in [(NOTES, "service"), (CLIPS, "overlay"), (MENU, "menu"), (LEVELS, "panel")] {
            let (version, [code, about]) = p.files();
            let v: Value = serde_json::from_str(&about.1).unwrap();
            assert!(v["id"] == p.id && v["entryPoints"][kind] == code.0.as_str() && code.0 == format!("v-{version}/{}", p.file));
            assert!(code.1.contains(&format!("\"{version}\"")) && !code.1.contains("@VERSION@"));
        }
    }
    #[test]
    fn a_display_of_somebodys_own_is_found() {
        let of = |id: &str| match id {
            "me.osd" => Some(json!({"omarchy": {"clonedFrom": "omarchy.osd"}})),
            "me.idle" => Some(json!({"omarchy": {"clonedFrom": "omarchy.idle"}})),
            "hyprisle.osd" => Some(json!({"omarchy": {"clonedFrom": "omarchy.osd"}})),
            _ => None,
        };
        let v = json!({"plugins": [{"id": "me.idle"}, {"id": "hyprisle.osd"}, {"id": "gone"}, {"id": "me.osd"}, {"id": "../osd"}]});
        assert_eq!(copies_of(&v, of), ["me.osd"]);
        assert!(copies_of(&json!(null), of).is_empty());
    }
    #[test]
    fn zones() {
        assert_eq!((ahead("+0530"), ahead("-0800"), ahead("")), (Some(330), Some(-480), None));
    }
}
