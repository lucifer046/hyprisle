//! How busy the computer is. Nobody announces this, so it is read every few seconds, from the kernel and without a program.
use std::collections::VecDeque;
use std::fs::read_to_string;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// So many loads are kept for the curves.
const KEPT: usize = 60;

#[derive(Default)]
pub struct Stats {
    pub cpu: f32,
    pub lately: VecDeque<f32>,
    pub used: u64,
    pub total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    /// In degrees Celsius.
    pub heat: Option<f32>,
    pub gpu: Option<f32>,
    pub gpu_heat: Option<f32>,
    /// Memory of the graphics chip: how much of it is used, and how much there is.
    pub video: Option<(u64, u64)>,
    pub disk_free: u64,
    pub disk_total: u64,
    /// Bytes in a second.
    pub down: f64,
    pub up: f64,
    before: Option<(u64, u64)>,
    traffic: Option<(Instant, u64, u64)>,
    heat_file: Option<Option<PathBuf>>,
}

impl Stats {
    /// `all`: also what only the panel shows.
    pub fn read(&mut self, all: bool) {
        if let Some((busy, total)) = read_to_string("/proc/stat").ok().and_then(|t| cpu(&t)) {
            if let Some((b, t)) = self.before.replace((busy, total)).filter(|b| total > b.1) {
                self.cpu = (busy.saturating_sub(b)) as f32 / (total - t) as f32;
                self.lately.push_back(self.cpu);
                self.lately.drain(..self.lately.len().saturating_sub(KEPT));
            }
        }
        let info = read_to_string("/proc/meminfo").ok();
        if let Some((used, total)) = info.as_deref().and_then(memory) {
            (self.used, self.total) = (used, total);
        }
        if let Some((used, total)) = info.as_deref().and_then(|t| room(t, "SwapTotal:", "SwapFree:")) {
            (self.swap_used, self.swap_total) = (used, total);
        }
        if !all {
            self.traffic = None;
            return;
        }
        let file = self.heat_file.get_or_insert_with(|| sensor(&["k10temp", "coretemp", "zenpower", "cpu_thermal"]));
        self.heat = file.as_ref().and_then(|p| number(p)).map(|v| v / 1000.0);
        let card = card();
        self.gpu = card.as_ref().and_then(|p| number(&p.join("gpu_busy_percent"))).map(|v| v / 100.0);
        let video = |p: &PathBuf| Some((number(&p.join("mem_info_vram_used"))? as u64, number(&p.join("mem_info_vram_total"))? as u64));
        self.video = card.as_ref().and_then(video).filter(|v| v.1 > 0);
        let heat = |p: PathBuf| std::fs::read_dir(p.join("hwmon")).ok()?.flatten().find_map(|h| number(&h.path().join("temp1_input")));
        self.gpu_heat = card.and_then(heat).map(|v| v / 1000.0);
        (self.disk_free, self.disk_total) = disk().unwrap_or_default();
        if let Some((down, up)) = read_to_string("/proc/net/dev").ok().map(|t| traffic(&t)) {
            let now = Instant::now();
            if let Some((at, d, u)) = self.traffic.replace((now, down, up)) {
                let secs = (now - at).as_secs_f64().max(0.1);
                (self.down, self.up) = (down.saturating_sub(d) as f64 / secs, up.saturating_sub(u) as f64 / secs);
            }
        }
    }
    pub fn memory(&self) -> f32 {
        if self.total > 0 {
            self.used as f32 / self.total as f32
        } else {
            0.0
        }
    }
}
fn number(p: &Path) -> Option<f32> {
    read_to_string(p).ok()?.trim().parse().ok()
}
/// Busy and all, since the start.
fn cpu(t: &str) -> Option<(u64, u64)> {
    let n: Vec<u64> = t.lines().next()?.strip_prefix("cpu ")?.split_whitespace().take(8).filter_map(|n| n.parse().ok()).collect();
    let total: u64 = n.iter().sum();
    Some((total - n.get(3)? - n.get(4)?, total))
}
fn memory(t: &str) -> Option<(u64, u64)> {
    room(t, "MemTotal:", "MemAvailable:")
}
/// How much of it is used, and how much there is.
fn room(t: &str, all: &str, free: &str) -> Option<(u64, u64)> {
    let get = |name: &str| t.lines().find_map(|l| l.strip_prefix(name))?.split_whitespace().next()?.parse::<u64>().ok();
    let total = get(all)? << 10;
    Some((total.saturating_sub(get(free)? << 10), total))
}
/// What came in and went out, over everything that leads outside.
fn traffic(t: &str) -> (u64, u64) {
    let real = |n: &str| !["lo", "docker", "veth", "br-", "virbr", "tun", "wg", "tailscale"].iter().any(|p| n.starts_with(p));
    t.lines().filter_map(|l| l.trim().split_once(':')).filter(|(n, _)| real(n)).fold((0, 0), |sum, (_, v)| {
        let n: Vec<u64> = v.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        (sum.0 + n.first().unwrap_or(&0), sum.1 + n.get(8).unwrap_or(&0))
    })
}
fn sensor(names: &[&str]) -> Option<PathBuf> {
    let all = std::fs::read_dir("/sys/class/hwmon").ok()?.flatten().map(|e| e.path());
    all.filter(|p| read_to_string(p.join("name")).is_ok_and(|n| names.contains(&n.trim()))).map(|p| p.join("temp1_input")).next()
}
/// A chip that tells how busy it is without being woken up for that.
fn card() -> Option<PathBuf> {
    std::fs::read_dir("/sys/class/drm").ok()?.flatten().map(|e| e.path().join("device")).find(|p| p.join("gpu_busy_percent").exists())
}
fn disk() -> Option<(u64, u64)> {
    // SAFETY: a path that ends with 0, and numbers the call fills in.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(c"/".as_ptr(), &mut s) == 0).then(|| (s.f_bavail * s.f_frsize, s.f_blocks * s.f_frsize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_of_the_kernel() {
        assert_eq!(cpu("cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 1"), Some((150, 1000)));
        assert_eq!(memory("MemTotal:  1000 kB\nMemFree: 1 kB\nMemAvailable: 400 kB"), Some((600 << 10, 1000 << 10)));
        let t = "Inter-|\n face |bytes\n  lo: 5 0 0 0 0 0 0 0 5 0\nwlan0: 100 1 0 0 0 0 0 0 30 0\nveth1: 9 0 0 0 0 0 0 0 9 0";
        assert_eq!(traffic(t), (100, 30));
        assert!(cpu("").is_none() && memory("").is_none());
    }
    #[test]
    fn it_reads_this_computer() {
        let mut s = Stats::default();
        s.read(true);
        assert!(s.total > 0 && s.used < s.total && s.disk_total > 0);
    }
}
