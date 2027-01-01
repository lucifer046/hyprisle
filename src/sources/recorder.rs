//! Whether the screen is recorded. Omarchy's recorder takes the picture from the graphics driver, so Hyprland does not know of it. But
//! Omarchy writes down which process it is, and the kernel says when that one ends.
use super::{thread, Msg, Post};
use inotify::{Inotify, WatchMask};
use std::path::{Path, PathBuf};
use std::time::Duration;

const FILE: &str = "omarchy-screenrecord-pid";

pub fn watch(post: Post) {
    thread("recorder", move || {
        let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) else { return };
        let Ok(mut i) = Inotify::init() else { return };
        // The file comes and goes, so the folder is what can be watched.
        if i.watches().add(&dir, WatchMask::MOVED_TO | WatchMask::CLOSE_WRITE).is_err() {
            return;
        }
        let mut buffer = [0u8; 4096];
        loop {
            if let Some((pid, since)) = running(&dir.join(FILE)) {
                if post.send(Msg::Recording(Some(since))).is_err() {
                    return;
                }
                ends(pid);
                let _ = post.send(Msg::Recording(None));
            }
            // What was written meanwhile is still told here, so the next recording is not missed.
            loop {
                let Ok(mut all) = i.read_events_blocking(&mut buffer) else { return };
                if all.any(|e| e.name.is_some_and(|n| n == FILE)) {
                    break;
                }
            }
        }
    });
}
/// The recorder, and for how long it has been at it. The file may be left from one that has ended.
fn running(file: &Path) -> Option<(i32, Duration)> {
    let pid: i32 = std::fs::read_to_string(file).ok()?.trim().parse().ok().filter(|p| *p > 1)?;
    let program = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    let since = file.metadata().ok()?.modified().ok()?.elapsed().unwrap_or_default();
    records(&program).then_some((pid, since))
}
fn records(program: &Path) -> bool {
    let name = program.file_name().unwrap_or_default().to_string_lossy();
    // After an update the kernel adds that the file is gone.
    ["gpu-screen-recorder", "wf-recorder"].contains(&name.trim_end_matches(" (deleted)"))
}
/// Sleep until this process has ended.
fn ends(pid: i32) {
    // SAFETY: both calls only get numbers and a place on our own stack, and the handle is closed once.
    unsafe {
        let handle = libc::syscall(libc::SYS_pidfd_open, pid, 0) as i32;
        if handle < 0 {
            return;
        }
        let mut wait = libc::pollfd { fd: handle, events: libc::POLLIN, revents: 0 };
        while libc::poll(&mut wait, 1, -1) < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {}
        libc::close(handle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_recorder_counts() {
        assert!(records(Path::new("/usr/bin/gpu-screen-recorder")) && records(Path::new("/usr/bin/wf-recorder (deleted)")));
        assert!(!records(Path::new("/usr/bin/bash")) && !records(Path::new("/")));
        let file = std::env::temp_dir().join(format!("hyprisle-recorder-{}", std::process::id()));
        // The number of a process that has nothing to do with it, as when the file was left behind.
        for text in [std::process::id().to_string(), "0".into(), "-1".into(), "no number".into()] {
            std::fs::write(&file, text).unwrap();
            assert!(running(&file).is_none());
        }
        let _ = std::fs::remove_file(&file);
        assert!(running(&file).is_none());
    }
    #[test]
    fn it_waits_for_the_end() {
        let mut p = std::process::Command::new("sleep").arg("0.3").spawn().unwrap();
        let from = std::time::Instant::now();
        ends(p.id() as i32);
        assert!(from.elapsed() > Duration::from_millis(200));
        p.wait().unwrap();
        ends(p.id() as i32);
    }
}
