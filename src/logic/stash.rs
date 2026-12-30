//! What was copied, newest first: texts, files, pictures, codes from messages.
use crate::draw::color::Color;
use crate::logic::i18n::tr;
use crate::logic::search::plain;
use serde::{Deserialize, Serialize, Serializer};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum StashKind {
    Text(String),
    Files(Vec<String>),
    /// A PNG in the stash folder.
    Image(String),
    Code {
        code: String,
        from: String,
    },
}

/// What is known about a picture besides its name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub bytes: u64,
    /// Taken of the screen, and not copied from somewhere.
    pub shot: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StashItem {
    pub id: u64,
    #[serde(default)]
    pub at: i64,
    #[serde(default)]
    pub pinned: bool,
    pub kind: StashKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
}

/// A part of the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    All,
    Pictures,
    Texts,
    Files,
}
impl Sort {
    pub const ALL: [Sort; 4] = [Sort::All, Sort::Pictures, Sort::Texts, Sort::Files];
}

impl StashItem {
    /// The picture that stands for it: itself, or the first one among copied files.
    pub fn face(&self) -> Option<&str> {
        match &self.kind {
            StashKind::Image(p) => Some(p),
            StashKind::Files(f) => f.iter().find(|f| is_picture(f)).map(String::as_str),
            _ => None,
        }
    }
    pub fn shot(&self) -> bool {
        self.picture.is_some_and(|p| p.shot)
    }
    /// The address, when the text is nothing else.
    pub fn link(&self) -> Option<&str> {
        let StashKind::Text(t) = &self.kind else { return None };
        let t = t.trim();
        let web = ["https://", "http://"].iter().any(|s| t.get(..s.len()).is_some_and(|p| p.eq_ignore_ascii_case(s)));
        (web && t.len() > 10 && !t.contains(char::is_whitespace)).then_some(t)
    }
    /// The colour, when the text is `#rrggbb` and nothing else.
    pub fn color(&self) -> Option<Color> {
        let StashKind::Text(t) = &self.kind else { return None };
        let t = t.trim();
        (t.len() == 7 && t.starts_with('#')).then(|| Color::parse(t)).flatten()
    }
    /// The beginning of a text in one line.
    pub fn line(&self) -> String {
        let t = match &self.kind {
            StashKind::Text(t) => t,
            StashKind::Code { code, .. } => code,
            _ => return String::new(),
        };
        // Someone may have copied a book.
        let head: String = t.trim_start().chars().take(400).collect();
        head.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    pub fn is(&self, s: Sort) -> bool {
        match s {
            Sort::All => true,
            Sort::Pictures => self.face().is_some(),
            Sort::Texts => matches!(self.kind, StashKind::Text(_) | StashKind::Code { .. }),
            Sort::Files => matches!(self.kind, StashKind::Files(_)),
        }
    }
    /// What a search looks through.
    fn words(&self) -> String {
        const FAR: usize = 20_000;
        let mut t = match &self.kind {
            StashKind::Text(t) => t.chars().take(FAR).collect(),
            StashKind::Files(f) => f.iter().flat_map(|f| [f.as_str(), "\n"]).collect(),
            StashKind::Code { code, from } => format!("{code}\n{from}\ncode\n{}", tr("Code")),
            StashKind::Image(_) => String::new(),
        };
        if self.face().is_some() {
            t += &format!("\npicture\n{}", tr("Picture"));
        }
        if self.shot() {
            t += &format!("\nscreenshot\n{}", tr("Screenshot"));
        }
        if self.link().is_some() {
            t += "\nlink";
        }
        if self.color().is_some() {
            t += &format!("\ncolor\n{}", tr("Colours"));
        }
        plain(&t)
    }
    /// Something that is worthless in a few minutes, and nobody's business.
    fn passing(&self) -> bool {
        matches!(self.kind, StashKind::Code { .. }) && !self.pinned
    }
}

/// Is this file a picture, by its name?
pub fn is_picture(path: &str) -> bool {
    let end = path.rsplit(['\\', '/']).next().and_then(|n| n.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase());
    matches!(end.as_deref(), Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "heic" | "avif" | "ico"))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Stash {
    #[serde(serialize_with = "lasting")]
    pub items: Vec<StashItem>,
    #[serde(default)]
    next: u64,
}

/// Login codes are never written down, unless somebody pinned one.
fn lasting<S: Serializer>(items: &[StashItem], s: S) -> Result<S::Ok, S::Error> {
    s.collect_seq(items.iter().filter(|i| !i.passing()))
}

impl Stash {
    pub fn get(&self, id: u64) -> Option<&StashItem> {
        self.items.iter().find(|i| i.id == id)
    }
    pub fn remove(&mut self, id: u64) -> Vec<String> {
        let (gone, keep) = std::mem::take(&mut self.items).into_iter().partition(|i| i.id == id);
        self.items = keep;
        images(&gone)
    }
    /// Pinned things survive.
    pub fn clear(&mut self) -> Vec<String> {
        let (keep, gone) = std::mem::take(&mut self.items).into_iter().partition(|i| i.pinned);
        self.items = keep;
        images(&gone)
    }
    /// What fits a query, pinned ones first, then the newest. Every word has to be in there somewhere.
    pub fn find(&self, query: &str, sort: Sort) -> Vec<u64> {
        let words: Vec<String> = query.split_whitespace().map(plain).collect();
        let mut v: Vec<&StashItem> = self.items.iter().filter(|i| i.is(sort)).collect();
        if !words.is_empty() {
            v.retain(|i| {
                let t = i.words();
                words.iter().all(|w| t.contains(w.as_str()))
            });
        }
        v.sort_by_key(|i| !i.pinned);
        v.iter().map(|i| i.id).collect()
    }
}

fn images(v: &[StashItem]) -> Vec<String> {
    v.iter()
        .filter_map(|i| match &i.kind {
            StashKind::Image(f) => Some(f.clone()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> StashKind {
        StashKind::Text(t.into())
    }

    #[test]
    fn knows_what_it_is() {
        let of = |k| StashItem { id: 1, at: 0, pinned: false, kind: k, picture: None };
        assert_eq!(of(text(" https://a.example/x \n")).link(), Some("https://a.example/x"));
        assert_eq!(of(text("see https://a.example/x")).link(), None);
        assert!(of(text("#7aa2f7")).color().is_some() && of(text("#7aa2f")).color().is_none() && of(text("#general")).color().is_none());
        assert_eq!(of(text("  one\r\n\ttwo  ")).line(), "one two");
        assert_eq!(of(StashKind::Files(vec!["a.txt".into(), "b.png".into()])).face(), Some("b.png"));
        assert!(is_picture(r"C:\a.b\c.PnG") && !is_picture(r"C:\a.png\c") && !is_picture("png"));
    }
    #[test]
    fn reads_what_older_versions_wrote() {
        let s: Stash = serde_json::from_str(r#"{"items":[{"id":7,"at":5,"pinned":true,"kind":{"Image":"x.png"}}],"next":7}"#).unwrap();
        assert_eq!((s.items[0].picture, s.items[0].pinned), (None, true));
        assert!(!serde_json::to_string(&s).unwrap().contains("picture"));
    }
}
