//! Other programs: started, waited for, and never in the way of what is on the screen.
use super::thread;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

/// Start it and forget it.
pub fn go(args: Vec<String>) {
    thread("run", move || {
        if let Some((name, rest)) = args.split_first() {
            if let Err(e) = Command::new(name).args(rest).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status() {
                eprintln!("hyprisle: {name}: {e}");
            }
        }
    });
}
/// What it says, if it went well.
pub fn ask(args: &[&str]) -> Option<String> {
    let (name, rest) = args.split_first()?;
    let o = Command::new(name).args(rest).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}
/// The same for something that wants to read a line first.
pub fn tell(args: &[&str], line: &str) -> Option<String> {
    let (name, rest) = args.split_first()?;
    let mut c = Command::new(name).args(rest).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    // It may be gone already, and then its answer says so.
    let _ = c.stdin.take()?.write_all(format!("{line}\n").as_bytes());
    let o = c.wait_with_output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}
pub fn exists(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
}
pub fn words(all: &[&str]) -> Vec<String> {
    all.iter().map(|s| s.to_string()).collect()
}

/// For a slider: many values come, and only the last one of them matters.
pub fn latest<T: Send + 'static>(name: &str, how: impl Fn(T) + Send + 'static) -> Sender<T> {
    let (tx, rx) = std::sync::mpsc::channel::<T>();
    thread(name, move || {
        while let Ok(mut v) = rx.recv() {
            while let Ok(next) = rx.try_recv() {
                v = next;
            }
            how(v);
        }
    });
    tx
}
