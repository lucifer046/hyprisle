//! Springs that can be interrupted at any moment without a jump, and the motion
//! tokens the shell is built from. No OS code.

use std::time::{Duration, Instant};

/// A mass-1 spring. `omega` is the undamped angular frequency in rad/s, `zeta` the damping ratio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub omega: f32,
    pub zeta: f32,
}

impl Spring {
    pub const fn new(omega: f32, zeta: f32) -> Self {
        Self { omega, zeta }
    }

    /// Position and velocity `t` seconds after starting at `x0` with velocity `v0`.
    pub fn sample(&self, x0: f32, v0: f32, target: f32, t: f32) -> (f32, f32) {
        let (w, z, d) = (self.omega, self.zeta, x0 - target);
        if t <= 0.0 {
            return (x0, v0);
        }
        if (z - 1.0).abs() < 1e-3 {
            let c = v0 + w * d;
            let e = (-w * t).exp();
            return (target + (d + c * t) * e, (c - w * (d + c * t)) * e);
        }
        if z < 1.0 {
            let wd = w * (1.0 - z * z).sqrt();
            let e = (-z * w * t).exp();
            let b = (v0 + z * w * d) / wd;
            let (s, c) = (wd * t).sin_cos();
            let x = e * (d * c + b * s);
            let v = -z * w * x + e * wd * (b * c - d * s);
            return (target + x, v);
        }
        let q = w * (z * z - 1.0).sqrt();
        let (r1, r2) = (-z * w + q, -z * w - q);
        let c2 = (v0 - r1 * d) / (r2 - r1);
        let c1 = d - c2;
        let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
        (target + c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
    }

    /// Time until the envelope is within `eps` of the travelled distance.
    pub fn settle(&self, eps: f32) -> f32 {
        let decay = if self.zeta <= 1.0 { self.zeta * self.omega } else { self.omega * (self.zeta - (self.zeta * self.zeta - 1.0).sqrt()) };
        -eps.ln() / decay
    }
}

/// A value on a spring. Mirrors what the compositor runs, so a new target can start
/// from the exact position and velocity on screen.
#[derive(Clone, Copy, Debug)]
pub struct Animated {
    pub spring: Spring,
    from: f32,
    velocity: f32,
    target: f32,
    start: Instant,
    instant: bool,
    coast: Option<Coast>,
}

/// Rolling on after the fingers have let go: the curve of Chromium, so that a list here goes as far as a page there.
#[derive(Clone, Copy, Debug)]
struct Coast {
    ratio: f32,
    /// Where on the curve it begins.
    since: f32,
}
impl Coast {
    const FAR: f32 = 5707.62;
    const DRAG: f32 = 172.0;
    const FADE: f32 = 3.7;
    fn way(t: f32) -> f32 {
        Self::FAR * (1.0 - (-Self::FADE * t).exp()) - Self::DRAG * t
    }
    fn speed(t: f32) -> f32 {
        Self::FAR * Self::FADE * (-Self::FADE * t).exp() - Self::DRAG
    }
    /// When it has slowed down to this.
    fn when(speed: f32) -> f32 {
        -((speed + Self::DRAG) / (Self::FAR * Self::FADE)).ln() / Self::FADE
    }
}

impl Animated {
    pub fn new(value: f32) -> Self {
        Self { spring: Spring::new(15.0, 1.0), from: value, velocity: 0.0, target: value, start: Instant::now(), instant: true, coast: None }
    }
    pub fn target(&self) -> f32 {
        self.target
    }
    pub fn at(&self, now: Instant) -> (f32, f32) {
        if self.instant {
            return (self.target, 0.0);
        }
        let t = now.saturating_duration_since(self.start).as_secs_f32();
        if let Some(c) = self.coast {
            let t = c.since + t;
            let x = self.from + c.ratio * (Coast::way(t) - Coast::way(c.since));
            let there = t >= Coast::when(0.0) || (self.target - x) * c.ratio <= 0.0;
            return if there { (self.target, 0.0) } else { (x, c.ratio * Coast::speed(t)) };
        }
        if t > self.spring.settle(0.0005) {
            return (self.target, 0.0);
        }
        self.spring.sample(self.from, self.velocity, self.target, t)
    }
    pub fn value(&self, now: Instant) -> f32 {
        self.at(now).0
    }
    pub fn settled(&self, now: Instant) -> bool {
        match self.coast {
            Some(_) => self.at(now) == (self.target, 0.0),
            None => self.instant || now.saturating_duration_since(self.start).as_secs_f32() > self.spring.settle(0.0005),
        }
    }
    /// Go on with this many units in a second, slower and slower, and not beyond the ends.
    pub fn coast(&mut self, now: Instant, speed: f32, ends: (f32, f32)) {
        let from = self.value(now);
        self.set(from);
        if speed.abs() < 1.0 {
            return;
        }
        let begin = speed.abs().min(Coast::speed(0.0));
        let c = Coast { ratio: speed / begin, since: Coast::when(begin) };
        let to = from + c.ratio * (Coast::way(Coast::when(0.0)) - Coast::way(c.since));
        *self = Self { target: to.clamp(ends.0, ends.1), start: now, instant: false, coast: Some(c), ..*self };
    }
    pub fn coasting(&self) -> bool {
        self.coast.is_some()
    }
    pub fn set(&mut self, value: f32) {
        *self = Self { target: value, from: value, velocity: 0.0, instant: true, coast: None, ..*self };
    }
    /// Be this fast from now on, and come back to the same place.
    pub fn push(&mut self, now: Instant, speed: f32, spring: Spring) {
        let (x, v) = self.at(now);
        *self = Self { spring, from: x, velocity: v.max(speed), start: now, instant: false, coast: None, ..*self };
    }
    /// Head for `target`, keeping position and velocity. Returns the starting velocity.
    pub fn go(&mut self, now: Instant, target: f32, spring: Option<Spring>) -> f32 {
        let Some(spring) = spring else {
            self.set(target);
            return 0.0;
        };
        let (x, v) = self.at(now);
        *self = Self { spring, from: x, velocity: v, target, start: now, instant: (x - target).abs() < 1e-4 && v.abs() < 1e-3, coast: None };
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Style {
    #[default]
    Springy,
    Calm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Speed {
    Relaxed,
    #[default]
    Normal,
    Snappy,
}

/// Every duration and spring in the shell comes from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Motion {
    pub style: Style,
    pub speed: Speed,
    /// No animations are wanted: everything arrives at once.
    pub reduced: bool,
}

impl Motion {
    fn k(&self) -> f32 {
        match self.speed {
            Speed::Relaxed => 0.72,
            Speed::Normal => 1.0,
            Speed::Snappy => 1.4,
        }
    }
    fn spring(&self, omega: f32, zeta: f32) -> Option<Spring> {
        if self.reduced {
            return None;
        }
        let zeta = if self.style == Style::Calm { 1.0 } else { zeta };
        Some(Spring::new(omega * self.k(), zeta))
    }
    fn time(&self, ms: f32) -> Duration {
        if self.reduced {
            Duration::ZERO
        } else {
            Duration::from_secs_f32(ms / 1000.0 / self.k())
        }
    }
    /// The pill growing into a panel, an island opening.
    pub fn panel(&self) -> Option<Spring> {
        self.spring(15.0, 0.78)
    }
    /// Shrinking back never overshoots: a bounce on the way out reads as a glitch. Neither does what comes out by itself: it comes
    /// often, and somebody wants to read it.
    pub fn retreat(&self) -> Option<Spring> {
        self.spring(19.0, 1.0)
    }
    /// Selection rings, dragged things finding their place, icon magnification.
    pub fn follow(&self) -> Option<Spring> {
        self.spring(22.0, 0.82)
    }
    /// A step of the wheel. As quick as in a browser whatever the speed of the rest, and it never swings back.
    pub fn scroll(&self) -> Option<Spring> {
        (!self.reduced).then_some(Spring::new(22.0, 1.0))
    }
    /// Something that nobody needs any more goes without being noticed.
    pub fn fade(&self) -> Option<Spring> {
        self.spring(6.0, 1.0)
    }
    pub fn content_in(&self) -> Duration {
        self.time(150.0)
    }
    pub fn content_out(&self) -> Duration {
        self.time(80.0)
    }
    /// Something small that was let go, or has just appeared.
    pub fn bounce(&self) -> Option<Spring> {
        self.spring(25.0, 0.42)
    }
    /// One hop of an icon, from the ground to the ground.
    pub fn hop(&self) -> Duration {
        if self.style == Style::Calm {
            Duration::ZERO
        } else {
            self.time(520.0)
        }
    }
    /// Light spreading from a click.
    pub fn bloom(&self) -> Duration {
        self.time(420.0)
    }
    /// Hover and press feedback drawn by the app itself.
    pub fn feedback(&self) -> Option<Spring> {
        self.spring(32.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn velocity_is_the_derivative() {
        for z in [0.5, 0.8, 1.0, 1.6] {
            let s = Spring::new(12.0, z);
            let h = 1e-3;
            for t in [0.05f32, 0.2, 0.5] {
                let d = (s.sample(3.0, -4.0, 8.0, t + h).0 - s.sample(3.0, -4.0, 8.0, t - h).0) / (2.0 * h);
                assert!((d - s.sample(3.0, -4.0, 8.0, t).1).abs() < 0.05, "zeta {z} t {t}");
            }
        }
    }

    #[test]
    fn interrupting_does_not_jump() {
        let t0 = Instant::now();
        let mut a = Animated::new(0.0);
        a.go(t0, 100.0, Some(Spring::new(15.0, 0.75)));
        let mid = t0 + Duration::from_millis(90);
        let (x, v) = a.at(mid);
        a.go(mid, 20.0, Some(Spring::new(19.0, 1.0)));
        let (x2, v2) = a.at(mid);
        assert!((x - x2).abs() < 1e-3 && (v - v2).abs() < 1e-2 && v > 0.0);
    }

    #[test]
    fn it_coasts_like_a_page_and_stops_at_the_end() {
        let t0 = Instant::now();
        let after = |s: f32| t0 + Duration::from_secs_f32(s);
        let mut a = Animated::new(0.0);
        a.coast(t0, 2000.0, (0.0, 9000.0));
        // What the formula of Chromium gives for this speed.
        assert!((a.target() - 422.7).abs() < 1.0, "{}", a.target());
        assert!((a.at(t0).1 - 2000.0).abs() < 2.0 && !a.settled(after(0.3)));
        assert!(a.value(after(0.1)) > 150.0 && a.value(after(0.2)) > a.value(after(0.1)));
        assert!(a.settled(after(2.0)) && a.value(after(2.0)) == a.target());
        a.coast(after(2.0), -9000.0, (0.0, 9000.0));
        assert_eq!((a.target(), a.value(after(4.0))), (0.0, 0.0));
        a.set(5.0);
        assert!(!a.coasting() && a.settled(t0));
    }

    #[test]
    fn reduced_motion_is_instant() {
        let m = Motion { reduced: true, ..Default::default() };
        assert!(m.panel().is_none() && m.content_in().is_zero());
        let mut a = Animated::new(0.0);
        a.go(Instant::now(), 5.0, m.panel());
        assert_eq!(a.value(Instant::now()), 5.0);
    }
}
