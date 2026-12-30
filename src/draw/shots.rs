//! Live pictures of windows, from Hyprland. It paints a window in its full size into memory of the graphics chip that both
//! of us can use; from there it is made small, still on the chip. One window at a time, so that a single large picture is
//! enough for all of them.
use crate::app::{App, Mine};
use crate::draw::gpu::{Big, Gpu};
use crate::panels::windows::fit;
use crate::sources::desk;
use skia_safe::Image;
use std::collections::HashMap;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::{Connection, QueueHandle};
use wayland_protocols::wp::linux_dmabuf::zv1::client::{zwp_linux_buffer_params_v1::Flags, zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1};
use wayland_protocols_hyprland::toplevel_export::v1::client::hyprland_toplevel_export_frame_v1::{Event, Flags as How, HyprlandToplevelExportFrameV1};
use wayland_protocols_hyprland::toplevel_export::v1::client::hyprland_toplevel_export_manager_v1::HyprlandToplevelExportManagerV1;

/// Each window gets a new picture this often, if there are not too many of them.
const EVERY: Duration = Duration::from_millis(66);
/// One that could not be painted is tried again after this.
const AGAIN: Duration = Duration::from_secs(1);
/// Hyprland does not paint one that takes longer than this.
const STUCK: Duration = Duration::from_millis(400);
/// How much memory the large pictures may take together, in bytes. Windows of the same size share one.
const LARGE: usize = 22 << 20;

struct Small {
    canvas: skia_safe::Surface,
    due: Instant,
}
/// What Hyprland works on.
struct Job {
    frame: HyprlandToplevelExportFrameV1,
    window: String,
    /// The place for it, in pixels.
    place: (f32, f32),
    since: Instant,
    /// The format and the size it will come in.
    comes: Option<(u32, i32, i32)>,
    upside_down: bool,
}
struct Shared {
    big: Big,
    buffer: WlBuffer,
    format: u32,
}

pub struct Shots {
    export: HyprlandToplevelExportManagerV1,
    dmabuf: ZwpLinuxDmabufV1,
    job: Option<Job>,
    /// The one used last is at the end.
    large: Vec<Shared>,
    small: HashMap<String, Small>,
    later: HashMap<String, Instant>,
    /// This graphics driver cannot do it.
    never: bool,
}

/// A window, and how much room there is for its picture.
pub type Wish = (String, (f32, f32));

/// What comes next.
#[derive(Debug, PartialEq)]
pub enum Next {
    /// Hyprland is at it.
    Busy,
    Wait(Duration),
    Nothing,
}

/// The window that waits longest, and how long it still has to.
fn turn(wanted: &[Wish], due: impl Fn(&str) -> Option<Instant>, now: Instant) -> Option<(&Wish, Duration)> {
    let wait = |w: &str| due(w).map_or(Duration::ZERO, |t| t.saturating_duration_since(now));
    // One that has no picture yet comes before all others.
    wanted.iter().min_by_key(|w| due(&w.0)).map(|w| (w, wait(&w.0)))
}
/// Hyprland wants the lower half of the address.
fn handle(address: &str) -> Option<u32> {
    u64::from_str_radix(address.trim_start_matches("0x"), 16).ok().map(|a| a as u32)
}

impl Shots {
    pub fn new(export: HyprlandToplevelExportManagerV1, dmabuf: ZwpLinuxDmabufV1) -> Shots {
        Shots { export, dmabuf, job: None, large: vec![], small: HashMap::new(), later: HashMap::new(), never: false }
    }
    /// Let Hyprland paint the next one, if it is time for it. `scale`: pixels for a unit.
    pub fn next(&mut self, wanted: &[Wish], scale: f32, qh: &QueueHandle<App>) -> Next {
        if self.never {
            return Next::Nothing;
        }
        if let Some(j) = &self.job {
            if j.since.elapsed() < STUCK {
                return Next::Busy;
            }
            self.later.insert(j.window.clone(), Instant::now() + AGAIN);
            self.drop_job();
        }
        let due = |w: &str| self.later.get(w).copied().or_else(|| self.small.get(w).map(|s| s.due));
        let Some(((window, place), wait)) = turn(wanted, due, Instant::now()) else { return Next::Nothing };
        if !wait.is_zero() {
            return Next::Wait(wait);
        }
        let Some(h) = handle(window) else { return Next::Nothing };
        desk::peeks();
        let frame = self.export.capture_toplevel(0, h, qh, Mine);
        self.job = Some(Job { frame, window: window.clone(), place: (place.0 * scale, place.1 * scale), since: Instant::now(), comes: None, upside_down: false });
        Next::Busy
    }
    /// Hyprland says something about the picture it is at. When there is a new one, it comes back with its window.
    pub fn told(&mut self, from: &HyprlandToplevelExportFrameV1, e: Event, gpu: &mut Gpu, conn: &Connection, qh: &QueueHandle<App>) -> Option<(String, Option<Image>)> {
        let job = self.job.as_mut().filter(|j| j.frame == *from)?;
        match e {
            Event::LinuxDmabuf { format, width, height } => job.comes = Some((format, width as i32, height as i32)),
            Event::Flags { flags } => job.upside_down = flags.into_result().is_ok_and(|f| f.contains(How::YInvert)),
            Event::BufferDone => {
                let comes = job.comes;
                match comes.and_then(|(f, w, h)| self.room(f, (w, h), gpu, conn, qh)) {
                    Some(buffer) => from.copy(&buffer, 1),
                    None => {
                        self.never = true;
                        eprintln!("hyprisle: no live pictures of windows with this graphics driver");
                        self.drop_job();
                    }
                }
            }
            Event::Ready { .. } => {
                desk::peeks();
                let job = self.job.take()?;
                job.frame.destroy();
                self.later.remove(&job.window);
                return Some((job.window.clone(), self.shrink(&job, gpu)));
            }
            Event::Failed => {
                self.later.insert(job.window.clone(), Instant::now() + AGAIN);
                self.drop_job();
            }
            _ => {}
        }
        None
    }
    /// The window that Hyprland is at.
    pub fn at(&self) -> Option<&String> {
        self.job.as_ref().map(|j| &j.window)
    }
    fn drop_job(&mut self) {
        if let Some(j) = self.job.take() {
            j.frame.destroy();
        }
    }
    /// Memory for a picture of this size.
    fn room(&mut self, format: u32, size: (i32, i32), gpu: &mut Gpu, conn: &Connection, qh: &QueueHandle<App>) -> Option<WlBuffer> {
        if let Some(i) = self.large.iter().position(|s| s.format == format && s.big.size == size) {
            let s = self.large.remove(i);
            let buffer = s.buffer.clone();
            self.large.push(s);
            return Some(buffer);
        }
        let bytes = |s: (i32, i32)| s.0 as usize * s.1 as usize * 4;
        while !self.large.is_empty() && self.large.iter().map(|s| bytes(s.big.size)).sum::<usize>() + bytes(size) > LARGE {
            let old = self.large.remove(0);
            old.buffer.destroy();
            gpu.free(old.big);
        }
        let big = gpu.big(size, format)?;
        let params = self.dmabuf.create_params(qh, Mine);
        for (i, p) in big.planes.iter().enumerate() {
            params.add(p.fd.as_fd(), i as u32, p.offset, p.stride, (big.modifier >> 32) as u32, big.modifier as u32);
        }
        let buffer = params.create_immed(size.0, size.1, format, Flags::empty(), qh, Mine);
        params.destroy();
        let _ = conn.flush();
        self.large.push(Shared { big, buffer: buffer.clone(), format });
        Some(buffer)
    }
    fn shrink(&mut self, job: &Job, gpu: &mut Gpu) -> Option<Image> {
        let (_, w, h) = job.comes?;
        let to = fit(job.place, (w as f32, h as f32));
        // Never larger than it is.
        let to = ((to.0.round() as i32).clamp(1, w), (to.1.round() as i32).clamp(1, h));
        let from = &self.large.last()?.big;
        let small = match self.small.remove(&job.window) {
            Some(s) if (s.canvas.width(), s.canvas.height()) == to => s.canvas,
            _ => gpu.small(to)?,
        };
        let mut small = Small { canvas: small, due: Instant::now() + EVERY };
        gpu.shrink(from, job.upside_down, &mut small.canvas);
        let image = small.canvas.image_snapshot();
        self.small.insert(job.window.clone(), small);
        Some(image)
    }
    /// Nobody looks any more. The small ones may still be on their way out.
    pub fn stop(&mut self, gpu: &mut Gpu) {
        self.drop_job();
        for s in self.large.drain(..) {
            s.buffer.destroy();
            gpu.free(s.big);
        }
    }
    pub fn clear(&mut self) {
        self.small.clear();
        self.later.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everybody_gets_their_turn() {
        let now = Instant::now();
        let w: Vec<Wish> = ["a", "b", "c"].map(|n| (n.into(), (1.0, 1.0))).into();
        let at = |ms: u64| Some(now + Duration::from_millis(ms));
        let next = |due: &dyn Fn(&str) -> Option<Instant>| turn(&w, due, now).map(|(w, d)| (w.0.clone(), d.as_millis()));
        assert_eq!(next(&|n| if n == "b" { None } else { at(0) }), Some(("b".into(), 0)), "one without a picture is first");
        assert_eq!(next(&|n| at(if n == "c" { 20 } else { 50 })), Some(("c".into(), 20)));
        assert!(turn(&[], |_| None, now).is_none());
    }
    #[test]
    fn the_address_of_a_window() {
        assert_eq!((handle("0x5576d161e7b0"), handle("x")), (Some(3512854448), None));
    }
}
