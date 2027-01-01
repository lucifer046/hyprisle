//! What was copied. Omarchy records it and keeps it in a file of its own; we only read that. What should go is thrown away by
//! Omarchy as well, through our plugin in its shell (`plugin/clipboard/Clipboard.qml`), so there is one that writes.
use super::{apps, run, thread, Msg, Post};
use crate::logic::stash::{Picture, StashItem, StashKind};
use serde_json::Value;
use skia_safe::{surfaces, AlphaType, ColorType, Data, FilterMode, Image, ImageInfo, MipmapMode, SamplingOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::Duration;

/// Something that was copied, as far as it is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// Its number is the one the plugin knows it by, too.
    pub item: StashItem,
    /// How many characters there are; the item has only the beginning of a very long text.
    pub chars: usize,
    /// "Tuesday 14:05". Omarchy notes that only for pictures.
    pub when: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// All of it, and small pictures but those that are there already.
    Load(Vec<String>),
    /// A picture as large as it is shown at the side.
    Large(String),
    /// Copy it, and put it where somebody was writing.
    Paste(u64),
    Copy(u64),
    Open(u64),
    Away(u64),
    Clear,
    /// The window of Omarchy.
    Own,
}

pub enum Told {
    All(Vec<Clip>),
    /// It is there, but nobody can read it.
    Failed,
    /// Their paths, the pictures, and what is known about them.
    Small(Vec<(String, Image, Picture)>),
    Large(String, Option<Image>),
    /// The list is another one: something was copied, or thrown away.
    Changed,
    /// Something was copied. What it is stays where it is.
    Copied,
    /// Omarchy hands its shortcut on to us now.
    Ours(bool),
}

/// As much of a text as is shown and searched. Somebody may have copied a book.
const FAR: usize = 8192;
/// How large a picture at the side gets at the most, in pixels.
const LARGE: (f32, f32) = (640.0, 760.0);

fn file() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".local/state/omarchy/clipboard-history.json")
}

pub fn watch(post: Post) -> Sender<Ask> {
    let (tx, rx) = std::sync::mpsc::channel();
    let changed = post.clone();
    thread("clipboard file", move || {
        use inotify::{Inotify, WatchMask};
        let Ok(mut i) = Inotify::init() else { return };
        // It is replaced as a whole, so the folder is what can be watched.
        let Some(dir) = file().parent().map(PathBuf::from) else { return };
        if i.watches().add(dir, WatchMask::MOVED_TO | WatchMask::CLOSE_WRITE).is_err() {
            return;
        }
        let mut buffer = [0u8; 4096];
        let mut top = top();
        while let Ok(all) = i.read_events_blocking(&mut buffer) {
            if !all.into_iter().any(|e| e.name.is_some_and(|n| n == "clipboard-history.json")) {
                continue;
            }
            let new = self::top();
            let copied = new.as_ref().zip(top.as_ref()).is_some_and(|(new, old)| on_top(old, new));
            top = new.or(top);
            if changed.send(Msg::Clips(Told::Changed)).is_err() || copied && changed.send(Msg::Clips(Told::Copied)).is_err() {
                return;
            }
        }
    });
    thread("clipboard", move || {
        while let Ok(mut ask) = rx.recv() {
            // Whoever runs through the list wants to see the last picture, not every one on the way.
            while let (Ask::Large(_), Ok(next)) = (&ask, rx.try_recv()) {
                if !matches!(next, Ask::Large(_)) {
                    answer(next, &post);
                } else {
                    ask = next;
                }
            }
            answer(ask, &post);
        }
    });
    tx
}
fn answer(ask: Ask, post: &Post) {
    let say = |t| drop(post.send(Msg::Clips(t)));
    match ask {
        Ask::Load(known) => {
            let Some(all) = read() else { return say(Told::Failed) };
            let all: Vec<Clip> = all.iter().filter_map(clip).collect();
            let faces: Vec<String> = all.iter().take(crate::panels::clipboard::MOST).filter_map(|c| c.item.face().map(String::from)).filter(|p| !known.contains(p)).collect();
            say(Told::All(all));
            // A few at a time: the first ones are what somebody sees.
            for part in faces.chunks(8) {
                say(Told::Small(part.iter().filter_map(|p| small(p)).collect()));
            }
        }
        Ask::Large(p) => {
            let i = large(Path::new(&p));
            say(Told::Large(p, i));
        }
        // These wait for other programs, and somebody may open the list again meanwhile.
        ask => thread("clip", move || {
            if !act(&ask) {
                eprintln!("hyprisle: the clipboard: that did not work");
            }
        }),
    }
}

// ---- reading ----

/// The numbers of the two newest entries. The rest of the file is not even read.
fn top() -> Option<Vec<u64>> {
    match std::fs::File::open(file()) {
        Ok(f) => first(std::io::BufReader::new(f)),
        Err(e) => (e.kind() == std::io::ErrorKind::NotFound).then(Vec::new),
    }
}
fn first(from: impl std::io::Read) -> Option<Vec<u64>> {
    struct Top<'a>(&'a mut Vec<u64>);
    impl<'a> serde::de::Visitor<'a> for Top<'_> {
        type Value = ();
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a list")
        }
        fn visit_seq<A: serde::de::SeqAccess<'a>>(self, mut all: A) -> Result<(), A::Error> {
            while let (true, Some(v)) = (self.0.len() < 2, all.next_element::<Value>()?) {
                self.0.push(mark(&v));
            }
            Ok(())
        }
    }
    let mut found = vec![];
    let read = serde::de::Deserializer::deserialize_seq(&mut serde_json::Deserializer::from_reader(from), Top(&mut found));
    // It complains about the entries that are left, and that is fine.
    (read.is_ok() || found.len() == 2).then_some(found)
}
/// Whether something was put on top. When the newest one is thrown away, another one is on top as well, but nothing was copied.
fn on_top(old: &[u64], new: &[u64]) -> bool {
    !new.is_empty() && old.first() != new.first() && old.first() == new.get(1)
}

/// The entries as Omarchy keeps them. A file that is not there is an empty list.
fn read() -> Option<Vec<Value>> {
    match std::fs::read(file()) {
        Ok(t) => serde_json::from_slice(&t).ok(),
        Err(e) => (e.kind() == std::io::ErrorKind::NotFound).then(Vec::new),
    }
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
/// The number of an entry. The plugin counts it in the same way.
fn mark(v: &Value) -> u64 {
    let (kind, what) = if v["type"] == "image" { ("image:", text(&v["path"])) } else { ("text:", v.as_str().unwrap_or_else(|| text(&v["text"]))) };
    let hash = kind.encode_utf16().chain(what.encode_utf16()).fold(0x811c_9dc5_u32, |h, u| (h ^ u as u32).wrapping_mul(0x0100_0193));
    hash as u64
}
fn clip(v: &Value) -> Option<Clip> {
    let mut picture = None;
    let (kind, chars) = if v["type"] == "image" {
        let path = text(&v["path"]);
        if path.is_empty() {
            return None;
        }
        picture = Some(Picture { shot: v["mime"] == "image/png", ..Default::default() });
        (StashKind::Image(path.into()), 0)
    } else {
        // Very old lists have the text alone.
        let t = v.as_str().unwrap_or_else(|| text(&v["text"]));
        if t.trim().is_empty() {
            return None;
        }
        match files(t) {
            Some(f) => (StashKind::Files(f), 0),
            None => (StashKind::Text(t.chars().take(FAR).collect()), t.chars().count()),
        }
    };
    let item = StashItem { id: mark(v), at: 0, pinned: false, kind, picture };
    Some(Clip { item, chars, when: text(&v["capturedAt"]).into() })
}
/// The paths, if there is nothing but addresses of files.
fn files(t: &str) -> Option<Vec<String>> {
    let one = |l: &str| {
        let p = l.strip_prefix("file://")?;
        let p = p.strip_prefix("localhost").unwrap_or(p);
        // In an address a space is written as %20; with a real one it is a sentence.
        (p.starts_with('/') && !p.contains(char::is_whitespace)).then(|| super::media::unescape(p).to_string_lossy().into_owned())
    };
    t.lines().map(str::trim).filter(|l| !l.is_empty()).map(one).collect::<Option<Vec<_>>>().filter(|f| !f.is_empty())
}

// ---- pictures ----

fn full(p: &Path) -> Option<(Image, u64)> {
    // Only a file: whoever opens a pipe waits for ever.
    let bytes = p.metadata().ok().filter(|m| m.is_file() && m.len() < 32 << 20)?.len();
    Some((Image::from_encoded(Data::new_copy(&std::fs::read(p).ok()?))?, bytes))
}
fn small(p: &str) -> Option<(String, Image, Picture)> {
    let (i, bytes) = full(Path::new(p))?;
    let about = Picture { w: i.width() as u32, h: i.height() as u32, bytes, shot: false };
    Some((p.into(), apps::square(&i)?, about))
}
fn large(p: &Path) -> Option<Image> {
    let (i, _) = full(p)?;
    let (w, h) = (i.width() as f32, i.height() as f32);
    let k = (LARGE.0 / w).min(LARGE.1 / h).min(1.0);
    let size = ((w * k).round().max(1.0) as i32, (h * k).round().max(1.0) as i32);
    let mut s = surfaces::raster(&ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None), None, None)?;
    let to = skia_safe::Rect::from_wh(size.0 as f32, size.1 as f32);
    s.canvas().draw_image_rect_with_sampling_options(&i, None, to, SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear), &skia_safe::Paint::default());
    Some(s.image_snapshot())
}

// ---- doing ----

fn act(ask: &Ask) -> bool {
    let call = |what: &str, arg: &str| run::ask(&["omarchy-shell", "shell", "call", super::omarchy::CLIPS.id, what, arg]).is_some_and(|t| ["ok", "gone"].contains(&t.trim()));
    match ask {
        Ask::Paste(id) => {
            // Without a new clipboard the old one would be pasted.
            copy(*id) && {
                // The window below has the keys again only after a moment. Omarchy waits as long.
                std::thread::sleep(Duration::from_millis(150));
                run::ask(&["wtype", "-M", "shift", "-k", "Insert", "-m", "shift"]).is_some()
            }
        }
        Ask::Copy(id) => copy(*id),
        Ask::Open(id) => {
            let at = read().and_then(|all| all.iter().position(|v| mark(v) == *id));
            at.is_some_and(|at| {
                run::go(run::words(&["omarchy-clipboard-open", "--history-index", &at.to_string()]));
                true
            })
        }
        Ask::Away(id) => call("remove", &id.to_string()),
        Ask::Clear => call("clear", ""),
        Ask::Own => call("openOwn", ""),
        Ask::Load(_) | Ask::Large(_) => true,
    }
}
/// All of it, as it was: the list has only the beginning of a long text.
fn copy(id: u64) -> bool {
    let Some(v) = read().and_then(|all| all.into_iter().find(|v| mark(v) == id)) else { return false };
    if v["type"] == "image" {
        let Ok(f) = std::fs::File::open(text(&v["path"])) else { return false };
        let kind = v["mime"].as_str().filter(|m| m.starts_with("image/")).unwrap_or("image/png");
        return Command::new("wl-copy").args(["--type", kind]).stdin(f).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    }
    let t = v.as_str().unwrap_or_else(|| text(&v["text"]));
    let Ok(mut p) = Command::new("wl-copy").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
    let written = p.stdin.take().is_some_and(|mut i| i.write_all(t.as_bytes()).is_ok());
    p.wait().is_ok_and(|s| s.success()) && written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::stash::Sort;
    use serde_json::json;

    #[test]
    fn what_omarchy_has_written_down() {
        let all = [
            json!({"type": "text", "text": "Hello ünïcode 🙂"}),
            json!("an old one"),
            json!({"type": "text", "text": "file:///home/me/A%20b.png\r\nfile://localhost/tmp/c\r\n"}),
            json!({"type": "image", "path": "/x/1.png", "mime": "image/png", "capturedAt": "Tuesday 14:05", "inode": "7", "gen": 2}),
            json!({"type": "text", "text": "file:///home/me/a and more"}),
        ];
        let c: Vec<Clip> = all.iter().filter_map(clip).collect();
        assert_eq!((c[0].chars, &c[0].item.kind), (15, &StashKind::Text("Hello ünïcode 🙂".into())));
        assert_eq!(c[1].item.kind, StashKind::Text("an old one".into()));
        assert_eq!(c[2].item.kind, StashKind::Files(vec!["/home/me/A b.png".into(), "/tmp/c".into()]));
        assert!(c[3].item.shot() && c[3].when == "Tuesday 14:05");
        assert!(c[4].item.is(Sort::Texts), "that is a sentence and not a list of files");
        for bad in [json!(null), json!(7), json!({}), json!({"type": "text", "text": " \n"}), json!({"type": "image"}), json!({"type": "empty"})] {
            assert_eq!(clip(&bad), None, "{bad}");
        }
    }
    #[test]
    fn a_book_is_cut_and_counted() {
        let c = clip(&json!({"type": "text", "text": "ä".repeat(20_000)})).unwrap();
        assert!(c.chars == 20_000 && matches!(c.item.kind, StashKind::Text(t) if t.chars().count() == FAR));
    }
    #[test]
    fn only_what_comes_on_top_was_copied() {
        let of = |s: &str| first(s.as_bytes()).unwrap();
        let (one, two, three) = (of(r#"["a"]"#), of(r#"["b", {"type": "text", "text": "a"}]"#), of(r#"["c", "b", "a"]"#));
        assert!(one.len() == 1 && two[1] == one[0] && three.len() == 2);
        assert!(on_top(&[], &one) && on_top(&one, &two) && on_top(&two, &three));
        // Thrown away, all of them gone, and the same again.
        assert!(!on_top(&three, &two) && !on_top(&one, &[]) && !on_top(&two, &two));
        assert!(on_top(&three, &of(r#"["a", "c", "b"]"#)), "an old one that was copied again");
        assert!(first(&b"[\"a"[..]).is_none() && first(&b"{}"[..]).is_none(), "half a file says nothing");
    }
    /// The plugin counts in JavaScript; these are its numbers.
    #[test]
    fn the_same_number_as_in_the_plugin() {
        let of = |v| mark(&v);
        assert_eq!(of(json!({"type": "text", "text": "Hello"})), MARKS.0);
        assert_eq!(of(json!({"type": "text", "text": "ü🙂\n"})), MARKS.1);
        assert_eq!(of(json!({"type": "image", "path": "/x/1.png"})), MARKS.2);
    }
    const MARKS: (u64, u64, u64) = (2026107724, 2176080479, 876293586);
}
