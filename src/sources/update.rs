//! New versions, from the releases on GitHub. One is fetched, compared with the sum GitHub keeps, and started once to see
//! that it runs here, before it takes the place of this one. The one before is kept until the new one has been up for a while.
use super::{run, thread, Msg, Post};
use crate::config::{data_dir, state_dir};
use crate::logic::i18n::tr;
use crate::logic::release::{self, Memory, News, Release, Version, LARGEST};
use crate::logic::store;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// Where releases come from, as `owner/name`. The installer and the release build say so.
const REPO: Option<&str> = option_env!("HYPRISLE_REPO");
const FIRST: Duration = Duration::from_secs(45);
const AGAIN: Duration = Duration::from_secs(8 * 3600);
/// After so long it has proved that it runs.
pub const PROVED: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Look,
    Install(Release),
    /// Whether to look now and then.
    Watch(bool),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    Looking,
    /// The newest one, or that there is none.
    Found(Option<Release>),
    Silence,
    /// From 0 to 1.
    Fetching(f32),
    Failed(String),
    /// It is in place, and only has to be started.
    Ready,
}

pub fn repo() -> Option<&'static str> {
    let good = |r: &&str| r.split('/').count() == 2 && r.split('/').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)));
    REPO.filter(good)
}
/// Why this copy cannot bring itself up to date, if it cannot.
pub fn trouble(exe: &Path) -> Option<&'static str> {
    if repo().is_none() {
        Some(tr("This copy does not know its page on GitHub"))
    } else if exe.starts_with("/usr") {
        Some(tr("New versions come with those of the system"))
    } else if exe.components().any(|c| c.as_os_str() == "target") {
        Some(tr("This copy was started where it was built"))
    } else {
        None
    }
}

fn memory() -> PathBuf {
    state_dir().join("update.json")
}
/// The program as it was before the last update.
fn before() -> PathBuf {
    state_dir().join("hyprisle.before")
}

/// Called first of all. What there is to say about the version that runs now; and if it is one that does not stay up, the
/// one before it takes over, and this does not come back.
pub fn begin(exe: &Path) -> Option<News> {
    let mut m: Memory = store::load(&memory());
    let was = m.clone();
    let hopeless = m.hopeless(Version::own());
    if hopeless && put(&before(), exe).is_ok() {
        let _ = store::save(&memory(), &m);
        eprintln!("hyprisle: version {} does not stay up, so the one before it is back", m.failed);
        start_again(exe, None);
    }
    let news = m.begin(Version::own());
    if m != was {
        let _ = std::fs::create_dir_all(state_dir()).and_then(|_| store::save(&memory(), &m));
    }
    news
}
/// It has been up for a while.
pub fn proved() {
    let mut m: Memory = store::load(&memory());
    if !m.trying.is_empty() {
        (m.trying, m.tries) = (String::new(), 0);
        let _ = store::save(&memory(), &m);
    }
    let _ = std::fs::remove_file(before());
    if let Some(all) = data_dir().parent() {
        renew_icon(&all.join("icons/hicolor/scalable/apps/hyprisle.svg"));
    }
}
/// An update brings only the program, so the icon beside it comes from in here. The installer has put it there. If it is
/// gone, or somebody has another one, it stays that way.
fn renew_icon(at: &Path) {
    const ICON: &str = include_str!("../../packaging/hyprisle.svg");
    const OURS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><defs><linearGradient id="g""#;
    let own_file = at.symlink_metadata().is_ok_and(|m| m.is_file());
    if own_file && std::fs::read_to_string(at).is_ok_and(|old| old != ICON && old.starts_with(OURS)) {
        let _ = store::write_atomic(at, ICON.as_bytes());
    }
}
/// Whether somebody should hear about this version. Only once.
pub fn tell(v: Version) -> bool {
    let mut m: Memory = store::load(&memory());
    let new = m.tell(v);
    if new {
        let _ = std::fs::create_dir_all(state_dir()).and_then(|_| store::save(&memory(), &m));
    }
    new
}
/// Whether this version was here already and had to go again.
pub fn failed(v: Version) -> bool {
    store::load::<Memory>(&memory()).failed_before == v.to_string()
}
/// The file at this place takes over from us, with our number, so for systemd nothing has ended. It only comes back if that
/// did not work. `open`: a panel to show again.
pub fn start_again(exe: &Path, open: Option<&str>) {
    use std::os::unix::process::CommandExt;
    let mut c = Command::new(exe);
    if let Some(p) = open {
        c.env("HYPRISLE_OPEN", p);
    }
    eprintln!("hyprisle: {}: {}", exe.display(), c.exec());
}

/// A copy that is there as a whole or not at all, also while the file it replaces is running.
fn put(from: &Path, to: &Path) -> std::io::Result<()> {
    let beside = to.with_file_name(".hyprisle.copy");
    std::fs::copy(from, &beside)?;
    std::fs::set_permissions(&beside, std::fs::Permissions::from_mode(0o755))?;
    std::fs::rename(&beside, to)
}

pub fn watch(mut on: bool, exe: PathBuf, post: Post) -> Sender<Ask> {
    let (tx, rx) = channel::<Ask>();
    thread("update", move || {
        let mut wait = FIRST;
        loop {
            let told = match rx.recv_timeout(wait) {
                Ok(Ask::Watch(w)) => {
                    // Soon, if somebody has just switched it on.
                    wait = if w && !on { FIRST } else { AGAIN };
                    on = w;
                    continue;
                }
                Ok(Ask::Install(r)) => match install(&r, &exe, &post) {
                    Ok(()) => Told::Ready,
                    Err(e) => Told::Failed(e),
                },
                Ok(Ask::Look) => {
                    let _ = post.send(Msg::Update(Told::Looking));
                    look()
                }
                Err(RecvTimeoutError::Timeout) if on && trouble(&exe).is_none() => look(),
                Err(RecvTimeoutError::Timeout) => {
                    wait = AGAIN;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            wait = AGAIN;
            if post.send(Msg::Update(told)).is_err() {
                return;
            }
        }
    });
    tx
}
fn look() -> Told {
    let Some(repo) = repo() else { return Told::Found(None) };
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let answer =
        run::ask(&["curl", "-sS", "--max-time", "25", "--max-filesize", "4000000", "--proto", "=https", "-A", "hyprisle", "-H", "Accept: application/vnd.github+json", "-w", "\n%{http_code}", &url]);
    match answer.as_deref().and_then(|a| a.rsplit_once('\n')) {
        Some((json, "200")) => Told::Found(release::read(json, repo)),
        // Nothing has been released yet.
        Some((_, "404")) => Told::Found(None),
        _ => Told::Silence,
    }
}
fn install(r: &Release, exe: &Path, post: &Post) -> Result<(), String> {
    let cannot = |e: std::io::Error| format!("{} {e}", tr("Hyprisle cannot change its own file:"));
    let new = exe.with_file_name(".hyprisle.new");
    // Whether this folder is ours to write to, before anything is fetched.
    std::fs::File::create(&new).map_err(cannot)?;
    let done = fetch(r, &new, post).and_then(|_| try_out(r, &new)).and_then(|_| {
        std::fs::create_dir_all(state_dir()).and_then(|_| put(exe, &before())).map_err(cannot)?;
        let mut m: Memory = store::load(&memory());
        (m.trying, m.tries) = (r.version.to_string(), 0);
        store::save(&memory(), &m).map_err(cannot)?;
        std::fs::rename(&new, exe).map_err(cannot)
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    done
}
fn fetch(r: &Release, to: &Path, post: &Post) -> Result<(), String> {
    let _ = post.send(Msg::Update(Told::Fetching(0.0)));
    let most = LARGEST.to_string();
    let mut c = Command::new("curl");
    c.args(["-fsSL", "--retry", "2", "--connect-timeout", "20", "--max-time", "1200", "--proto", "=https", "--proto-redir", "=https", "--max-filesize", &most, "-A", "hyprisle", "-o"]);
    let mut p = c.arg(to).arg(&r.url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("curl: {e}"))?;
    let mut told = 0.0;
    let end = loop {
        match p.try_wait() {
            Ok(Some(s)) => break s.success(),
            Err(_) => break false,
            Ok(None) => {}
        }
        let part = to.metadata().map_or(0.0, |m| m.len() as f32 / r.size as f32).min(1.0);
        if part >= told + 0.02 {
            told = part;
            let _ = post.send(Msg::Update(Told::Fetching(part)));
        }
        std::thread::sleep(Duration::from_millis(120));
    };
    if !end {
        return Err(tr("The new version could not be fetched").into());
    }
    let sum = run::ask(&["sha256sum", &to.to_string_lossy()]).unwrap_or_default();
    if to.metadata().map_or(0, |m| m.len()) != r.size || sum.trim_start_matches('\\').get(..64) != Some(r.sum.as_str()) {
        return Err(tr("What arrived is not what was published").into());
    }
    Ok(())
}
/// It says which version it is, if it starts at all.
fn try_out(r: &Release, new: &Path) -> Result<(), String> {
    let no = || tr("The new version does not start on this computer").to_string();
    std::fs::set_permissions(new, std::fs::Permissions::from_mode(0o755)).map_err(|_| no())?;
    let mut p = Command::new(new).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_| no())?;
    let since = Instant::now();
    while p.try_wait().ok().flatten().is_none() {
        if since.elapsed() > Duration::from_secs(10) {
            let _ = p.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let out = p.wait_with_output().map_err(|_| no())?;
    let said = String::from_utf8_lossy(&out.stdout);
    (out.status.success() && said.trim() == format!("{} {}", crate::logic::APP, r.version)).then_some(()).ok_or_else(no)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release(v: Version) -> Release {
        Release { version: v, notes: vec![], url: String::new(), size: 0, sum: String::new(), page: String::new() }
    }
    fn script(name: &str, text: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("hyprisle-{name}-{}", std::process::id()));
        std::fs::write(&p, text).unwrap();
        p
    }
    /// Only an icon of ours becomes the new one.
    #[test]
    fn an_update_brings_its_icon() {
        let new = include_str!("../../packaging/hyprisle.svg");
        let old = new.replace("#26302d", "#1b2060");
        assert_ne!(old, new);
        for (there, then) in [(old.as_str(), new), (new, new), ("<svg>of somebody</svg>", "<svg>of somebody</svg>")] {
            let p = script("icon", there);
            renew_icon(&p);
            assert_eq!(std::fs::read_to_string(&p).unwrap(), then);
            std::fs::remove_file(&p).unwrap();
            renew_icon(&p);
            assert!(!p.exists());
        }
    }
    /// Something that is not the program, or another version of it than it should be, is not let in.
    #[test]
    fn only_what_starts_and_says_the_right_thing() {
        let right = script("right", "#!/bin/sh\necho Hyprisle 9.9.9\n");
        assert_eq!(try_out(&release(Version(9, 9, 9)), &right), Ok(()));
        assert!(try_out(&release(Version(9, 9, 8)), &right).is_err());
        let wrong = script("wrong", "this is no program");
        assert!(try_out(&release(Version(9, 9, 9)), &wrong).is_err());
        let ends = script("ends", "#!/bin/sh\necho Hyprisle 9.9.9\nexit 1\n");
        assert!(try_out(&release(Version(9, 9, 9)), &ends).is_err());
        for p in [right, wrong, ends] {
            std::fs::remove_file(p).unwrap();
        }
    }
    #[test]
    fn a_copy_replaces_a_file_in_one_step() {
        let dir = std::env::temp_dir().join(format!("hyprisle-put-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::write(&a, "new").unwrap();
        std::fs::write(&b, "old").unwrap();
        put(&a, &b).unwrap();
        assert_eq!((std::fs::read_to_string(&b).unwrap().as_str(), std::fs::read_dir(&dir).unwrap().count()), ("new", 2));
        assert!(put(&dir.join("none"), &b).is_err() && std::fs::read_to_string(&b).unwrap() == "new");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn some_copies_leave_it_to_others() {
        if repo().is_some() {
            assert!(trouble(Path::new("/usr/bin/hyprisle")).is_some() && trouble(Path::new("/x/target/release/hyprisle")).is_some());
            assert_eq!(trouble(Path::new("/x/.local/bin/hyprisle")), None);
        } else {
            assert!(trouble(Path::new("/x/.local/bin/hyprisle")).is_some());
        }
    }
}
