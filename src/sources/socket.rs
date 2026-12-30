//! Commands from a terminal or a shortcut: `hyprisle toggle` talks to the Hyprisle that runs.
use super::{thread, Msg, Post};
use crate::config::socket;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::Duration;

/// The answer, or `None` if no Hyprisle runs.
pub fn ask(words: &[String]) -> Option<String> {
    let mut s = UnixStream::connect(socket()).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let clean: Vec<_> = words.iter().map(|w| w.replace(['\n', '\t'], " ")).collect();
    writeln!(s, "{}", clean.join("\t")).ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    Some(out)
}

/// The menu of Omarchy is by far the longest that comes: every program there is.
const MOST: u64 = 2 << 20;

/// Only call this when `ask` got no answer: what is left there then belongs to nobody.
pub fn listen(post: Post) -> std::io::Result<()> {
    let _ = std::fs::remove_file(socket());
    // It lies in a folder that only its user may enter.
    let l = UnixListener::bind(socket())?;
    thread("socket", move || {
        for s in l.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
            let mut line = String::new();
            if BufReader::new((&s).take(MOST)).read_line(&mut line).is_err() {
                continue;
            }
            let (tx, rx) = std::sync::mpsc::channel();
            if post.send(Msg::Say(line.trim_end().split('\t').map(String::from).collect(), tx)).is_err() {
                return;
            }
            let _ = (&s).write_all(rx.recv_timeout(Duration::from_secs(2)).unwrap_or_default().as_bytes());
        }
    });
    Ok(())
}
