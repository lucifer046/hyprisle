//! Workspaces, windows and the language of the keyboard, from Hyprland. It says when something changes.
use super::{thread, Msg, Post};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub address: String,
    pub class: String,
    pub title: String,
    pub workspace: i64,
    /// 0 is the one in use, 1 the one before.
    pub recent: i64,
    pub pid: i64,
    /// It waits in the dock of Omarchy.
    pub minimized: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Desk {
    pub windows: Vec<Window>,
    pub workspace: i64,
    pub active: String,
    /// Two letters, if there is more than one language to choose from.
    pub keyboard: Option<String>,
    /// Somebody records or shares the screen.
    pub cast: bool,
    /// The window in use covers all of the screen.
    pub full: bool,
    /// What is on the screen of the strip: how much of it a window takes, and how many there are.
    pub cover: Cover,
    pub here: usize,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cover {
    #[default]
    None,
    /// A window has all the room that is left beside bars.
    Filled,
    /// Or all of the screen.
    Full,
}

/// The screen the strip is on, by the name it has in Hyprland.
static SCREEN: Mutex<String> = Mutex::new(String::new());
pub fn on_screen(name: &str) {
    *SCREEN.lock().unwrap_or_else(|e| e.into_inner()) = name.into();
}
fn around_us(clients: &Value, monitors: &Value, screen: &str) -> (Cover, usize) {
    let all = || monitors.as_array().into_iter().flatten();
    // Until it is known, it is the one that is worked on: there the strip appears.
    let Some(m) = all().find(|m| m["name"] == screen).or_else(|| all().find(|m| m["focused"] == true)) else { return Default::default() };
    let on = |c: &&Value| {
        let w = &c["workspace"]["id"];
        c["mapped"] != false && c["hidden"] != true && w.is_i64() && (*w == m["activeWorkspace"]["id"] || *w == m["specialWorkspace"]["id"])
    };
    clients.as_array().into_iter().flatten().filter(on).fold(Default::default(), |(cover, n), c| {
        let takes = match c["fullscreen"].as_i64().unwrap_or(0) {
            f if f & 2 != 0 => Cover::Full,
            f if f & 1 != 0 => Cover::Filled,
            _ => Cover::None,
        };
        (cover.max(takes), n + 1)
    })
}

fn folder() -> Option<PathBuf> {
    let run = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("hypr");
    Some(run.join(std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?))
}
pub fn ask(what: &str) -> Option<String> {
    let mut s = UnixStream::connect(folder()?.join(".socket.sock")).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    s.write_all(what.as_bytes()).ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    Some(out)
}
/// Have Hyprland do something. Since its settings are written in Lua, so are its commands; `old` is how it was before.
pub fn send(new: String, old: String) {
    thread("hyprland", move || {
        if ask(&format!("dispatch {new}")).is_none_or(|r| r.trim() != "ok") {
            ask(&format!("dispatch {old}"));
        }
    });
}
/// To a window. One that was minimized comes to the workspace in front first, as when the dock brings it back.
pub fn focus(address: String, minimized: bool) {
    let window = format!("window = \"address:{address}\"");
    let mut code = String::new();
    if minimized {
        code += &format!(
            r#"
local on = hl.get_active_workspace()
if on and on.id >= 1 then
  hl.dispatch(hl.dsp.window.set_prop({{ prop = "no_anim", value = "1", {window} }}))
  hl.dispatch(hl.dsp.window.move({{ workspace = tostring(on.id), {window} }}))
  hl.timer(function() hl.dispatch(hl.dsp.window.set_prop({{ prop = "no_anim", value = "unset", {window} }})) end, {{ timeout = 400, type = "oneshot" }})
end"#
        );
    }
    code += &format!(
        r#"
hl.dispatch(hl.dsp.focus({{ {window} }}))
local w = hl.get_window("address:{address}")
if w and w.floating then hl.dispatch(hl.dsp.window.alter_zorder({{ mode = "top", window = w }})) end"#
    );
    thread("focus", move || {
        if ask(&format!("eval {code}")).is_none_or(|r| r.trim() != "ok") {
            ask(&format!("dispatch focuswindow address:{address}"));
        }
    });
}
/// When we last looked at a window ourselves.
static PEEK: Mutex<Option<Instant>> = Mutex::new(None);
pub fn peeks() {
    *PEEK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
}
/// To Hyprland our pictures of windows are a recording like any other. It ends some time after the last one.
fn only_us(more: &str) -> bool {
    more.split(',').nth(1) == Some("window") && PEEK.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < Duration::from_secs(2))
}
/// How far Hyprland keeps windows from the edge of the screen, and from what is reserved there.
pub fn gap() -> Option<i32> {
    gap_of(&serde_json::from_str(&ask("j/getoption general:gaps_out")?).ok()?)
}
/// Whether it blurs anything at all.
pub fn blurs() -> bool {
    ask("j/getoption decoration:blur:enabled").and_then(|t| serde_json::from_str(&t).ok()).is_some_and(|v| blurs_of(&v))
}
fn blurs_of(v: &Value) -> bool {
    v["bool"] == true || v["int"] == 1
}
fn gap_of(v: &Value) -> Option<i32> {
    // Top, right, bottom, left. The one at the bottom is what the top is compared with.
    let all: Vec<i32> = v["css"].as_str()?.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    all.get(2).or(all.first()).map(|n| (*n).clamp(2, 24))
}
/// All keyboards that have the same languages go to the next one.
pub fn next_language() {
    thread("language", || {
        let all = ask("j/devices").and_then(|t| serde_json::from_str::<Value>(&t).ok()).unwrap_or_default();
        for k in all["keyboards"].as_array().into_iter().flatten().filter(|k| typed(k)) {
            if let Some(name) = k["name"].as_str() {
                ask(&format!("switchxkblayout {name} next"));
            }
        }
    });
}
/// A keyboard somebody types on, and not a power button.
fn typed(k: &Value) -> bool {
    let name = k["name"].as_str().unwrap_or("");
    let not = ["hl-virtual-keyboard", "power-button", "sleep-button", "lid-switch", "video-bus"];
    !not.iter().any(|n| name.starts_with(n)) && !name.contains("-wmi-hotkeys") && !name.contains("-wireless-radio-control")
}
/// `English (US)` → `EN`, and the short name of the layout where that is all there is.
fn language(devices: &Value) -> Option<String> {
    let all: Vec<_> = devices["keyboards"].as_array()?.iter().filter(|k| typed(k)).collect();
    let k = all.iter().find(|k| k["main"] == true).or(all.first())?;
    let layouts: Vec<_> = k["layout"].as_str()?.split(',').collect();
    if layouts.len() < 2 {
        return None;
    }
    let at = k["active_layout_index"].as_u64().map(|i| i as usize);
    let short = at.and_then(|i| layouts.get(i).copied()).or_else(|| k["active_keymap"].as_str()?.get(..2))?;
    Some(short.trim().to_uppercase())
}
fn windows(clients: &Value) -> Vec<Window> {
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    let mut all: Vec<Window> = clients
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["mapped"] != false)
        .map(|c| {
            let class = Some(text(&c["class"])).filter(|c| !c.is_empty()).unwrap_or_else(|| text(&c["initialClass"]));
            Window {
                address: text(&c["address"]),
                class,
                title: text(&c["title"]),
                workspace: c["workspace"]["id"].as_i64().unwrap_or(0),
                recent: c["focusHistoryID"].as_i64().unwrap_or(99),
                pid: c["pid"].as_i64().unwrap_or(0),
                minimized: c["workspace"]["name"] == "special:minimized",
            }
        })
        .collect();
    all.retain(|w| !w.class.is_empty());
    all.sort_by(|a, b| a.workspace.cmp(&b.workspace).then(a.address.cmp(&b.address)));
    all
}
fn look(cast: bool, last: &Desk) -> Option<Desk> {
    let get = |what: &str| ask(what).and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let clients = get("j/clients")?;
    let (cover, here) = around_us(&clients, &get("j/monitors").unwrap_or_default(), &SCREEN.lock().unwrap_or_else(|e| e.into_inner()));
    let windows = windows(&clients);
    let active = get("j/activewindow").unwrap_or_default();
    // 1 is only as large as the bar allows.
    let covers = active["fullscreen"].as_i64().map(|f| f & 2 != 0);
    let on = get("j/activeworkspace")?;
    let workspace = on["id"].as_i64()?;
    // While the keys are ours no window is in use, but it still covers the screen.
    let full = covers.unwrap_or(last.full && last.workspace == workspace && on["hasfullscreen"] == true);
    let active = active["address"].as_str().unwrap_or("").to_string();
    Some(Desk { windows, workspace, active, keyboard: get("j/devices").and_then(|d| language(&d)), cast, full, cover, here })
}

pub fn watch(post: Post) {
    thread("windows", move || loop {
        follow(&post);
        std::thread::sleep(Duration::from_secs(2));
    });
}
fn follow(post: &Post) -> Option<()> {
    let s = UnixStream::connect(folder()?.join(".socket2.sock")).ok()?;
    let mut lines = BufReader::new(s);
    let mut last = Desk::default();
    let mut cast = false;
    loop {
        if let Some(new) = look(cast, &last).filter(|n| *n != last) {
            last = new.clone();
            post.send(Msg::Desk(new)).ok()?;
        }
        // On to the next thing that concerns us, and then what comes right behind it.
        lines.get_ref().set_read_timeout(None).ok()?;
        let mut ours = false;
        loop {
            let mut line = String::new();
            match lines.read_line(&mut line) {
                Ok(0) => return None,
                Ok(_) => {
                    let (what, more) = line.trim_end().split_once(">>").unwrap_or((&line, ""));
                    if what == "screencast" && only_us(more) {
                        continue;
                    }
                    if what == "configreloaded" {
                        post.send(Msg::Reloaded).ok()?;
                    }
                    if what == "openlayer" && more == super::omarchy::BAR {
                        // The shell of Omarchy has started, maybe not for the first time.
                        super::omarchy::keep_hidden();
                    }
                    if what == "screencast" {
                        cast = more.starts_with('1');
                    }
                    if what == "urgent" {
                        post.send(Msg::Urgent(format!("0x{more}"))).ok()?;
                    }
                    if ["workspace", "openwindow", "closewindow", "movewindow", "activewindowv2", "windowtitle", "activelayout", "configreloaded", "screencast", "focusedmon", "fullscreen"]
                        .contains(&what)
                        && !ours
                    {
                        ours = true;
                        lines.get_ref().set_read_timeout(Some(Duration::from_millis(25))).ok()?;
                    }
                }
                Err(_) if ours => break,
                Err(_) => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn it_knows_what_is_on_its_screen() {
        let screens = json!([
            {"name": "eDP-1", "focused": false, "activeWorkspace": {"id": 1}, "specialWorkspace": {"id": 0}},
            {"name": "DP-1", "focused": true, "activeWorkspace": {"id": 4}, "specialWorkspace": {"id": -98}},
        ]);
        let window = |workspace: i64, fullscreen: i64| json!({"mapped": true, "hidden": false, "workspace": {"id": workspace}, "fullscreen": fullscreen});
        let of = |all: Vec<Value>, screen| around_us(&json!(all), &screens, screen);
        assert_eq!(of(vec![window(1, 0), window(1, 1), window(4, 2)], "eDP-1"), (Cover::Filled, 2));
        assert_eq!(of(vec![window(1, 0), window(1, 1), window(4, 2)], ""), (Cover::Full, 1), "where somebody works, until it is known");
        assert_eq!(of(vec![window(2, 2), window(-98, 0)], "DP-1"), (Cover::None, 1), "another workspace does not count");
        assert_eq!(of(vec![window(4, 3)], "DP-1").0, Cover::Full);
        assert_eq!(around_us(&json!([window(1, 1)]), &Value::Null, "eDP-1"), Default::default());
    }
    #[test]
    fn windows_come_in_an_order_that_stays() {
        let v = json!([
            {"address": "0x2", "class": "foot", "title": "t", "workspace": {"id": 2}, "focusHistoryID": 0, "mapped": true},
            {"address": "0x1", "class": "", "initialClass": "Code", "title": "", "workspace": {"id": 1}, "focusHistoryID": 1, "mapped": true},
            {"address": "0x3", "class": "gone", "workspace": {"id": 1}, "mapped": false},
        ]);
        let w = windows(&v);
        assert_eq!(w.iter().map(|w| w.class.as_str()).collect::<Vec<_>>(), ["Code", "foot"]);
        assert!(windows(&json!(null)).is_empty());
    }
    #[test]
    fn the_space_around_windows() {
        let css = |s: &str| gap_of(&serde_json::json!({ "css": s }));
        assert_eq!(css("5 6 7 8"), Some(7));
        assert_eq!(css("0 0 0 0"), Some(2), "never quite at the edge");
        assert_eq!(gap_of(&serde_json::json!({"int": 5})), None);
    }
    #[test]
    fn blur_is_on_only_if_hyprland_says_so() {
        assert!(blurs_of(&json!({"bool": true})) && blurs_of(&json!({"int": 1})), "as it is now, and as it was before");
        assert!(!blurs_of(&json!({"bool": false})) && !blurs_of(&json!({"int": 0})) && !blurs_of(&json!(null)));
    }
    #[test]
    fn our_own_pictures_are_no_recording() {
        assert!(!only_us("1,window"));
        peeks();
        assert!(only_us("1,window") && !only_us("1,monitor"), "that is somebody else");
    }
    #[test]
    fn a_language_is_shown_only_if_there_is_a_choice() {
        let k =
            |layout: &str| json!({"keyboards": [{"name": "power-button", "layout": "us,dk"}, {"name": "kbd", "layout": layout, "active_layout_index": 1, "active_keymap": "Danish", "main": true}]});
        assert_eq!(language(&k("us,dk")), Some("DK".into()));
        assert_eq!(language(&k("us")), None);
    }
}
