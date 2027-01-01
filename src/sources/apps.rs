//! The name and the icon of a program, from the class of its window.
use super::{thread, Msg, Post};
use skia_safe::{images, AlphaType, ColorType, Data, Image, ImageInfo};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};

#[derive(Clone)]
pub struct App {
    pub name: String,
    pub icon: Option<Image>,
}
/// Large enough for one that grows under the pointer.
const SIDE: u32 = 96;

/// Ask for a program by its class; the answer comes as a message.
pub fn watch(post: Post) -> Sender<String> {
    let (tx, rx) = channel::<String>();
    thread("icons", move || {
        let mut book = Book::default();
        for class in rx {
            let name = book.name(&class).unwrap_or_else(|| plain(&class));
            let icon = book.program(&class);
            if post.send(Msg::App(class, App { name, icon })).is_err() {
                return;
            }
        }
    });
    tx
}

/// The programs that are installed, read when somebody first asks, and the icons that were loaded.
#[derive(Default)]
pub struct Book {
    all: Option<(Vec<Entry>, Vec<PathBuf>)>,
    icons: HashMap<String, Option<Image>>,
}
impl Book {
    fn find(&mut self, class: &str) -> Option<Entry> {
        let (entries, _) = self.all.get_or_insert_with(|| (entries(), icon_dirs()));
        if let Some(e) = find(entries, class) {
            return Some(e.clone());
        }
        // It may have been installed since.
        *entries = self::entries();
        find(entries, class).cloned()
    }
    /// What the program calls itself.
    pub fn name(&mut self, class: &str) -> Option<String> {
        self.find(class).map(|e| e.name)
    }
    /// The icon of a program.
    pub fn program(&mut self, class: &str) -> Option<Image> {
        if class.is_empty() {
            return None;
        }
        let wish = self.find(class).map(|e| e.icon);
        wish.and_then(|w| self.icon(&w)).or_else(|| self.icon(class)).or_else(|| self.icon(&class.to_lowercase()))
    }
    /// An icon by its name.
    pub fn icon(&mut self, name: &str) -> Option<Image> {
        if let Some(i) = self.icons.get(name) {
            return i.clone();
        }
        let (_, dirs) = self.all.get_or_insert_with(|| (entries(), icon_dirs()));
        let icon = lookup(name, dirs).and_then(|p| load(&p));
        if self.icons.len() > 80 {
            self.icons.clear();
        }
        self.icons.insert(name.into(), icon.clone());
        icon
    }
}

#[derive(Clone, Debug, Default)]
struct Entry {
    file: String,
    name: String,
    icon: String,
    class: String,
    exec: String,
}
fn data_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let own = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    let rest = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty()).unwrap_or("/usr/local/share:/usr/share".into());
    let mut all = vec![own.clone()];
    all.extend(rest.split(':').map(PathBuf::from));
    all.extend([own.join("flatpak/exports/share"), PathBuf::from("/var/lib/flatpak/exports/share"), PathBuf::from("/usr/share")]);
    let mut seen = std::collections::HashSet::new();
    all.retain(|p| seen.insert(p.clone()));
    all
}
fn entries() -> Vec<Entry> {
    let files = data_dirs().into_iter().filter_map(|d| std::fs::read_dir(d.join("applications")).ok()).flat_map(|d| d.flatten());
    files.filter(|f| f.path().extension().is_some_and(|e| e == "desktop")).filter_map(|f| read(&f.path())).collect()
}
fn read(p: &Path) -> Option<Entry> {
    let t = std::fs::read_to_string(p).ok()?;
    let part = t.split_once("[Desktop Entry]")?.1;
    let mut e = Entry { file: p.file_stem()?.to_string_lossy().into_owned(), ..Default::default() };
    for l in part.lines().skip(1).take_while(|l| !l.starts_with('[')) {
        match l.split_once('=') {
            Some(("Name", v)) => e.name = v.trim().into(),
            Some(("Icon", v)) => e.icon = v.trim().into(),
            Some(("StartupWMClass", v)) => e.class = v.trim().into(),
            Some(("Exec", v)) => e.exec = v.trim().into(),
            _ => {}
        }
    }
    (!e.name.is_empty()).then_some(e)
}
fn find<'a>(all: &'a [Entry], class: &str) -> Option<&'a Entry> {
    let same = |a: &str| a.eq_ignore_ascii_case(class);
    let last = |a: &str| a.rsplit('.').next().unwrap_or(a).to_string();
    // A web page as a program: `chrome-web.example.com__-Default`.
    let site = class.split_once('-').and_then(|(_, r)| r.split_once("__")).map(|(host, _)| host).filter(|h| h.contains('.'));
    let page = |e: &&Entry| site.is_some_and(|s| e.exec.contains(&format!("//{s}")));
    all.iter()
        .find(|e| same(&e.class))
        .or_else(|| all.iter().find(|e| same(&e.file)))
        .or_else(|| all.iter().find(page))
        .or_else(|| all.iter().find(|e| last(&e.file).eq_ignore_ascii_case(&last(class))))
        .or_else(|| all.iter().find(|e| same(&e.name)))
}
/// `org.example.Some-App` → `Some App`
fn plain(class: &str) -> String {
    let last = class.rsplit('.').next().filter(|l| l.len() > 1).unwrap_or(class);
    crate::logic::i18n::capital(&last.replace(['-', '_'], " "))
}

/// Where icons are, the theme that is chosen first.
fn icon_dirs() -> Vec<PathBuf> {
    let theme = super::run::ask(&["gsettings", "get", "org.gnome.desktop.interface", "icon-theme"]).unwrap_or_default();
    let mut names = vec![theme.trim().trim_matches('\'').to_string()];
    let base: Vec<PathBuf> = data_dirs().into_iter().map(|d| d.join("icons")).collect();
    let mut i = 0;
    // A theme says which others it builds on.
    while i < names.len() && names.len() < 12 {
        for b in &base {
            let more = std::fs::read_to_string(b.join(&names[i]).join("index.theme")).unwrap_or_default();
            for n in more.lines().filter_map(|l| l.strip_prefix("Inherits=")).flat_map(|v| v.split(',')) {
                if !names.iter().any(|x| x == n.trim()) {
                    names.push(n.trim().into());
                }
            }
        }
        i += 1;
    }
    names.extend(["hicolor", "Adwaita", "breeze"].map(String::from));
    let mut out: Vec<PathBuf> = names.iter().filter(|n| !n.is_empty()).flat_map(|n| base.iter().map(move |b| b.join(n))).filter(|p| p.is_dir()).collect();
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.clone()));
    out.extend(base);
    out.push("/usr/share/pixmaps".into());
    out
}
/// The file of an icon, the best size first. Used for the tray as well.
pub fn lookup(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    if name.starts_with('/') {
        return Some(PathBuf::from(name)).filter(|p| p.is_file());
    }
    if name.contains("..") {
        return None;
    }
    const SIZES: [&str; 10] = ["scalable", "128x128", "96x96", "256x256", "64x64", "512x512", "48x48", "symbolic", "32x32", "24x24"];
    const KINDS: [&str; 4] = ["apps", "status", "devices", "panel"];
    for d in dirs {
        for ext in ["svg", "png"] {
            for size in SIZES {
                for kind in KINDS {
                    let short = size.split('x').next().unwrap_or(size);
                    let places = [d.join(size).join(kind), d.join(kind).join(short)];
                    if let Some(p) = places.iter().map(|p| p.join(format!("{name}.{ext}"))).find(|p| p.is_file()) {
                        return Some(p);
                    }
                }
            }
            let p = d.join(format!("{name}.{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}
pub fn dirs() -> Vec<PathBuf> {
    icon_dirs()
}
pub fn load(p: &Path) -> Option<Image> {
    let bytes = std::fs::read(p).ok().filter(|b| b.len() < 8 << 20)?;
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) {
        return vector(&bytes);
    }
    small(&Image::from_encoded(Data::new_copy(&bytes))?)
}
/// A picture somebody has sent, as a square: what sticks out is cut off.
pub fn picture(p: &Path) -> Option<Image> {
    let bytes = std::fs::read(p).ok().filter(|b| b.len() < 32 << 20)?;
    square(&Image::from_encoded(Data::new_copy(&bytes))?)
}
/// All of a picture, as large as it is shown in a notification.
pub fn view(p: &Path) -> Option<Image> {
    let bytes = std::fs::read(p).ok().filter(|b| b.len() < 32 << 20)?;
    let full = Image::from_encoded(Data::new_copy(&bytes))?;
    let (w, h) = (full.width() as f32, full.height() as f32);
    let k = (320.0 / w).min(200.0 / h).min(1.0);
    let size = ((w * k).round().max(1.0) as i32, (h * k).round().max(1.0) as i32);
    drawn(&full, skia_safe::Rect::from_wh(w, h), skia_safe::Rect::from_wh(size.0 as f32, size.1 as f32), size)
}
pub fn square(full: &Image) -> Option<Image> {
    let side = full.width().min(full.height());
    let cut = skia_safe::Rect::from_xywh(((full.width() - side) / 2) as f32, ((full.height() - side) / 2) as f32, side as f32, side as f32);
    drawn(full, cut, skia_safe::Rect::from_wh(SIDE as f32, SIDE as f32), (SIDE as i32, SIDE as i32))
}
fn vector(bytes: &[u8]) -> Option<Image> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data_nested(bytes, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let mut to = tiny_skia::Pixmap::new(SIDE, SIDE)?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let k = SIDE as f32 / w.max(h);
    let at = tiny_skia::Transform::from_scale(k, k).post_translate((SIDE as f32 - w * k) / 2.0, (SIDE as f32 - h * k) / 2.0);
    resvg::render(&tree, at, &mut to.as_mut());
    raw(to.data(), SIDE as i32, SIDE as i32, AlphaType::Premul)
}
pub fn raw(rgba: &[u8], w: i32, h: i32, alpha: AlphaType) -> Option<Image> {
    let info = ImageInfo::new((w, h), ColorType::RGBA8888, alpha, None);
    images::raster_from_data(&info, Data::new_copy(rgba), w as usize * 4)
}
fn small(full: &Image) -> Option<Image> {
    let (w, h) = (full.width() as f32, full.height() as f32);
    let k = SIDE as f32 / w.max(h);
    drawn(full, skia_safe::Rect::from_wh(w, h), skia_safe::Rect::from_xywh((SIDE as f32 - w * k) / 2.0, (SIDE as f32 - h * k) / 2.0, w * k, h * k), (SIDE as i32, SIDE as i32))
}
/// This part of a picture, put there on a picture of this size.
fn drawn(full: &Image, from: skia_safe::Rect, to: skia_safe::Rect, size: (i32, i32)) -> Option<Image> {
    let mut s = skia_safe::surfaces::raster(&ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None), None, None)?;
    let soft = skia_safe::SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::Linear);
    let from = Some((&from, skia_safe::canvas::SrcRectConstraint::Fast));
    s.canvas().draw_image_rect_with_sampling_options(full, from, to, soft, &skia_safe::Paint::default());
    Some(s.image_snapshot())
}

/// For the views that are drawn without a desktop.
pub fn sample(classes: &[&str]) -> HashMap<String, App> {
    let (all, dirs) = (entries(), icon_dirs());
    let one = |c: &str| {
        let e = find(&all, c);
        (c.to_string(), App { name: e.map_or_else(|| plain(c), |e| e.name.clone()), icon: load(&lookup(&e.map_or(c.to_string(), |e| e.icon.clone()), &dirs).unwrap_or_default()) })
    };
    classes.iter().map(|c| one(c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_program_is_found_by_whatever_it_calls_itself() {
        let e = |file: &str, class: &str, exec: &str| Entry { file: file.into(), name: file.to_uppercase(), icon: String::new(), class: class.into(), exec: exec.into() };
        let all = [e("code-oss", "Code", ""), e("org.gnome.Files", "", ""), e("Chat", "", "launch https://chat.example.com/")];
        for (class, file) in [("code", "code-oss"), ("org.gnome.files", "org.gnome.Files"), ("files", "org.gnome.Files"), ("chrome-chat.example.com__-Default", "Chat")] {
            assert_eq!(find(&all, class).map(|e| e.file.as_str()), Some(file), "{class}");
        }
        assert!(find(&all, "nothing").is_none());
        assert_eq!(plain("org.example.some-app"), "Some app");
    }
    #[test]
    fn a_vector_becomes_a_picture() {
        let i = vector(br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="20"><rect width="10" height="20" fill="#f00"/></svg>"##).unwrap();
        assert_eq!((i.width(), i.height()), (96, 96));
        assert!(vector(b"<svg").is_none());
    }
}
