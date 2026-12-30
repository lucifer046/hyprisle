//! How bright the screen is. The kernel says when that changes, whoever changed it.
use super::{thread, Msg, Post};
use std::os::fd::AsRawFd;
use std::path::PathBuf;

fn screen() -> Option<PathBuf> {
    let mut all: Vec<_> = std::fs::read_dir("/sys/class/backlight").ok()?.flatten().map(|e| e.path()).collect();
    // With two graphics chips there are two, and only one hangs on a screen that is there. Apart from that, drivers of the
    // chip itself know best; `raw` comes after `firmware` and `platform` in the alphabet.
    let on = |p: &PathBuf| std::fs::canonicalize(p).ok().and_then(|p| std::fs::read_to_string(p.parent()?.join("status")).ok()).is_some_and(|s| s.trim() == "connected");
    all.sort_by_key(|p| (on(p), std::fs::read_to_string(p.join("type")).unwrap_or_default()));
    all.pop()
}
fn read(p: &std::path::Path) -> Option<f32> {
    let n = |name| std::fs::read_to_string(p.join(name)).ok()?.trim().parse::<f32>().ok();
    let (now, most) = (n("brightness")?, n("max_brightness")?);
    (most > 0.0).then(|| (now / most).clamp(0.0, 1.0))
}

/// Set it, for the slider.
pub fn set(v: f32) {
    if let Some(name) = screen().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())) {
        super::run::ask(&["brightnessctl", "-q", "-d", &name, "set", &format!("{:.0}%", (v * 100.0).clamp(1.0, 100.0))]);
    }
}
pub fn watch(post: Post) {
    thread("brightness", move || {
        let Some(p) = screen() else { return };
        let Some(socket) = udev::MonitorBuilder::new().and_then(|b| b.match_subsystem("backlight")).and_then(|b| b.listen()).ok() else { return };
        let mut last = read(&p);
        if let Some(v) = last {
            let _ = post.send(Msg::Brightness(v, false));
        }
        loop {
            let mut fd = libc::pollfd { fd: socket.as_raw_fd(), events: libc::POLLIN, revents: 0 };
            // SAFETY: one descriptor that is open as long as the socket lives.
            if unsafe { libc::poll(&mut fd, 1, -1) } < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return;
            }
            if socket.iter().count() == 0 {
                continue;
            }
            let now = read(&p);
            if let Some(v) = now.filter(|_| now != last) {
                last = now;
                if post.send(Msg::Brightness(v, true)).is_err() {
                    return;
                }
            }
        }
    });
}
