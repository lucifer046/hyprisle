//! Notifications. The shell of Omarchy receives them, as it cannot let go of that; a small plugin of ours in it (`plugin/`)
//! hands them on over a socket, one line of JSON each, and does what we answer.
use super::{apps, thread, Msg, Post};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use skia_safe::Image;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What a button on it does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Deed {
    /// Put the code that is in it on the clipboard.
    Copy(String),
    /// A command that came with it.
    Run(Vec<String>),
    /// Tell the sender which of its own buttons it was.
    Reply(String),
    /// Use less power.
    SavePower,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Button {
    pub label: String,
    pub deed: Deed,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    /// Ours. It stays the same when the sender changes what it says.
    pub key: u64,
    /// The sender's, as long as it listens.
    #[serde(skip)]
    pub live: Option<u32>,
    pub app: String,
    /// What to show as its name.
    pub name: String,
    pub icon: String,
    /// The site a browser speaks for.
    pub site: String,
    pub title: String,
    pub body: String,
    pub glyph: Option<char>,
    /// 0 is low, 2 is critical.
    pub urgency: u8,
    pub sticky: bool,
    pub transient: bool,
    /// How long the sender wants it to stay, in milliseconds.
    pub wish: u64,
    /// The command for a click.
    pub exec: Vec<String>,
    pub buttons: Vec<Button>,
    /// The sender does something of its own when it is clicked.
    pub opens: bool,
    pub pid: i64,
    pub link: String,
    pub code: String,
    /// When it came, in UTC.
    pub at: i64,
    pub seen: bool,
    /// It is on the strip.
    pub up: bool,
}
impl Note {
    /// It waits until somebody has seen it.
    pub fn stays(&self) -> bool {
        self.sticky || self.urgency == 2
    }
    pub fn time(&self) -> Duration {
        let usual = if self.urgency == 0 { 5000 } else { 8000 };
        Duration::from_millis(self.wish.clamp(usual, 30_000))
    }
    /// It is shown although it should be quiet: something from Omarchy itself, a warning from a script, or a code that
    /// somebody has just asked for. Others also say of themselves that they are critical, to be seen.
    pub fn through(&self) -> bool {
        self.app == OMARCHY || self.app == SCRIPT && self.urgency == 2 || !self.code.is_empty()
    }
    /// Omarchy's word that the battery is low. It is sent like any other.
    pub fn low_battery(&self) -> bool {
        self.app == OMARCHY && self.icon == "battery-caution"
    }
    pub fn warns(&self) -> bool {
        self.urgency == 2 || self.low_battery()
    }
    /// Its picture is a screenshot or a recording that Omarchy has just saved, and not the face of somebody.
    pub fn pictured(&self) -> bool {
        self.app == OMARCHY && self.buttons.iter().any(|b| matches!(b.deed, Deed::Run(_)))
    }
    /// Nobody looks back at it.
    pub fn passing(&self) -> bool {
        self.transient || self.app == OMARCHY || self.app == SCRIPT
    }
    /// The sender can still do something when it is clicked in the list.
    pub fn listens(&self) -> bool {
        self.live.is_some() && !self.passing() && (self.opens || self.buttons.iter().any(|b| matches!(b.deed, Deed::Reply(_))))
    }
    pub fn says(&self, o: &Note) -> bool {
        self.app == o.app && self.title == o.title && self.body == o.body && self.exec == o.exec
    }
    pub fn like(&self, o: &Note) -> bool {
        let words = |n: &Note| (n.app.clone(), n.site.clone(), n.title.clone(), n.body.clone(), n.exec.clone(), n.buttons.clone());
        words(self) == words(o)
    }
}
/// What senders without a name of their own are called.
const OMARCHY: &str = "omarchy-action";
const SCRIPT: &str = "notify-send";

/// Who it is from: the picture that came with it, and the icon of the program.
#[derive(Clone, Default)]
pub struct Face {
    pub picture: Option<Image>,
    pub icon: Option<Image>,
}

/// What the plugin says.
pub enum Told {
    Hello,
    New(Box<Note>, Face),
    /// The face of one that was kept from last time.
    Face(u64, Face),
    /// The sender has taken it back.
    Closed(u32),
    Quiet(bool),
    /// A shortcut or another program wants something.
    Run(Order),
    Gone,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Act,
    Open,
    Press(usize),
    Dismiss,
    DismissAll,
    DismissLike(String),
    Keyboard,
    List,
}

/// What we say to the plugin.
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    /// So many are on the strip.
    Count(usize),
    Invoke(u32, String),
    /// `true`: somebody has seen it.
    Close(u32, bool),
    /// It is only in the list now.
    Keep(u32),
    Exec(Vec<String>),
    Open(String),
}
impl Say {
    fn line(&self) -> String {
        let v = match self {
            Say::Count(n) => json!({"count": n}),
            Say::Invoke(id, action) => json!({"id": id, "invoke": action}),
            Say::Close(id, seen) => json!({"id": id, "close": if *seen { "dismissed" } else { "expired" }}),
            Say::Keep(id) => json!({"id": id, "keep": true}),
            Say::Exec(argv) => json!({"exec": argv}),
            Say::Open(url) => json!({"open": url}),
        };
        format!("{v}\n")
    }
}

/// The way to the plugin.
#[derive(Clone, Default)]
pub struct Line(Arc<Mutex<Option<UnixStream>>>);
impl Line {
    pub fn say(&self, what: Say) -> bool {
        let Ok(mut to) = self.0.lock() else { return false };
        let ok = to.as_mut().is_some_and(|s| s.write_all(what.line().as_bytes()).is_ok());
        if !ok {
            *to = None;
        }
        ok
    }
    fn set(&self, to: Option<UnixStream>) {
        if let Ok(mut l) = self.0.lock() {
            *l = to;
        }
    }
}

fn runtime() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}
/// Where the plugin leaves pictures that came as pixels.
fn pictures() -> PathBuf {
    runtime().join("hyprisle-notes")
}

/// `kept`: those from last time, whose icons are looked up first.
pub fn watch(kept: Vec<Note>, post: Post) -> Line {
    let line = Line::default();
    let to = line.clone();
    thread("notifications", move || {
        let mut book = apps::Book::default();
        for n in kept {
            let icon = icon(&n, &n.icon, &mut book);
            if icon.is_some() && post.send(Msg::Note(Told::Face(n.key, Face { picture: None, icon }))).is_err() {
                return;
            }
        }
        let place = runtime().join("hyprisle-notes.sock");
        let _ = std::fs::remove_file(&place);
        let _ = std::fs::remove_dir_all(pictures());
        let private = std::fs::create_dir_all(pictures()).and_then(|_| std::fs::set_permissions(pictures(), std::fs::Permissions::from_mode(0o700)));
        let listener = private.and_then(|_| UnixListener::bind(&place));
        let listener = match listener {
            Ok(l) => l,
            Err(e) => return eprintln!("hyprisle: no notifications: {}: {e}", place.display()),
        };
        for s in listener.incoming().flatten() {
            // Never let a shell that hangs hold up what is on the screen.
            let _ = s.set_write_timeout(Some(Duration::from_millis(200)));
            to.set(s.try_clone().ok());
            let gone = hear(s, &mut book, &post);
            to.set(None);
            if gone.is_none() || post.send(Msg::Note(Told::Gone)).is_err() {
                return;
            }
        }
    });
    line
}
/// Until the other end hangs up. `None`: nobody is left to tell.
fn hear(s: UnixStream, book: &mut apps::Book, post: &Post) -> Option<()> {
    let mut lines = BufReader::new(s);
    loop {
        let mut line = vec![];
        match (&mut lines).take(512 << 10).read_until(b'\n', &mut line) {
            Ok(n) if n > 0 && line.ends_with(b"\n") => {}
            _ => return Some(()),
        }
        let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
        for told in understand(&v, book) {
            post.send(Msg::Note(told)).ok()?;
        }
    }
}
fn understand(v: &Value, book: &mut apps::Book) -> Vec<Told> {
    let mut all = vec![];
    if v["hello"].is_number() {
        all.push(Told::Hello);
    }
    if let Some(on) = v["quiet"].as_bool() {
        all.push(Told::Quiet(on));
    }
    if let Some(id) = v["closed"].as_u64() {
        all.push(Told::Closed(id as u32));
    }
    if v["note"].is_object() {
        let (mut n, icon_name) = read(&v["note"]);
        let picture = local(text(&v["note"]["picture"])).and_then(|p| {
            let i = if n.pictured() { apps::view(&p) } else { apps::picture(&p) };
            if p.starts_with(pictures()) {
                let _ = std::fs::remove_file(&p);
            }
            i
        });
        n.name = name(&n, book);
        let icon = icon(&n, &icon_name, book);
        n.icon = icon_name;
        all.push(Told::New(Box::new(n), Face { picture, icon }));
    }
    let order = match v["run"].as_str() {
        Some("act") => Some(Order::Act),
        Some("open") => Some(Order::Open),
        Some("press") => v["n"].as_u64().filter(|n| *n > 0).map(|n| Order::Press(n as usize - 1)),
        Some("dismiss") => Some(Order::Dismiss),
        Some("dismissAll") => Some(Order::DismissAll),
        Some("dismissLike") => Some(Order::DismissLike(text(&v["text"]).into())),
        Some("keyboard") => Some(Order::Keyboard),
        Some("list") => Some(Order::List),
        _ => None,
    };
    all.extend(order.map(Told::Run));
    all
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

/// A notification as it came, and the name of its icon.
fn read(v: &Value) -> (Note, String) {
    let app = text(&v["app"]).trim().to_string();
    let (site, body) = if browser(&app) { lift(text(&v["body"])) } else { (String::new(), text(&v["body"])) };
    let body = plain(body);
    let (own, title) = marked(&plain(text(&v["title"])).replace('\n', " "));
    let glyph = Some(text(&v["glyph"])).filter(|g| !g.chars().any(char::is_control)).and_then(|g| g.chars().next()).or(own);
    let said = format!("{title}\n{body}");
    let code = crate::logic::codes::find(&said).unwrap_or_default();
    let mut buttons = vec![];
    if !code.is_empty() {
        buttons.push(Button { label: format!("{} {code}", crate::logic::i18n::tr("Copy")), deed: Deed::Copy(code.clone()) });
    }
    buttons.extend(commands(text(&v["buttons"])));
    let mut opens = false;
    for a in v["actions"].as_array().into_iter().flatten() {
        let (id, label) = (text(&a[0]), text(&a[1]).trim());
        let settings = |s: &str| s.eq_ignore_ascii_case("settings");
        if id == "default" {
            opens = true;
        } else if !id.is_empty() && id.len() <= 256 && !settings(id) && !settings(label) {
            buttons.push(Button { label: if label.is_empty() { id } else { label }.into(), deed: Deed::Reply(id.into()) });
        }
    }
    let icon = [text(&v["icon"]), text(&v["desktop"])].into_iter().find(|s| !s.is_empty()).unwrap_or("").to_string();
    let n = Note {
        live: v["id"].as_u64().map(|i| i as u32),
        app,
        site,
        link: said.split_whitespace().find_map(link).unwrap_or_default(),
        title,
        body,
        glyph,
        urgency: v["urgency"].as_u64().unwrap_or(1).min(2) as u8,
        sticky: v["sticky"] == true,
        transient: v["transient"] == true,
        wish: v["expire"].as_f64().filter(|e| *e > 0.0).unwrap_or(0.0) as u64,
        exec: argv(&serde_json::from_str(text(&v["exec"])).unwrap_or_default()).unwrap_or_default(),
        buttons,
        opens,
        pid: v["pid"].as_i64().unwrap_or(0),
        code,
        at: crate::app::utc_now(),
        ..Default::default()
    };
    (n, icon)
}
fn theirs() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state/omarchy/notifications/live.json")
}
/// What still waits on the strip becomes cards of Omarchy, which reads them from there when it takes over.
pub fn leave_cards() {
    let all: Vec<Note> = crate::logic::store::load(&file());
    let there = std::fs::read_to_string(theirs()).unwrap_or_default();
    if let Some(t) = cards_for(&all, &there) {
        let _ = std::fs::write(theirs(), t);
    }
}
fn cards_for(all: &[Note], there: &str) -> Option<String> {
    let mut v: Vec<Value> = serde_json::from_str(there).unwrap_or_default();
    let commands = |n: &Note| {
        let one = |b: &Button| if let Deed::Run(argv) = &b.deed { Some(json!({"label": b.label, "argv": argv})) } else { None };
        n.buttons.iter().filter_map(one).collect::<Vec<_>>()
    };
    let words = |v: Value| if v.as_array().is_some_and(|a| a.is_empty()) { String::new() } else { v.to_string() };
    let before = v.len();
    // The oldest comes first.
    v.extend(all.iter().rev().filter(|n| n.up && n.stays()).map(|n| {
        json!({
            "key": format!("hyprisle{}", n.key), "app": n.app, "appIcon": n.icon, "summary": n.title, "body": n.body, "source": n.site,
            "urgency": n.urgency, "sticky": n.sticky, "glyph": n.glyph.map(String::from).unwrap_or_default(), "ts": n.at,
            "execArgv": words(json!(n.exec)), "execActions": words(json!(commands(n))),
        })
    }));
    (v.len() > before).then(|| format!("{}\n", Value::from(v)))
}
/// The cards that were on the screen when Omarchy handed over to us, from the file it keeps them in. They are ours now, or
/// they would come back one day.
pub fn cards(post: &Post) {
    let file = theirs();
    let Some(all) = std::fs::read_to_string(&file).ok().map(|t| card(&t)).filter(|a| !a.is_empty()) else { return };
    let mut book = apps::Book::default();
    for (mut n, wish) in all {
        n.name = name(&n, &mut book);
        let icon = icon(&n, &wish, &mut book);
        n.icon = wish;
        if post.send(Msg::Note(Told::New(Box::new(n), Face { picture: None, icon }))).is_err() {
            return;
        }
    }
    let _ = std::fs::write(file, "[]\n");
}
fn card(t: &str) -> Vec<(Note, String)> {
    let one = |r: &Value| {
        let body = Some(&r["rawBody"]).filter(|b| !text(b).is_empty()).unwrap_or(&r["body"]);
        let (mut n, icon) = read(&json!({
            "app": r["app"], "title": r["summary"], "body": body, "icon": r["appIcon"], "glyph": r["glyph"], "urgency": r["urgency"],
            "sticky": r["sticky"], "exec": r["execArgv"], "buttons": r["execActions"], "expire": r["expireTimeout"],
        }));
        n.at = r["ts"].as_f64().map_or(n.at, |t| t as i64);
        (n, icon)
    };
    let v: Value = serde_json::from_str(t).unwrap_or_default();
    v.as_array().into_iter().flatten().filter(|r| r.is_object()).map(one).collect()
}
/// A command that came along. Its words are never read as a line for a shell, and one that begins with a dash is none.
fn argv(v: &Value) -> Option<Vec<String>> {
    let all: Vec<String> = v.as_array()?.iter().map(|w| w.as_str().filter(|w| w.len() <= 4096 && !w.contains('\0')).map(String::from)).collect::<Option<_>>()?;
    (all.len() <= 32 && all.first().is_some_and(|w| !w.is_empty() && !w.starts_with('-'))).then_some(all)
}
fn commands(t: &str) -> Vec<Button> {
    let v: Value = serde_json::from_str(t).unwrap_or_default();
    let one = |b: &Value| Some(Button { label: Some(text(&b["label"]).trim()).filter(|l| !l.is_empty())?.into(), deed: Deed::Run(argv(&b["argv"])?) });
    v.as_array().into_iter().flatten().take(3).filter_map(one).collect()
}

// ---- who it is from ----

fn browser(app: &str) -> bool {
    const ALL: [&str; 15] = [
        "google chrome",
        "google-chrome",
        "chrome",
        "chromium",
        "brave",
        "brave browser",
        "brave origin",
        "microsoft edge",
        "vivaldi",
        "opera",
        "helium",
        "firefox",
        "zen",
        "librewolf",
        "zen browser",
    ];
    ALL.contains(&app.to_lowercase().as_str())
}
/// A browser begins with a link to the site it speaks for: that site, and the rest.
fn lift(body: &str) -> (String, &str) {
    let found = || {
        let t = body.trim_start().strip_prefix("<a href=\"")?;
        let (url, t) = t.split_once('"')?;
        let (label, rest) = t.split_once('>')?.1.split_once("</a>")?;
        let host = host(url)?;
        // A link somewhere else is part of what it says.
        let same = label.trim() == host || (label.contains('.') && !label.trim().contains(|c: char| c.is_whitespace() || c == '/'));
        same.then_some((host, rest.trim_start()))
    };
    found().unwrap_or((String::new(), body))
}
fn name(n: &Note, book: &mut apps::Book) -> String {
    match n.app.as_str() {
        OMARCHY => "Omarchy".into(),
        SCRIPT => String::new(),
        _ if !n.site.is_empty() => book.name(&format!("chrome-{}__-Default", n.site)).unwrap_or_else(|| n.site.clone()),
        app => app.into(),
    }
}
fn icon(n: &Note, wish: &str, book: &mut apps::Book) -> Option<Image> {
    if n.app == OMARCHY && wish.is_empty() {
        return None;
    }
    let page = (!n.site.is_empty()).then(|| format!("chrome-{}__-Default", n.site));
    let given = if wish.starts_with('/') || wish.starts_with("file:") { local(wish).and_then(|p| apps::load(&p)) } else { None };
    let own = page.and_then(|p| book.program(&p));
    own.or(given).or_else(|| book.icon(wish)).or_else(|| if n.app == SCRIPT { None } else { book.program(&n.app) })
}
/// A picture on this computer. What the kernel or a service keeps under a name of a file is none: reading it may never end.
fn local(raw: &str) -> Option<PathBuf> {
    let t = match raw.strip_prefix("file://") {
        Some(r) => super::media::unescape(r.strip_prefix("localhost").unwrap_or(r)).into_string().ok()?,
        None => raw.to_string(),
    };
    let odd = |s: &str| s.is_empty() || s == "." || s == "..";
    if !t.starts_with('/') || t.len() > 4096 || t.contains(char::is_control) || t[1..].split('/').any(odd) {
        return None;
    }
    let below = |d: &str| t.strip_prefix(d).is_some_and(|r| r.starts_with('/'));
    if ["/proc", "/sys", "/dev"].into_iter().any(below) || (below("/run") || below("/var/run")) && !below("/run/user") {
        return None;
    }
    Some(PathBuf::from(t)).filter(|p| p.is_file())
}

// ---- what it says ----

/// `󰂚  Silenced`: some put a sign in front of what they say.
fn marked(title: &str) -> (Option<char>, String) {
    let t = title.trim();
    let mut c = t.chars();
    let own = |c: char| matches!(c as u32, 0xE000..=0xF8FF | 0xF0000..=0x10FFFD);
    match c.next().filter(|c| own(*c)) {
        Some(sign) => (Some(sign), c.as_str().trim_start().into()),
        None => (None, t.into()),
    }
}
/// Without the few tags that are allowed in there. Anything else that looks like one is part of the text.
fn plain(s: &str) -> String {
    const TAGS: [&str; 16] = ["b", "i", "u", "s", "a", "em", "strong", "br", "p", "span", "font", "tt", "small", "big", "sub", "sup"];
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let tag = rest.find('>').and_then(|end| {
            // Right behind the sign, or it is a comparison.
            let inner = Some(&rest[1..end]).filter(|t| !t.contains('<'))?.trim_start_matches('/').trim_end_matches('/');
            let word = inner.split(|c: char| c.is_whitespace()).next()?.to_lowercase();
            (TAGS.contains(&word.as_str()) || word == "img").then_some((word, end + 1))
        });
        match tag {
            Some((word, end)) => {
                if word == "br" || (word == "p" && !out.is_empty() && !out.ends_with('\n')) {
                    out.push('\n');
                }
                rest = &rest[end..];
            }
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    // Some send on what came to them, and escape it once more.
    for _ in 0..3 {
        let next = entities(&out);
        if next == out {
            break;
        }
        out = next;
    }
    out.retain(|c| c == '\n' || !c.is_control());
    let clean = out.lines().map(str::trim).collect::<Vec<_>>().join("\n");
    // No more than one empty line in a row.
    clean.split("\n\n").map(|p| p.trim_matches('\n')).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
}
fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let one = rest.char_indices().take(10).find(|c| c.1 == ';').and_then(|(end, _)| {
            let name = &rest[1..end];
            let c = match name.to_ascii_lowercase().as_str() {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                n => char::from_u32(match n.strip_prefix('#')? {
                    h if h.starts_with('x') => u32::from_str_radix(&h[1..], 16).ok()?,
                    d => d.parse().ok()?,
                })
                .filter(|c| *c != '\0')?,
            };
            Some((c, end + 1))
        });
        let (c, end) = one.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[end..];
    }
    out + rest
}
/// The site in an address, if it is one that cannot be misread.
fn host(url: &str) -> Option<String> {
    let low = url.to_lowercase();
    let rest = low.strip_prefix("https://").or_else(|| low.strip_prefix("http://"))?;
    let h = rest.split(['/', '?', '#']).next()?;
    let h = h.split_once(':').map_or(h, |(h, port)| if port.parse::<u16>().is_ok() { h } else { "" });
    let label = |l: &str| !l.is_empty() && l.len() < 64 && !l.starts_with('-') && !l.ends_with('-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    // A last part that is a number makes it an address of a computer.
    let numbers = h.rsplit('.').next().is_some_and(|l| l.starts_with("0x") || l.bytes().all(|b| b.is_ascii_digit()));
    (h.len() <= 253 && h.contains('.') && h.split('.').all(label) && !numbers).then(|| h.to_string())
}
/// A word that is an address somebody may be sent to.
fn link(word: &str) -> Option<String> {
    let at = word.find("https://").or_else(|| word.find("http://"))?;
    let url = word[at..].trim_end_matches(|c| ".,;:!?)]}'\"*".contains(c));
    let odd = |c: char| c.is_control() || c.is_whitespace() || "<>\"'\\".contains(c);
    (url.len() <= 4096 && !url.contains(odd) && host(url).is_some()).then(|| url.to_string())
}

// ---- kept for a day ----

const MOST: usize = 60;
const DAY: i64 = 24 * 3600;
fn file() -> PathBuf {
    crate::config::state_dir().join("notifications.json")
}
/// Only the recent ones: every one is a message from somebody.
pub fn recent(all: &mut Vec<Note>, now: i64) {
    all.retain(|n| now - n.at < DAY);
    all.truncate(MOST);
}
pub fn load(now: i64) -> Vec<Note> {
    let mut all: Vec<Note> = crate::logic::store::load(&file());
    recent(&mut all, now);
    all.iter_mut().for_each(|n| n.up = false);
    all
}
/// Without codes, and without buttons nobody listens to any more. Only its user may read it.
pub fn save(all: &[Note]) -> std::io::Result<()> {
    std::fs::create_dir_all(crate::config::state_dir())?;
    std::fs::set_permissions(crate::config::state_dir(), std::fs::Permissions::from_mode(0o700))?;
    crate::logic::store::save(&file(), &lasting(all))
}
fn lasting(all: &[Note]) -> Vec<Note> {
    let mut v: Vec<Note> = all.iter().filter(|n| n.code.is_empty() && !n.transient).cloned().collect();
    for n in &mut v {
        n.buttons.retain(|b| matches!(b.deed, Deed::Run(_)));
        n.opens = false;
        n.pid = 0;
    }
    v
}

/// Put a code on the clipboard, but not in its history, and take it away after a minute if it is still there.
pub fn copy(code: String) {
    thread("code", move || {
        super::run::ask(&["wl-copy", "--sensitive", "--", &code]);
        std::thread::sleep(Duration::from_secs(60));
        if super::run::ask(&["wl-paste", "--no-newline"]).is_some_and(|t| t == code) {
            super::run::ask(&["wl-copy", "--clear"]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn note(v: Value) -> Note {
        read(&v).0
    }
    #[test]
    fn words_without_tags() {
        for (from, to) in [
            ("<b>Tom</b> &amp; <i>Jerry</i>", "Tom & Jerry"),
            ("one<br/>two<br>three", "one\ntwo\nthree"),
            ("I &lt;3 you, a < b and Vec<String>", "I <3 you, a < b and Vec<String>"),
            ("She said &amp;quot;hi&amp;quot; &#8364;5 &#x41;", "She said \"hi\" €5 A"),
            ("see <a href=\"https://x.example/a\">this</a> <img src=\"/x\" alt=\"y\"/>now", "see this now"),
            ("a & b &nope; &", "a & b &nope; &"),
            ("one\n\n\n\ntwo \u{7}", "one\ntwo"),
            ("<", "<"),
            ("ünïcode &é; <é>", "ünïcode &é; <é>"),
        ] {
            assert_eq!(plain(from), to, "{from}");
        }
    }
    #[test]
    fn a_browser_speaks_for_a_site() {
        let n = note(
            json!({"id": 7, "app": "Google Chrome", "title": "Ann", "body": "<a href=\"https://chat.example.com/\">chat.example.com</a>\n\nHello", "actions": [["default", "Activate"], ["settings", "Settings"], ["1", "Reply"]]}),
        );
        assert_eq!((n.site.as_str(), n.body.as_str(), n.live, n.opens), ("chat.example.com", "Hello", Some(7), true));
        assert_eq!(n.buttons, [Button { label: "Reply".into(), deed: Deed::Reply("1".into()) }]);
        let n = note(json!({"app": "Google Chrome", "body": "<a href=\"https://example.com/a\">Read this</a> now"}));
        assert_eq!((n.site.as_str(), n.body.as_str()), ("", "Read this now"), "a link that is part of the text");
        assert_eq!(note(json!({"app": "Mail", "body": "<a href=\"https://example.com/\">example.com</a> hi"})).site, "");
    }
    #[test]
    fn only_commands_that_are_commands() {
        let n =
            note(json!({"exec": "[\"open\", \"a b; rm x\"]", "buttons": "[{\"label\": \"Go\", \"argv\": [\"go\"]}, {\"label\": \"\", \"argv\": [\"x\"]}, {\"label\": \"Bad\", \"argv\": [\"-x\"]}]"}));
        assert_eq!(n.exec, ["open", "a b; rm x"]);
        assert_eq!(n.buttons, [Button { label: "Go".into(), deed: Deed::Run(vec!["go".into()]) }]);
        for bad in ["", "[]", "\"rm\"", "[1]", "[\"-rf\"]", "[\"\"]", "[\"a\\u0000b\"]", "{"] {
            assert!(note(json!({ "exec": bad })).exec.is_empty(), "{bad}");
        }
    }
    #[test]
    fn codes_and_links() {
        let n = note(json!({"title": "Example", "body": "Your verification code is 482913"}));
        assert_eq!((n.code.as_str(), &n.buttons[0].deed), ("482913", &Deed::Copy("482913".into())));
        assert!(n.through() && lasting(&[n]).is_empty(), "a code is never written down");
        assert_eq!(note(json!({"body": "Look: (https://example.com/a?b=1)."})).link, "https://example.com/a?b=1");
        for bad in ["https://user@example.com/", "https://127.0.0.1/", "file:///etc/passwd", "https://localhost/", "https://0x7f.1/"] {
            assert_eq!(link(bad), None, "{bad}");
        }
    }
    #[test]
    fn pictures_that_are_none() {
        for bad in ["/proc/self/environ", "/dev/zero", "/run/x/y", "relative.png", "/tmp/../etc/hostname", "/nowhere/at/all.png", "https://example.com/a.png", ""] {
            assert_eq!(local(bad), None, "{bad}");
        }
        assert!(local("/etc/hostname").is_some() && local("file:///etc/hostname").is_some());
    }
    #[test]
    fn cards_of_omarchy() {
        let t =
            json!([{"key": "n1", "app": "omarchy-action", "summary": "Update", "body": "ready", "rawBody": "", "urgency": 2, "execArgv": "[\"go\"]", "execActions": "", "ts": 1234.5}, 7]).to_string();
        let all = card(&t);
        let n = &all[0].0;
        assert_eq!((all.len(), n.title.as_str(), n.body.as_str(), n.exec.len(), n.at, n.live, n.stays()), (1, "Update", "ready", 1, 1234, None, true));
        // There and back again.
        let button = Button { label: "Go".into(), deed: Deed::Run(vec!["go".into()]) };
        let mine = Note { key: 3, up: true, buttons: vec![button], live: Some(1), ..n.clone() };
        let t = cards_for(&[Note { up: false, ..mine.clone() }, mine.clone(), Note { urgency: 1, ..mine.clone() }], "").unwrap();
        let back = card(&t);
        assert!(back.len() == 1 && back[0].0.says(&mine) && back[0].0.buttons == mine.buttons && back[0].0.at == mine.at, "{t}");
        assert_eq!(cards_for(&[], "[]"), None);
        assert!(card("").is_empty() && card("[]\n").is_empty() && card("{").is_empty());
    }
    #[test]
    fn how_long_it_stays() {
        let t = |urgency: u64, expire: i64| note(json!({"urgency": urgency, "expire": expire})).time().as_millis();
        assert_eq!([t(0, -1), t(1, 0), t(1, 3000), t(1, 12000), t(0, 900_000)], [5000, 8000, 8000, 12000, 30000]);
        assert!(note(json!({"urgency": 2})).stays() && note(json!({"sticky": true})).stays() && !note(json!({})).stays());
    }
    #[test]
    fn a_sign_in_front_of_the_words() {
        assert_eq!(marked("\u{F009A}  Silenced"), (Some('\u{F009A}'), "Silenced".into()));
        assert_eq!(marked("😀 Hello"), (None, "😀 Hello".into()));
    }
    #[test]
    fn what_is_kept_has_no_strings_attached() {
        let mut n = note(json!({"id": 3, "app": "Chat", "title": "Ann", "body": "Hi", "pid": 5, "actions": [["default", ""], ["r", "Reply"]], "buttons": "[{\"label\": \"Go\", \"argv\": [\"go\"]}]"}));
        assert!(n.listens());
        n.at = 100;
        let text = serde_json::to_string(&lasting(&[n])).unwrap();
        let mut back: Vec<Note> = serde_json::from_str(&text).unwrap();
        assert!(!back[0].listens() && back[0].buttons.len() == 1 && back[0].live.is_none() && back[0].title == "Ann");
        recent(&mut back, 100 + DAY);
        assert!(back.is_empty(), "and only for a day");
    }
    #[test]
    fn the_plugin_is_understood() {
        let mut book = apps::Book::default();
        let run = |v: Value, book: &mut apps::Book| match understand(&v, book).pop() {
            Some(Told::Run(o)) => Some(o),
            _ => None,
        };
        assert_eq!(run(json!({"run": "press", "n": 2}), &mut book), Some(Order::Press(1)));
        assert_eq!(run(json!({"run": "press", "n": 0}), &mut book), None);
        assert_eq!(run(json!({"run": "dismissLike", "text": "Up"}), &mut book), Some(Order::DismissLike("Up".into())));
        assert_eq!(run(json!({"run": "nonsense"}), &mut book), None);
        assert_eq!(understand(&json!({"hello": 1, "quiet": true}), &mut book).len(), 2);
        assert_eq!(Say::Close(4, false).line(), "{\"id\":4,\"close\":\"expired\"}\n");
    }
}
