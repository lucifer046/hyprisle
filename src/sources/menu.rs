//! The menu of Omarchy: its file is read here, and what an entry does is left to the plugin (see `plugin/menu`).
use super::{apps, media, run, thread, Msg, Post};
use crate::logic::menu::Menu;
use skia_safe::Image;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Run(String),
    /// Start a program, or uninstall it.
    App(String),
    Remove(String),
    /// Get the list of a menu that is not in the file; without a name all there are.
    Fill(String),
    /// The id of a program, the address of its picture and the name of that.
    Pictures(Vec<(String, (String, String))>),
}
pub enum Told {
    /// Omarchy sends us its shortcuts, or not.
    Ours(bool),
    Pictures(Vec<(String, Option<Image>)>),
}

fn home(rest: &str) -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(rest)
}
fn omarchy(rest: &str) -> PathBuf {
    std::env::var_os("OMARCHY_PATH").filter(|p| !p.is_empty()).map_or_else(|| "/usr/share/omarchy".into(), PathBuf::from).join(rest)
}
fn shipped() -> Option<String> {
    std::fs::read_to_string(omarchy("default/omarchy/omarchy-menu.jsonc")).ok()
}
/// The menu as it is right now, with what its user has added and in the language of Omarchy.
pub fn read() -> Option<Menu> {
    let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home(".config"), PathBuf::from);
    let file = std::env::var_os("OMARCHY_LANGUAGE_FILE").map_or_else(|| config.join("omarchy/language"), PathBuf::from);
    let language = std::fs::read_to_string(file).unwrap_or_default();
    let code = Some(language.trim()).filter(|c| (2..7).contains(&c.len()) && c.chars().all(|c| c.is_ascii_alphabetic() || c == '-'));
    let words = std::fs::read_to_string(omarchy("default/i18n").join(code.unwrap_or("en")).join("menu.json")).unwrap_or_default();
    let own = std::fs::read_to_string(home(".config/omarchy/extensions/omarchy-menu.jsonc")).unwrap_or_default();
    Menu::read(&shipped()?, &own, &words)
}
/// Only what comes with Omarchy, for pictures.
pub fn plain() -> Option<Menu> {
    Menu::read(&shipped()?, "", "")
}

pub fn watch(post: Post) -> Sender<Ask> {
    let (tx, rx) = std::sync::mpsc::channel();
    thread("menu", move || {
        let mut dirs = None;
        for ask in rx {
            let (what, id) = match &ask {
                Ask::Run(id) => ("run", id),
                Ask::App(id) => ("launch", id),
                Ask::Remove(id) => ("remove", id),
                Ask::Fill(id) => ("fill", id),
                Ask::Pictures(all) => {
                    let mut one = |(at, name): &(String, String)| {
                        let file = at.strip_prefix("file://").map(|p| media::unescape(p.split('?').next().unwrap_or(p)));
                        file.and_then(|f| apps::load(&PathBuf::from(f))).or_else(|| apps::lookup(name, dirs.get_or_insert_with(apps::dirs)).and_then(|p| apps::load(&p)))
                    };
                    // A few at a time: the first ones are what somebody sees.
                    for part in all.chunks(10) {
                        let done = part.iter().map(|(id, from)| (id.clone(), one(from))).collect();
                        if post.send(Msg::Menu(Told::Pictures(done))).is_err() {
                            return;
                        }
                    }
                    continue;
                }
            };
            if id.starts_with("trigger.capture") {
                // Our panel should not be in the picture.
                std::thread::sleep(Duration::from_millis(300));
            }
            if !run::ask(&["omarchy-shell", "shell", "call", "hyprisle.menu", what, id]).is_some_and(|t| t.trim() == "ok") {
                eprintln!("hyprisle: the menu: {what} did not work");
            }
        }
    });
    tx
}
