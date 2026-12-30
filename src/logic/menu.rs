//! The menu of Omarchy: its file, what somebody has added to it, and how something is found in it. It finds the same things in
//! the same order as Omarchy's own `MenuModel.js`.
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Menu,
    /// Leads to a menu somewhere else.
    Link,
    Action,
    App,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub id: String,
    pub parent: String,
    pub kind: Kind,
    pub icon: String,
    pub label: String,
    title: String,
    target: String,
    pub description: String,
    /// What fills this menu, if that is not in the file.
    pub provider: String,
    aliases: Vec<String>,
    /// Words that only the search knows.
    terms: Vec<String>,
    /// Another one that can take its place.
    alt: String,
    important: bool,
    /// Where the picture of a program is, and what it is called.
    pub picture: (String, String),
    /// Not from a file: a program, a font, a language.
    live: bool,
}
impl Item {
    pub fn opens(&self) -> bool {
        matches!(self.kind, Kind::Menu | Kind::Link)
    }
    /// The menu it opens.
    pub fn leads(&self) -> &str {
        if self.kind == Kind::Link {
            &self.target
        } else {
            &self.id
        }
    }
    fn new(id: &str, v: &Value) -> Item {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let many = |k: &str| match &v[k] {
            Value::Array(a) => a.iter().filter_map(Value::as_str).filter(|s| !s.is_empty()).map(String::from).collect(),
            Value::String(s) if !s.is_empty() => vec![s.clone()],
            _ => vec![],
        };
        let kind = match () {
            _ if v["kind"] == "app" => Kind::App,
            _ if v["kind"] == "action" || !s("action").is_empty() => Kind::Action,
            _ if !s("target").is_empty() => Kind::Link,
            _ => Kind::Menu,
        };
        let parent = match v["parent"].as_str() {
            _ if id == "root" => "",
            Some(p) => p,
            None => id.rsplit_once('.').map_or("root", |x| x.0),
        };
        Item {
            id: id.into(),
            parent: parent.into(),
            kind,
            icon: s("icon"),
            label: Some(s("label")).filter(|l| !l.is_empty()).unwrap_or_else(|| id.into()),
            title: s("title"),
            target: s("target"),
            description: s("description"),
            provider: s("provider"),
            aliases: many("aliases"),
            terms: many("searchTerms"),
            alt: s("alt"),
            important: v["important"] == true,
            picture: (s("picture"), s("appIcon")),
            live: false,
        }
    }
    /// Everything it is found by, in small letters.
    fn names(&self) -> String {
        let plain = |s: &str| {
            let (mut out, mut gap) = (String::new(), false);
            for c in s.chars() {
                let sign = ['.', '_', '-'].contains(&c);
                match sign {
                    true if gap => {}
                    true => out.push(' '),
                    false => out.push(c),
                }
                gap = sign;
            }
            out
        };
        let leaf = self.id.rsplit('.').next().unwrap_or("");
        let more: Vec<String> = self.aliases.iter().chain(&self.terms).map(|a| plain(a)).collect();
        format!("{}  {} {}", self.label, plain(leaf), more.join(" ")).to_lowercase()
    }
}

/// What a line of the list shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub detail: String,
    /// It is not in the menu that is open, but in one below it.
    pub deeper: bool,
}

#[derive(Default)]
pub struct Menu {
    items: Vec<Item>,
    at: HashMap<String, usize>,
    kids: HashMap<String, Vec<usize>>,
    /// Those whose condition is not met, those that are in use, and those that are there already.
    off: HashSet<String>,
    on: HashSet<String>,
    dim: HashSet<String>,
}

/// JSON with lines of comments, and with commas after the last thing.
fn plain(text: &str) -> String {
    let text: String = text.split_inclusive('\n').filter(|l| !l.trim_start().starts_with("//")).collect();
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(i) = rest.find(',') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        if !rest.trim_start().starts_with(['}', ']']) {
            out.push(',');
        }
    }
    out + rest
}
/// `None`: this is no menu, or only half of one.
fn parse(text: &str) -> Option<Vec<Item>> {
    let text = plain(text);
    if text.trim().is_empty() {
        return Some(vec![]);
    }
    let v: Value = serde_json::from_str(&text).ok()?;
    let all = v["items"].as_object().or(v.as_object())?;
    Some(all.iter().filter(|(_, v)| v.is_object()).map(|(id, v)| Item::new(id, v)).collect())
}
fn translate(i: &mut Item, words: &Value) {
    let word = |k: &str| words[&i.id][k].as_str().filter(|s| !s.is_empty()).map(String::from);
    let (label, title, about) = (word("label"), word("title"), word("description"));
    if let Some(l) = label.filter(|l| *l != i.label) {
        let old = std::mem::replace(&mut i.label, l);
        // It is still found by its English name.
        if !i.terms.contains(&old) {
            i.terms.push(old);
        }
    }
    i.title = title.unwrap_or_else(|| std::mem::take(&mut i.title));
    i.description = about.unwrap_or_else(|| std::mem::take(&mut i.description));
}

impl Menu {
    /// The file of Omarchy, the one of its user, and the words of another language. `None`: the first one cannot be read.
    pub fn read(shipped: &str, own: &str, words: &str) -> Option<Menu> {
        let words: Value = serde_json::from_str(words).unwrap_or_default();
        let mut items = parse(shipped).filter(|v| !v.is_empty())?;
        items.iter_mut().for_each(|i| translate(i, &words));
        for i in parse(own).unwrap_or_default() {
            match items.iter_mut().find(|x| x.id == i.id) {
                Some(x) => *x = i,
                None => items.push(i),
            }
        }
        if !items.iter().any(|i| i.id == "root") {
            let label = words["root"]["label"].as_str().unwrap_or("Go");
            items.insert(0, Item { id: "root".into(), label: label.into(), ..Default::default() });
        }
        let mut m = Menu { items, ..Default::default() };
        m.sort();
        Some(m)
    }
    fn sort(&mut self) {
        self.at = self.items.iter().enumerate().map(|(n, i)| (i.id.clone(), n)).collect();
        self.kids.clear();
        for (n, i) in self.items.iter().enumerate() {
            self.kids.entry(i.parent.clone()).or_default().push(n);
        }
    }
    /// What only the shell of Omarchy knows: `off`, `on` and `dim` are lists of ids, `rows` are programs, fonts and the like.
    pub fn tell(&mut self, text: &str) {
        let Ok(v) = serde_json::from_str::<Value>(text) else { return };
        let ids = |k: &str| v[k].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
        (self.off, self.on, self.dim) = (ids("off"), ids("on"), ids("dim"));
        self.items.retain(|i| !i.live);
        self.sort();
        let mut there: HashSet<String> = self.at.keys().cloned().collect();
        for r in v["rows"].as_array().into_iter().flatten() {
            let id = r["id"].as_str().unwrap_or("");
            if !id.is_empty() && there.insert(id.into()) {
                self.items.push(Item { live: true, ..Item::new(id, r) });
            }
        }
        self.sort();
    }
    pub fn get(&self, id: &str) -> Option<&Item> {
        self.at.get(id).map(|i| &self.items[*i])
    }
    fn below(&self, id: &str) -> impl Iterator<Item = &Item> {
        self.kids.get(id).into_iter().flatten().map(|i| &self.items[*i])
    }
    /// The one a name stands for: an id, or another word for it.
    pub fn resolve(&self, name: &str) -> String {
        let same = |s: &str| s.to_lowercase().replace('_', "-");
        let name = same(name);
        if ["", "go", "menu"].contains(&name.as_str()) {
            return "root".into();
        }
        if self.at.contains_key(&name) {
            return name;
        }
        // Programs bring words along that are not meant for this.
        let known = self.items.iter().find(|i| i.kind != Kind::App && i.aliases.iter().any(|a| same(a) == name));
        known.map_or(name, |i| i.id.clone())
    }
    /// What stands above the list.
    pub fn title(&self, id: &str) -> &str {
        self.get(id).map_or("", |i| if i.title.is_empty() { &i.label } else { &i.title })
    }
    /// From this one up to the top.
    fn up<'a>(&'a self, i: &'a Item) -> impl Iterator<Item = &'a Item> {
        std::iter::successors(Some(i), |i| self.get(&i.parent)).take(32)
    }
    fn path(&self, id: &str) -> String {
        let mut all: Vec<&str> = self.get(id).into_iter().flat_map(|i| self.up(i)).take_while(|i| i.id != "root").map(|i| i.label.as_str()).collect();
        all.reverse();
        all.join(" › ")
    }
    fn visible(&self, i: &Item, deep: usize) -> bool {
        !self.off.contains(&i.id) && (!i.opens() || !i.provider.is_empty() || (deep < 32 && self.below(i.leads()).any(|k| self.visible(k, deep + 1))))
    }
    pub fn dim(&self, id: &str) -> bool {
        self.dim.contains(id)
    }
    /// In use, or there already.
    pub fn marked(&self, id: &str) -> bool {
        self.on.contains(id) || self.dim(id)
    }
    /// The one that takes its place while Alt is held.
    pub fn alt(&self, id: &str) -> Option<&Item> {
        let other = self.get(&self.get(id)?.alt).filter(|o| o.kind == Kind::Action)?;
        (!self.off.contains(&other.id) && !self.dim(&other.id)).then_some(other)
    }
    /// What is in a menu.
    pub fn list(&self, id: &str) -> Vec<Row> {
        let others: HashSet<&str> = self.items.iter().filter(|i| !i.alt.is_empty()).map(|i| i.alt.as_str()).collect();
        let hidden = |i: &Item| i.kind == Kind::Action && others.contains(i.id.as_str());
        let mut all: Vec<&Item> = self.below(id).filter(|i| !hidden(i) && self.visible(i, 0)).collect();
        if id == "apps" {
            all.sort_by_cached_key(|i| (i.label.to_lowercase(), i.id.clone()));
        }
        all.into_iter().map(|i| Row { id: i.id.clone(), detail: i.description.clone(), deeper: false }).collect()
    }
    /// What fits these words, in a menu and in all below it. The best is first, but what is right here comes before the rest.
    pub fn find(&self, id: &str, words: &str) -> Vec<Row> {
        let words = words.trim().to_lowercase();
        let here = |i: &Item| id == "root" || self.up(i).skip(1).any(|p| p.id == id) || i.parent == id;
        let fits = |i: &&Item| i.id != "root" && here(i) && self.visible(i, 0) && !self.dim(&i.id) && matches(i, &words);
        let mut all: Vec<(bool, i64, &Item)> = self.items.iter().filter(fits).map(|i| (i.parent != id, self.score(i, &words), i)).collect();
        all.sort_by_key(|x| (x.0, x.1));
        let detail = |i: &Item| if i.live && i.kind != Kind::App && !i.description.is_empty() { i.description.clone() } else { self.path(&i.parent) };
        all.into_iter().map(|(deeper, _, i)| Row { id: i.id.clone(), detail: detail(i), deeper }).collect()
    }
    /// The lower, the better.
    fn score(&self, i: &Item, words: &str) -> i64 {
        let label = i.label.to_lowercase();
        let app = i.kind == Kind::App;
        let mut n = match () {
            _ if label == words => 2 * (i.parent == "root") as i64,
            _ if app && label.split_whitespace().any(|w| w == words) => 0,
            _ if label.starts_with(words) => 10,
            _ if app && label.split_whitespace().any(|w| w.starts_with(words)) => 12,
            _ if label.contains(words) => 30,
            _ if i.names().contains(words) => 40,
            _ if words.split_whitespace().all(|w| said(i, w)) => 60,
            _ => 80,
        };
        n -= 5 * app as i64 + i.important as i64;
        let depth = self.up(i).skip(1).take_while(|p| p.id != "root").count() as i64;
        n * 10_000_000 + depth * 100_000 + if i.opens() { 0 } else { 50_000 } + self.at[&i.id] as i64
    }
}
/// It is a whole word of what is said about it.
fn said(i: &Item, word: &str) -> bool {
    i.description.to_lowercase().split_whitespace().any(|w| w == word)
}
fn matches(i: &Item, words: &str) -> bool {
    let names = i.names();
    words.split_whitespace().all(|w| names.contains(w) || said(i, w))
}

#[cfg(test)]
mod tests {
    use super::*;
    const FILE: &str = r#"{
  // The top
  "apps": {"icon":"A","label":"Apps","aliases":["app"],"provider":"apps","action":"x"},
  "setup": {"label":"Setup","aliases":["settings"]},
  "setup.dns": {"label":"DNS","action":"dns", "when": "true"},
  "setup.look": {"label":"Look","title":"How it looks"},
  "setup.look.font": {"label":"Font","description":"The letters everywhere","action":"font"},
  "install.zen": {"label":"Zen","action":"zen"},
  "install": {"label":"Install"},
  "system.off": {"label":"Shut down","action":"off","alt":"system.deep"},
  "system.deep": {"label":"To the firmware","action":"deep"},
  "system": {"label":"System","aliases":["power-menu"],},
  "more": {"label":"More","target":"setup.look"},
  "empty": {"label":"Empty"},
}"#;
    fn menu() -> Menu {
        let mut m = Menu::read(FILE, "// nothing", "").unwrap();
        m.tell(
            r#"{"off":["setup.dns"],"on":["setup.look.font"],"dim":[],"rows":[
            {"id":"apps.zen","parent":"apps","kind":"app","label":"Zen Browser","description":"Web","aliases":["system"],"appIcon":"zen"},
            {"id":"apps.b","parent":"apps","kind":"app","label":"abacus"}]}"#,
        );
        m
    }
    fn ids(r: Vec<Row>) -> Vec<String> {
        r.into_iter().map(|r| r.id).collect()
    }
    #[test]
    fn what_is_in_a_menu() {
        let m = menu();
        assert_eq!(ids(m.list("root")), ["apps", "setup", "install", "system", "more"], "an empty one is left out");
        assert_eq!(ids(m.list("setup")), ["setup.look"], "its condition is not met");
        assert_eq!(ids(m.list("system")), ["system.off"]);
        assert_eq!(m.alt("system.off").unwrap().id, "system.deep");
        assert_eq!(ids(m.list("apps")), ["apps.b", "apps.zen"]);
        assert_eq!((m.title("setup.look"), m.title("setup"), m.get("more").unwrap().leads()), ("How it looks", "Setup", "setup.look"));
        assert!(m.marked("setup.look.font") && !m.dim("setup.look.font"));
    }
    #[test]
    fn a_name_leads_somewhere() {
        let m = menu();
        for (name, id) in [("", "root"), ("Settings", "setup"), ("power_menu", "system"), ("setup.look", "setup.look"), ("system", "system"), ("nowhere", "nowhere")] {
            assert_eq!(m.resolve(name), id);
        }
    }
    #[test]
    fn searching() {
        let m = menu();
        assert_eq!(ids(m.find("root", "zen")), ["apps.zen", "install.zen"], "a program comes first");
        let f = m.find("root", " FONT");
        assert_eq!((f[0].id.as_str(), f[0].detail.as_str(), f[0].deeper), ("setup.look.font", "Setup › Look", true));
        assert_eq!(ids(m.find("root", "everywhere")), ["setup.look.font"]);
        assert!(m.find("root", "everywh").is_empty() && m.find("root", "dns").is_empty() && m.find("install", "font").is_empty());
        assert_eq!(ids(m.find("root", "system"))[0], "system");
    }
    #[test]
    fn own_things_and_another_language() {
        let words = r#"{"root":{"label":"Los"},"setup":{"label":"Einrichten"},"install":{"label":"Installieren"}}"#;
        let m = Menu::read(FILE, r#"{"install":{"label":"Mine"},"install.x":{"label":"X","action":"x"}}"#, words).unwrap();
        assert_eq!((m.title("root"), m.title("setup"), m.title("install")), ("Los", "Einrichten", "Mine"));
        assert_eq!(ids(m.find("root", "setup"))[0], "setup");
        assert_eq!(ids(m.list("install")), ["install.zen", "install.x"]);
        assert!(Menu::read("{\"a\":", "", "").is_none() && Menu::read("", "", "").is_none());
    }
    #[test]
    fn what_was_told_before_is_gone() {
        let mut m = menu();
        m.tell(r#"{"rows":[{"id":"apps.c","parent":"apps","kind":"app","label":"C"},{"id":"setup","label":"no"}]}"#);
        assert_eq!(ids(m.list("apps")), ["apps.c"]);
        assert!(m.title("setup") == "Setup" && m.list("setup").len() == 2);
        m.tell("half {");
        assert_eq!(ids(m.list("apps")), ["apps.c"]);
    }
    /// Compares with the original: `tests/menu.sh` writes down what that finds.
    #[test]
    #[ignore = "needs Omarchy and node"]
    fn the_same_as_omarchy() {
        let read = |v: &str| std::fs::read_to_string(std::env::var(v).unwrap()).unwrap();
        let mut m = Menu::read(&read("MENU"), "", "").unwrap();
        m.tell(&read("LIVE"));
        let all: Value = serde_json::from_str(&read("FOUND")).unwrap();
        let (mut same, mut wrong) = (0, vec![]);
        for c in all.as_array().unwrap() {
            let (at, words) = (c["at"].as_str().unwrap(), c["words"].as_str().unwrap());
            let want: Vec<&str> = c["ids"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
            let got = ids(if words.is_empty() { m.list(at) } else { m.find(at, words) });
            if got == want {
                same += 1;
            } else {
                wrong.push(format!("{at} {words:?}\n  {want:?}\n  {got:?}"));
            }
        }
        assert!(wrong.is_empty(), "{same} the same, {} not:\n{}", wrong.len(), wrong[..wrong.len().min(4)].join("\n"));
        println!("{same} the same");
    }
}
