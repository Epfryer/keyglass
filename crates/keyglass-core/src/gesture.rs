//! Input gestures, pure and unit-tested (the Windows hooks just feed events in).
//! - `StarDetector`: drawing a 5-point star with the mouse (no button needed).
//! - `DoubleTap`: tapping Ctrl twice quickly on its own.

use std::collections::VecDeque;

const WINDOW_MS: u64 = 2000; // the whole star must be drawn within this time
const SPACING: f64 = 8.0; // resample distance in px
const CORNER_DEG: f64 = 100.0; // heading change that counts as a corner
const MIN_TURN_DEG: f64 = 110.0; // pentagram turns are ~144 deg
const MAX_TURN_DEG: f64 = 175.0; // ~180 is a back-and-forth scribble, not a star
const MIN_SIZE: f64 = 80.0; // px, bounding-box diagonal
const COOLDOWN_MS: u64 = 1000;

#[derive(Clone, Copy, Debug)]
struct P {
    x: f64,
    y: f64,
    t: u64,
}

#[derive(Default)]
pub struct StarDetector {
    raw: VecDeque<P>,
    cooldown_until: u64,
}

impl StarDetector {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forget the current path (a mouse button went down).
    pub fn reset(&mut self) {
        self.raw.clear();
    }

    /// Feed one mouse position (screen px, time in ms). Returns true when a star was just completed.
    pub fn push(&mut self, x: f64, y: f64, t: u64) -> bool {
        if let Some(last) = self.raw.back() {
            if (last.x - x).hypot(last.y - y) < 3.0 {
                return false; // ignore jitter
            }
        }
        self.raw.push_back(P { x, y, t });
        while self.raw.front().is_some_and(|p| t.saturating_sub(p.t) > WINDOW_MS) {
            self.raw.pop_front();
        }
        if t < self.cooldown_until || self.raw.len() < 10 {
            return false;
        }
        if detect(&self.raw) {
            self.raw.clear();
            self.cooldown_until = t + COOLDOWN_MS;
            return true;
        }
        false
    }
}

/// Points every SPACING px along the path.
fn resample(raw: &VecDeque<P>) -> Vec<P> {
    let mut out = vec![raw[0]];
    let mut prev = raw[0];
    let mut carry = 0.0;
    for &p in raw.iter().skip(1) {
        let seg = (p.x - prev.x).hypot(p.y - prev.y);
        let mut d = SPACING - carry;
        while d <= seg {
            let f = d / seg;
            out.push(P {
                x: prev.x + (p.x - prev.x) * f,
                y: prev.y + (p.y - prev.y) * f,
                t: prev.t + ((p.t - prev.t) as f64 * f) as u64,
            });
            d += SPACING;
        }
        carry = seg - (d - SPACING);
        prev = p;
    }
    let last = *raw.back().unwrap();
    if out.last().map(|o| (o.x - last.x).hypot(o.y - last.y) > 1.0).unwrap_or(true) {
        out.push(last);
    }
    out
}

fn wrap_deg(a: f64) -> f64 {
    let mut a = a % 360.0;
    if a > 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    a
}

fn detect(raw: &VecDeque<P>) -> bool {
    let r = resample(raw);
    if r.len() < 12 {
        return false;
    }
    let h: Vec<f64> = r.windows(2).map(|w| (w[1].y - w[0].y).atan2(w[1].x - w[0].x).to_degrees()).collect();
    // turn at segment i = heading change across a 3-segment span (scale independent, tolerant of rounded corners)
    let mut corners: Vec<(usize, f64)> = Vec::new(); // (point index, signed turn)
    let mut i = 2;
    while i + 1 < h.len() {
        let turn = wrap_deg(h[i + 1] - h[i - 2]);
        if turn.abs() > CORNER_DEG {
            // non-max suppression over this run of candidates
            let mut best = (i, turn);
            let mut j = i + 1;
            while j + 1 < h.len() {
                let tj = wrap_deg(h[j + 1] - h[j - 2]);
                if tj.abs() <= CORNER_DEG {
                    break;
                }
                if tj.abs() > best.1.abs() {
                    best = (j, tj);
                }
                j += 1;
            }
            corners.push((best.0, best.1));
            i = j + 1;
        } else {
            i += 1;
        }
    }
    if corners.len() < 4 {
        return false;
    }
    // A star = the last 4 corners, plus where it started (previous corner, or buffer start) and now.
    let last4 = &corners[corners.len() - 4..];
    let start_idx = if corners.len() > 4 { corners[corners.len() - 5].0 } else { 0 };
    let mut v: Vec<P> = vec![r[start_idx]];
    v.extend(last4.iter().map(|(i, _)| r[*i]));
    v.push(*r.last().unwrap());

    let (minx, maxx) = v.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.x), a.1.max(p.x)));
    let (miny, maxy) = v.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y)));
    let diag = (maxx - minx).hypot(maxy - miny);
    if diag < MIN_SIZE {
        return false;
    }
    let lens: Vec<f64> = v.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).collect();
    let (lmin, lmax) = lens.iter().fold((f64::MAX, 0.0f64), |a, &l| (a.0.min(l), a.1.max(l)));
    if lmin < 0.45 * diag || lmin < 0.5 * lmax {
        return false; // star strokes are long and similar
    }
    let closed = (v[0].x - v[5].x).hypot(v[0].y - v[5].y) <= 0.3 * diag;
    let turns_ok = last4.iter().all(|(_, t)| (MIN_TURN_DEG..=MAX_TURN_DEG).contains(&t.abs()));
    let same_dir = last4.iter().all(|(_, t)| t.signum() == last4[0].1.signum());
    let fast = v[5].t.saturating_sub(v[0].t) <= WINDOW_MS;
    closed && turns_ok && same_dir && fast
}

/// Tap Ctrl twice quickly, with nothing else pressed in between (so Ctrl+C, Ctrl+click,
/// Ctrl+Shift+... never trigger it).
#[derive(Default)]
pub struct DoubleTap {
    down_at: Option<u64>,
    clean: bool,
    last_tap: Option<u64>,
}

const TAP_MAX_MS: u64 = 300; // a tap, not a hold
const BETWEEN_MAX_MS: u64 = 400; // gap between the two taps

impl DoubleTap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ctrl went down (auto-repeat downs are ignored).
    pub fn ctrl_down(&mut self, t: u64) {
        if self.down_at.is_none() {
            self.down_at = Some(t);
            self.clean = true;
        }
    }

    /// Ctrl went up. Returns true on the second clean tap.
    pub fn ctrl_up(&mut self, t: u64) -> bool {
        let Some(d) = self.down_at.take() else { return false };
        if !self.clean || t.saturating_sub(d) > TAP_MAX_MS {
            self.last_tap = None;
            return false;
        }
        if self.last_tap.is_some_and(|lt| d.saturating_sub(lt) <= BETWEEN_MAX_MS) {
            self.last_tap = None;
            return true;
        }
        self.last_tap = Some(t);
        false
    }

    /// Any other key or mouse button: this wasn't a plain Ctrl tap.
    pub fn other_input(&mut self) {
        self.clean = false;
        self.last_tap = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feed a polyline through the detector, `ms_per_px` controls speed. Returns true if it fired.
    fn feed(d: &mut StarDetector, pts: &[(f64, f64)], t0: u64, ms_per_px: f64) -> (bool, u64) {
        let mut t = t0 as f64;
        let mut fired = false;
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let len = (b.0 - a.0).hypot(b.1 - a.1);
            let steps = (len / 5.0).ceil().max(1.0) as usize;
            for s in 1..=steps {
                let f = s as f64 / steps as f64;
                t += len / steps as f64 * ms_per_px;
                fired |= d.push(a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f, t as u64);
            }
        }
        (fired, t as u64)
    }

    fn star(cx: f64, cy: f64, r: f64, clockwise: bool) -> Vec<(f64, f64)> {
        (0..=5)
            .map(|k| {
                let a = (-90.0 + if clockwise { 144.0 } else { -144.0 } * k as f64).to_radians();
                (cx + r * a.cos(), cy + r * a.sin())
            })
            .collect()
    }

    #[test]
    fn detects_stars_of_different_sizes_and_directions() {
        for (r, cw) in [(70.0, true), (150.0, false), (300.0, true)] {
            let mut d = StarDetector::new();
            assert!(feed(&mut d, &star(500.0, 400.0, r, cw), 0, 0.8).0, "r={r} cw={cw}");
        }
    }

    #[test]
    fn detects_star_after_unrelated_movement() {
        let mut d = StarDetector::new();
        let (fired, t) = feed(&mut d, &[(100.0, 100.0), (400.0, 150.0), (380.0, 250.0)], 0, 1.0);
        assert!(!fired);
        let mut s = star(500.0, 400.0, 150.0, true);
        s.insert(0, (380.0, 250.0));
        assert!(feed(&mut d, &s, t, 0.8).0);
    }

    #[test]
    fn ignores_non_stars() {
        let shapes: Vec<(&str, Vec<(f64, f64)>)> = vec![
            ("line", vec![(0.0, 0.0), (800.0, 300.0)]),
            ("square", vec![(0.0, 0.0), (300.0, 0.0), (300.0, 300.0), (0.0, 300.0), (0.0, 0.0)]),
            (
                "zigzag",
                (0..10).map(|i| (i as f64 * 60.0, if i % 2 == 0 { 0.0 } else { 200.0 })).collect(),
            ),
            (
                "back-and-forth scribble",
                (0..10).map(|i| (if i % 2 == 0 { 0.0 } else { 300.0 }, i as f64 * 3.0)).collect(),
            ),
            (
                "circle",
                (0..=40).map(|i| {
                    let a = (i as f64 * 9.0).to_radians();
                    (300.0 + 150.0 * a.cos(), 300.0 + 150.0 * a.sin())
                }).collect(),
            ),
            ("tiny star", star(100.0, 100.0, 20.0, true)),
        ];
        for (name, pts) in shapes {
            let mut d = StarDetector::new();
            assert!(!feed(&mut d, &pts, 0, 0.8).0, "{name} should not trigger");
        }
    }

    #[test]
    fn too_slow_star_does_not_trigger() {
        let mut d = StarDetector::new();
        assert!(!feed(&mut d, &star(500.0, 400.0, 150.0, true), 0, 3.0).0); // ~4.3 s
    }

    #[test]
    fn random_cursor_wandering_does_not_trigger() {
        // deterministic pseudo-random walk, like moving around a drawing
        let mut seed: u64 = 42;
        let mut rnd = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as f64 / (1u64 << 31) as f64
        };
        let mut d = StarDetector::new();
        let (mut x, mut y, mut t) = (800.0, 500.0, 0u64);
        for _ in 0..20000 {
            x = (x + (rnd() - 0.5) * 40.0).clamp(0.0, 1900.0);
            y = (y + (rnd() - 0.5) * 40.0).clamp(0.0, 1000.0);
            t += 8;
            assert!(!d.push(x, y, t), "false positive at t={t}");
        }
    }

    #[test]
    fn cooldown_prevents_double_fire() {
        let mut d = StarDetector::new();
        let (fired, t) = feed(&mut d, &star(500.0, 400.0, 150.0, true), 0, 0.8);
        assert!(fired);
        assert!(!feed(&mut d, &star(500.0, 400.0, 150.0, true), t, 0.3).0);
    }

    #[test]
    fn double_tap_ctrl() {
        let mut k = DoubleTap::new();
        k.ctrl_down(0);
        assert!(!k.ctrl_up(80));
        k.ctrl_down(200);
        assert!(k.ctrl_up(260));
    }

    #[test]
    fn ctrl_shortcuts_and_slow_taps_do_not_trigger() {
        // Ctrl+C, then a plain tap: no trigger
        let mut k = DoubleTap::new();
        k.ctrl_down(0);
        k.other_input(); // C
        assert!(!k.ctrl_up(100));
        k.ctrl_down(200);
        assert!(!k.ctrl_up(260));
        // two taps too far apart
        let mut k = DoubleTap::new();
        k.ctrl_down(0);
        k.ctrl_up(50);
        k.ctrl_down(900);
        assert!(!k.ctrl_up(950));
        // a long hold is not a tap
        let mut k = DoubleTap::new();
        k.ctrl_down(0);
        k.ctrl_up(50);
        k.ctrl_down(200);
        assert!(!k.ctrl_up(900));
        // auto-repeat downs while holding don't reset the press time
        let mut k = DoubleTap::new();
        k.ctrl_down(0);
        k.ctrl_up(60);
        k.ctrl_down(150);
        k.ctrl_down(180);
        assert!(k.ctrl_up(210));
    }
}
