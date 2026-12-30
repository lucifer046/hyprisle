//! What plays, from any player that speaks MPRIS, and its cover.
use super::{thread, Msg, Post};
use crate::draw::color;
use crate::state::{Cmd, Cover, Track};
use futures_lite::{future::block_on, StreamExt};
use skia_safe::{images, surfaces, AlphaType, ColorType, Data, Image, ImageInfo, Paint, SamplingOptions};
use std::collections::HashMap;
use std::io::Read;
use std::sync::mpsc::{self, Sender};
use std::time::Instant;
use zbus::{fdo::DBusProxy, Array, Connection, Dict, MessageStream, ObjectPath, OwnedVariant, Variant};

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
/// The largest cover that is loaded, in bytes.
const MOST: u64 = 12 << 20;

/// Watch the players. What is sent to the channel that comes back is done by the one on show.
pub fn watch(post: Post) -> Sender<(String, Cmd)> {
    let (tx, rx) = mpsc::channel::<(String, Cmd)>();
    thread("media keys", move || {
        let Ok(c) = block_on(Connection::session()) else { return };
        for (player, cmd) in rx {
            if let Err(e) = block_on(send(&c, &player, cmd)) {
                eprintln!("hyprisle: {player}: {e}");
            }
        }
    });
    let (art, wanted) = mpsc::channel::<String>();
    let covers = post.clone();
    thread("covers", move || {
        while let Ok(mut url) = wanted.recv() {
            // Whoever skips through a list only waits for the last one.
            while let Ok(next) = wanted.try_recv() {
                url = next;
            }
            let c = fetch(&url).and_then(|d| cover(&d));
            if covers.send(Msg::Cover(url, c)).is_err() {
                return;
            }
        }
    });
    thread("media", move || {
        if let Err(e) = block_on(follow(&post, &art)) {
            eprintln!("hyprisle: no media controls: {e}");
        }
    });
    tx
}

async fn follow(post: &Post, art: &Sender<String>) -> zbus::Result<()> {
    let c = Connection::session().await?;
    let bus = DBusProxy::new(&c).await?;
    for rule in [
        "type='signal',interface='org.freedesktop.DBus.Properties',member='PropertiesChanged',path='/org/mpris/MediaPlayer2'",
        "type='signal',interface='org.mpris.MediaPlayer2.Player',member='Seeked'",
        "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0namespace='org.mpris.MediaPlayer2'",
    ] {
        bus.add_match_rule(rule.try_into()?).await?;
    }
    let mut messages = MessageStream::from(&c);
    let mut last: Option<Track> = None;
    loop {
        let new = best(&c, &bus, last.as_ref().map(|t| t.player.as_str())).await;
        let url = new.as_ref().map(|t| t.art.clone()).filter(|a| !a.is_empty());
        if url.is_some() && url.as_ref() != last.as_ref().map(|t| &t.art) {
            let _ = art.send(url.unwrap_or_default());
        }
        // Many players say everything again when one thing changes.
        let same = match (&last, &new) {
            (None, None) => true,
            (Some(a), Some(b)) => Track { position: a.position, at: a.at, ..b.clone() } == *a && (a.now() - b.now()).abs() < 0.7,
            _ => false,
        };
        if !same {
            last = new.clone();
            if post.send(Msg::Track(new)).is_err() {
                return Ok(());
            }
        }
        // On to the next thing that has to do with a player.
        loop {
            let Some(m) = messages.next().await else { return Ok(()) };
            if matches!(m?.header().member().map(|m| m.as_str()), Some("PropertiesChanged" | "Seeked" | "NameOwnerChanged")) {
                break;
            }
        }
    }
}
/// The one that plays; among several the one that was on show before.
async fn best(c: &Connection, bus: &DBusProxy<'_>, before: Option<&str>) -> Option<Track> {
    let names = bus.list_names().await.ok()?;
    let mut all = vec![];
    // `playerctld` only repeats what others say.
    for n in names.iter().map(|n| n.as_str()).filter(|n| n.starts_with(PREFIX) && !n.ends_with(".playerctld")) {
        all.extend(track(c, n).await.filter(|t| !t.title.is_empty()));
    }
    all.into_iter().max_by_key(|t| (t.playing, Some(t.player.as_str()) == before))
}
async fn track(c: &Connection, name: &str) -> Option<Track> {
    let r = c.call_method(Some(name), PATH, Some(PROPERTIES), "GetAll", &PLAYER).await.ok()?;
    let at = Instant::now();
    Some(from(name, &r.body().deserialize().ok()?, at))
}
fn from(name: &str, all: &HashMap<String, OwnedVariant>, at: Instant) -> Track {
    let meta: HashMap<String, Variant> = match all.get("Metadata").map(|v| &**v) {
        Some(Variant::Dict(d)) => entries(d),
        _ => HashMap::new(),
    };
    let flag = |k: &str| matches!(all.get(k).map(|v| &**v), Some(Variant::Bool(true)));
    let title = meta.get("xesam:title").map(text).unwrap_or_default();
    Track {
        player: name.into(),
        title,
        artist: meta.get("xesam:artist").map(text).unwrap_or_default(),
        art: meta.get("mpris:artUrl").map(text).unwrap_or_default(),
        playing: all.get("PlaybackStatus").map(|v| text(v)).as_deref() == Some("Playing"),
        position: all.get("Position").map_or(0.0, |v| number(v)) / 1e6,
        duration: meta.get("mpris:length").map_or(0.0, number).max(0.0) / 1e6,
        at,
        can_next: flag("CanGoNext"),
        can_prev: flag("CanGoPrevious"),
        can_seek: flag("CanSeek"),
    }
}
fn entries<'a>(d: &'a Dict<'a, 'a>) -> HashMap<String, Variant<'a>> {
    d.iter().map(|(k, v)| (text(k), if let Variant::Variant(v) = v { v.try_clone().unwrap_or(Variant::Bool(false)) } else { v.try_clone().unwrap_or(Variant::Bool(false)) })).collect()
}
/// A text, or several with commas.
fn text(v: &Variant) -> String {
    let list = |a: &Array| a.iter().map(text).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ");
    match v {
        Variant::Str(s) => s.trim().to_string(),
        Variant::ObjectPath(p) => p.to_string(),
        Variant::Array(a) => list(a),
        Variant::Variant(v) => text(v),
        _ => String::new(),
    }
}
/// Players do not agree on the kind of number.
fn number(v: &Variant) -> f64 {
    match v {
        Variant::I64(n) => *n as f64,
        Variant::U64(n) => *n as f64,
        Variant::I32(n) => *n as f64,
        Variant::U32(n) => *n as f64,
        Variant::F64(n) => *n,
        Variant::Variant(v) => number(v),
        _ => 0.0,
    }
}
async fn send(c: &Connection, player: &str, cmd: Cmd) -> zbus::Result<()> {
    let get = async |what: &str| -> zbus::Result<OwnedVariant> { c.call_method(Some(player), PATH, Some(PROPERTIES), "Get", &(PLAYER, what)).await?.body().deserialize() };
    let what = match cmd {
        Cmd::Toggle => "PlayPause",
        Cmd::Next => "Next",
        Cmd::Prev => "Previous",
        Cmd::Seek(to) => {
            let us = (to * 1e6) as i64;
            // It wants to know which song is meant.
            let id = if let Variant::Dict(d) = &*get("Metadata").await? { entries(d).get("mpris:trackid").map(text).unwrap_or_default() } else { String::new() };
            return match ObjectPath::try_from(id.as_str()) {
                Ok(id) => c.call_method(Some(player), PATH, Some(PLAYER), "SetPosition", &(id, us)).await.map(drop),
                Err(_) => {
                    let now = number(&get("Position").await?.into()) as i64;
                    c.call_method(Some(player), PATH, Some(PLAYER), "Seek", &(us - now)).await.map(drop)
                }
            };
        }
    };
    c.call_method(Some(player), PATH, Some(PLAYER), what, &()).await.map(drop)
}

// ---- covers ----

fn fetch(url: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    if let Some(p) = url.strip_prefix("file://") {
        let p = unescape(p.strip_prefix("localhost").unwrap_or(p));
        let f = std::fs::File::open(p).ok().filter(|f| f.metadata().is_ok_and(|m| m.is_file()))?;
        f.take(MOST).read_to_end(&mut out).ok()?;
    } else if url.starts_with("https://") || url.starts_with("http://") {
        // curl is part of every Arch system. The address follows `--`, so it can never be read as an option.
        let most = MOST.to_string();
        let args = ["-sfL", "--max-time", "10", "--max-redirs", "3", "--proto", "=http,https", "--proto-redir", "=http,https", "--max-filesize", &most, "--", url];
        let mut p = std::process::Command::new("curl").args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).spawn().ok()?;
        let read = p.stdout.take()?.take(MOST).read_to_end(&mut out);
        let _ = p.kill();
        let _ = p.wait();
        read.ok()?;
    }
    (!out.is_empty()).then_some(out)
}
/// `%20` and the like.
pub fn unescape(s: &str) -> std::ffi::OsString {
    use std::os::unix::ffi::OsStringExt;
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        let code = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    std::ffi::OsString::from_vec(out)
}
/// Small, because it is shown small, and with the colour that covers most of it.
fn cover(bytes: &[u8]) -> Option<Cover> {
    const SIDE: i32 = 256;
    let full = Image::from_encoded(Data::new_copy(bytes))?;
    let (w, h) = (full.width() as f32, full.height() as f32);
    let k = (SIDE as f32 / w).max(SIDE as f32 / h);
    let mut s = surfaces::raster_n32_premul((SIDE, SIDE))?;
    let to = skia_safe::Rect::from_xywh((SIDE as f32 - w * k) / 2.0, (SIDE as f32 - h * k) / 2.0, w * k, h * k);
    let soft = SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::Linear);
    s.canvas().draw_image_rect_with_sampling_options(&full, None, to, soft, &Paint::default());
    let info = ImageInfo::new((SIDE, SIDE), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let row = SIDE as usize * 4;
    let mut pixels = vec![0u8; row * SIDE as usize];
    s.read_pixels(&info, &mut pixels, row, (0, 0)).then_some(())?;
    // The picture is made from a copy, so that it belongs to no thread.
    let image = images::raster_from_data(&info, Data::new_copy(&pixels), row)?;
    Some(Cover { image, color: color::accent(&pixels).map(color::readable) })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn own(v: Variant) -> OwnedVariant {
        v.try_into().unwrap()
    }
    #[test]
    fn a_song_as_a_player_tells_it() {
        let mut meta: HashMap<&str, Variant> = HashMap::new();
        meta.insert("xesam:title", "A Song".into());
        meta.insert("xesam:artist", vec!["One", "Two"].into());
        meta.insert("mpris:length", Variant::U64(200_000_000));
        let all = HashMap::from([
            ("Metadata".to_string(), own(meta.into())),
            ("PlaybackStatus".to_string(), own("Playing".into())),
            ("Position".to_string(), own(Variant::I64(5_000_000))),
            ("CanGoNext".to_string(), own(true.into())),
        ]);
        let t = from("org.mpris.MediaPlayer2.x", &all, Instant::now());
        assert_eq!((t.title.as_str(), t.artist.as_str(), t.playing, t.position, t.duration), ("A Song", "One, Two", true, 5.0, 200.0));
        assert!(t.can_next && !t.can_prev);
    }
    #[test]
    fn a_player_that_says_nothing() {
        let t = from("x", &HashMap::new(), Instant::now());
        assert!(t.title.is_empty() && !t.playing && t.duration == 0.0);
    }
    #[test]
    fn a_cover_is_read_from_a_file_with_spaces() {
        let mut s = surfaces::raster_n32_premul((40, 20)).unwrap();
        s.canvas().clear(skia_safe::Color::from_rgb(200, 40, 40));
        let png = s.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap();
        let p = std::env::temp_dir().join(format!("hyprisle test {}.png", std::process::id()));
        std::fs::write(&p, png.as_bytes()).unwrap();
        let c = fetch(&format!("file://{}", p.to_string_lossy().replace(' ', "%20"))).and_then(|b| cover(&b)).unwrap();
        std::fs::remove_file(&p).unwrap();
        let k = c.color.unwrap();
        assert!(c.image.width() == 256 && k.r > k.g && k.r > k.b);
        assert!(cover(b"no picture").is_none() && fetch("ftp://x/y").is_none() && fetch("file:///nowhere").is_none());
    }
}
