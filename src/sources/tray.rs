//! Icons that programs keep in the tray, and their menus. Omarchy's shell collects them, we show them.
use super::{apps, thread, Msg, Post};
use futures_lite::{future, future::block_on, StreamExt};
use skia_safe::{AlphaType, Image};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;
use zbus::{fdo::DBusProxy, Connection, MessageStream, OwnedVariant, Variant};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

#[derive(Clone)]
pub struct Item {
    /// `name/of/the/object` with its owner in front.
    pub key: String,
    pub name: String,
    pub icon: Option<Image>,
    menu: String,
    only_menu: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: i32,
    pub label: String,
    pub on: bool,
    pub checked: bool,
    pub separator: bool,
    /// How far down in menus of menus.
    pub depth: usize,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Click(String),
    Menu(String),
    Choose(String, i32),
}
type All = HashMap<String, OwnedVariant>;

pub fn watch(post: Post) -> Sender<Ask> {
    let (tx, rx) = channel::<Ask>();
    let answers = post.clone();
    thread("tray ask", move || {
        let Ok(c) = block_on(Connection::session()) else { return };
        for a in rx {
            if let Some((key, lines)) = block_on(carry_out(&c, a)) {
                let _ = answers.send(Msg::TrayMenu(key, lines));
            }
        }
    });
    thread("tray", move || {
        if let Err(e) = block_on(follow(&post)) {
            eprintln!("hyprisle: no tray: {e}");
        }
    });
    tx
}
async fn follow(post: &Post) -> zbus::Result<()> {
    let c = Connection::session().await?;
    let bus = DBusProxy::new(&c).await?;
    for rule in
        [format!("type='signal',interface='{ITEM}'"), format!("type='signal',interface='{WATCHER}'"), format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{WATCHER}'")]
    {
        bus.add_match_rule(rule.as_str().try_into()?).await?;
    }
    let me = format!("org.kde.StatusNotifierHost-{}-hyprisle", std::process::id());
    c.request_name(me.as_str()).await?;
    let mut news = MessageStream::from(&c);
    let dirs = apps::dirs();
    let mut last: Vec<String> = vec![];
    loop {
        // The shell may have been restarted since.
        let _ = c.call_method(Some(WATCHER), "/StatusNotifierWatcher", Some(WATCHER), "RegisterStatusNotifierHost", &me.as_str()).await;
        let r = c.call_method(Some(WATCHER), "/StatusNotifierWatcher", Some(PROPERTIES), "Get", &(WATCHER, "RegisteredStatusNotifierItems")).await;
        let names: Vec<String> = r.ok().and_then(|r| r.body().deserialize::<OwnedVariant>().ok()?.try_into().ok()).unwrap_or_default();
        let mut items = vec![];
        for n in &names {
            items.extend(item(&c, n, &dirs).await);
        }
        if !items.is_empty() || !last.is_empty() {
            last = names;
            if post.send(Msg::Tray(items)).is_err() {
                return Ok(());
            }
        }
        // Our own registration is one of the signals that come back.
        loop {
            let Some(m) = news.next().await else { return Ok(()) };
            let m = m?;
            let h = m.header();
            let what = h.member().map(|m| m.to_string()).unwrap_or_default();
            if what.starts_with("New") || what == "NameOwnerChanged" || what.starts_with("StatusNotifierItem") {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(200));
        while let Some(Some(_)) = future::poll_once(news.next()).await {}
    }
}
fn split(key: &str) -> (&str, &str) {
    key.find('/').map_or((key, "/StatusNotifierItem"), |i| key.split_at(i))
}
async fn item(c: &Connection, key: &str, dirs: &[std::path::PathBuf]) -> Option<Item> {
    let (owner, path) = split(key);
    let a: All = c.call_method(Some(owner), path, Some(PROPERTIES), "GetAll", &ITEM).await.ok()?.body().deserialize().ok()?;
    let text = |k: &str| match a.get(k).map(|v| &**v) {
        Some(Variant::Str(s)) => s.to_string(),
        Some(Variant::ObjectPath(s)) => s.to_string(),
        _ => String::new(),
    };
    let id = text("Id");
    // Omarchy has a menu of its own for that one, and hides it too.
    if text("Status") == "Passive" || id.to_lowercase().contains("localsend") {
        return None;
    }
    let mut places: Vec<_> = Some(text("IconThemePath")).filter(|p| p.starts_with('/')).map(Into::into).into_iter().collect();
    places.extend_from_slice(dirs);
    let named = apps::lookup(&text("IconName"), &places).and_then(|p| apps::load(&p));
    let icon = named.or_else(|| pixmap(a.get("IconPixmap")?.try_clone().ok()?.try_into().ok()?));
    let name = Some(text("Title")).filter(|t| !t.is_empty()).unwrap_or(id);
    Some(Item { key: key.into(), name, icon, menu: text("Menu"), only_menu: matches!(a.get("ItemIsMenu").map(|v| &**v), Some(Variant::Bool(true))) })
}
/// The largest one there is. They come as alpha, red, green and blue.
fn pixmap(all: Vec<(i32, i32, Vec<u8>)>) -> Option<Image> {
    let (w, h, bytes) = all.into_iter().filter(|(w, h, b)| (1..=512).contains(w) && (1..=512).contains(h) && b.len() == (w * h * 4) as usize).max_by_key(|p| p.0)?;
    let rgba: Vec<u8> = bytes.as_chunks::<4>().0.iter().flat_map(|p| [p[1], p[2], p[3], p[0]]).collect();
    apps::raw(&rgba, w, h, AlphaType::Unpremul)
}
async fn carry_out(c: &Connection, a: Ask) -> Option<(String, Vec<Line>)> {
    match a {
        Ask::Click(key) => {
            let (owner, path) = split(&key);
            let i = item(c, &key, &[]).await?;
            if !i.only_menu && c.call_method(Some(owner), path, Some(ITEM), "Activate", &(0i32, 0i32)).await.is_ok() {
                return None;
            }
            menu(c, key, &i.menu).await
        }
        Ask::Menu(key) => {
            let at = item(c, &key, &[]).await?.menu;
            menu(c, key, &at).await
        }
        Ask::Choose(key, id) => {
            let at = item(c, &key, &[]).await?.menu;
            let _ = c.call_method(Some(split(&key).0), at.as_str(), Some(MENU), "Event", &(id, "clicked", Variant::I32(0), 0u32)).await;
            None
        }
    }
}
async fn menu(c: &Connection, key: String, at: &str) -> Option<(String, Vec<Line>)> {
    if !at.starts_with('/') || at.len() < 2 {
        return None;
    }
    let owner = split(&key).0;
    let _ = c.call_method(Some(owner), at, Some(MENU), "AboutToShow", &0i32).await;
    let r = c.call_method(Some(owner), at, Some(MENU), "GetLayout", &(0i32, -1i32, Vec::<String>::new())).await.ok()?;
    let (_, (_, _, kids)): (u32, (i32, All, Vec<OwnedVariant>)) = r.body().deserialize().ok()?;
    let mut out = vec![];
    kids.iter().for_each(|k| lines(k, 0, &mut out));
    // No line at the ends, and never two of them.
    out.dedup_by(|a, b| a.separator && b.separator);
    while out.last().is_some_and(|l| l.separator) {
        out.pop();
    }
    Some((key, out))
}
fn lines(v: &Variant, depth: usize, out: &mut Vec<Line>) {
    let v = if let Variant::Variant(v) = v { v } else { v };
    let Variant::Structure(s) = v else { return };
    let [Variant::I32(id), Variant::Dict(d), Variant::Array(kids)] = s.fields() else { return };
    let all: HashMap<String, &Variant> =
        d.iter().filter_map(|(k, v)| Some((if let Variant::Str(k) = k { k.to_string() } else { return None }, if let Variant::Variant(v) = v { &**v } else { v }))).collect();
    let text = |k: &str| if let Some(Variant::Str(s)) = all.get(k) { s.to_string() } else { String::new() };
    if matches!(all.get("visible"), Some(Variant::Bool(false))) || depth > 3 || out.len() > 60 {
        return;
    }
    let on = !matches!(all.get("enabled"), Some(Variant::Bool(false)));
    // An underscore marks the letter for the keyboard, two of them are one.
    let label = text("label").replace("__", "\u{1}").replace('_', "").replace('\u{1}', "_");
    out.push(Line { id: *id, label, on, checked: matches!(all.get("toggle-state"), Some(Variant::I32(1))), separator: text("type") == "separator", depth });
    kids.iter().for_each(|k| lines(k, depth + 1, out));
}
