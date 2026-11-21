//! Input gestures, pure and unit-tested (the Windows hooks just feed events in).
//! - `StarDetector`: drawing a 5-point star with the mouse (no button needed). Forgiving on
//!   purpose: wobbly, lopsided, not-quite-closed stars count, drawn either as one crossing
//!   line (pentagram) or as an outline. Recognition and false-alarm rates are measured by the
//!   tests below (`hand_drawn_stars_are_recognised`, `worst_case_nonstop_scribbling_rate`).
//! - `DoubleTap`: tapping Ctrl twice quickly on its own.

use std::collections::VecDeque;

const WINDOW_MS: u64 = 3000; // the whole star must be drawn within this time
const SPACING: f64 = 6.0; // resample distance in px
const MIN_SIZE: f64 = 80.0; // px, bounding-box diagonal
const MAX_SIZE: f64 = 800.0; // bigger than a hand-drawn star: that's cursor travel across the screen
const COOLDOWN_MS: u64 = 1000;
const PAUSE_RESET_MS: u64 = 400; // the cursor stopped (on a button, a point...): start over
const CHECK_EVERY_PX: f64 = 10.0; // re-check the shape after this much movement
const MAX_CANDIDATES: usize = 10; // start points tried per mouse move (keeps CPU tiny)
const MIN_DRAW_MS: u64 = 350; // nobody draws a real star faster than this; faster = flailing
const MIN_OUTLINE_SIZE: f64 = 120.0; // a 10-stroke outline needs some room

#[derive(Clone, Copy, Debug)]
struct P {
    x: f64,
    y: f64,
    t: u64,
}

type V = (f64, f64);

#[derive(Default)]
pub struct StarDetector {
    raw: VecDeque<P>,
    cooldown_until: u64,
    since_check: f64, // px moved since the last shape check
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
            if t.saturating_sub(last.t) > PAUSE_RESET_MS {
                self.raw.clear(); // a star is drawn in one go; stopping means normal work
            } else {
                self.since_check += (last.x - x).hypot(last.y - y);
            }
        }
        self.raw.push_back(P { x, y, t });
        while self.raw.front().is_some_and(|p| t.saturating_sub(p.t) > WINDOW_MS) {
            self.raw.pop_front();
        }
        if t < self.cooldown_until || self.raw.len() < 10 || self.since_check < CHECK_EVERY_PX {
            return false;
        }
        self.since_check = 0.0;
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

fn dist(a: V, b: V) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn heading(a: V, b: V) -> f64 {
    (b.1 - a.1).atan2(b.0 - a.0).to_degrees()
}

/// Signed direction change at b when going a -> b -> c.
fn turn(a: V, b: V, c: V) -> f64 {
    wrap_deg(heading(b, c) - heading(a, b))
}

fn diag(pts: &[V]) -> f64 {
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in pts {
        x0 = x0.min(p.0);
        x1 = x1.max(p.0);
        y0 = y0.min(p.1);
        y1 = y1.max(p.1);
    }
    (x1 - x0).hypot(y1 - y0)
}

/// Douglas-Peucker: the few corner points that describe the hand-drawn path.
fn corners(pts: &[V], eps: f64) -> Vec<V> {
    let n = pts.len();
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0usize, n - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let (pa, pb) = (pts[a], pts[b]);
        let len = dist(pa, pb);
        let (mut best, mut bi) = (0.0, a);
        for (i, p) in pts.iter().enumerate().take(b).skip(a + 1) {
            // a closed shape starts and ends on the same spot: measure from that spot instead
            let d = if len < 1e-6 { dist(pa, *p) } else { ((pb.0 - pa.0) * (pa.1 - p.1) - (pa.0 - p.0) * (pb.1 - pa.1)).abs() / len };
            if d > best {
                best = d;
                bi = i;
            }
        }
        if best > eps {
            keep[bi] = true;
            stack.push((a, bi));
            stack.push((bi, b));
        }
    }
    pts.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

/// Clean up a wobbly polygon: merge tiny strokes, drop near-straight "corners".
fn tidy(v: &mut Vec<V>, d: f64) {
    loop {
        let n = v.len();
        if n < 3 {
            return;
        }
        let (bi, bl) = (0..n - 1).map(|i| (i, dist(v[i], v[i + 1]))).fold((0, f64::MAX), |a, b| if b.1 < a.1 { b } else { a });
        if bl < 0.12 * d {
            if bi == 0 {
                v.remove(1);
            } else if bi == n - 2 {
                v.remove(n - 2);
            } else {
                v[bi] = ((v[bi].0 + v[bi + 1].0) / 2.0, (v[bi].1 + v[bi + 1].1) / 2.0);
                v.remove(bi + 1);
            }
            continue;
        }
        if let Some(i) = (1..n - 1).find(|&i| turn(v[i - 1], v[i], v[i + 1]).abs() < 30.0) {
            v.remove(i);
            continue;
        }
        return;
    }
}

fn crosses(a: V, b: V, c: V, d: V) -> bool {
    let o = |p: V, q: V, r: V| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

/// Number of times the drawn strokes cross each other (a drawn pentagram crosses itself 5 times).
fn crossings(v: &[V], closed: bool) -> usize {
    let s = v.len() - 1;
    let mut n = 0;
    for i in 0..s {
        for j in i + 2..s {
            if closed && i == 0 && j == s - 1 {
                continue;
            }
            if crosses(v[i], v[i + 1], v[j], v[j + 1]) {
                n += 1;
            }
        }
    }
    n
}

/// The star's points should sit all the way around its middle, roughly evenly.
fn spread_around(points: &[V], center: V) -> bool {
    let mut a: Vec<f64> = points.iter().map(|p| heading(center, *p).rem_euclid(360.0)).collect();
    a.sort_by(|x, y| x.partial_cmp(y).unwrap());
    let gaps: Vec<f64> = (0..a.len()).map(|i| if i + 1 < a.len() { a[i + 1] - a[i] } else { a[0] + 360.0 - a[i] }).collect();
    gaps.iter().all(|&g| (28.0..=165.0).contains(&g))
}

fn centroid(v: &[V]) -> V {
    let n = v.len() as f64;
    (v.iter().map(|p| p.0).sum::<f64>() / n, v.iter().map(|p| p.1).sum::<f64>() / n)
}

/// Pentagram drawn in one go: 5 long strokes, sharp turns all the same way, crossing itself.
fn is_pentagram(v: &[V], d: f64) -> bool {
    let s = v.len() - 1;
    if !(5..=6).contains(&s) || dist(v[0], v[5]) > 0.45 * d {
        return false;
    }
    let turns: Vec<f64> = (1..s).map(|i| turn(v[i - 1], v[i], v[i + 1])).collect();
    let sign = turns[0].signum();
    if !turns[..4].iter().all(|t| t.signum() == sign && (108.0..=170.0).contains(&t.abs())) {
        return false;
    }
    // a star turns ~144 deg at every point; random zig-zags are all over the place
    let mean = turns[..4].iter().map(|t| t.abs()).sum::<f64>() / 4.0;
    let spread = turns[..4].iter().map(|t| (t.abs() - mean).abs()).fold(0.0, f64::max);
    if !(122.0..=162.0).contains(&mean) || spread > 30.0 {
        return false;
    }
    // the three middle strokes are complete and about equally long (first/last may be partial)
    let lens: Vec<f64> = (1..4).map(|i| dist(v[i], v[i + 1])).collect();
    let (lmin, lmax) = lens.iter().fold((f64::MAX, 0.0f64), |a, &l| (a.0.min(l), a.1.max(l)));
    if lmin < 0.6 * lmax || lmin < 0.45 * d {
        return false;
    }
    if crossings(&v[..6], true) < 3 {
        return false;
    }
    let tips = &v[..5];
    let c = centroid(tips);
    let r: Vec<f64> = tips.iter().map(|p| dist(*p, c)).collect();
    let (rmin, rmax) = r.iter().fold((f64::MAX, 0.0f64), |a, &x| (a.0.min(x), a.1.max(x)));
    rmin >= 0.4 * rmax && spread_around(tips, c)
}

/// Star outline (the zig-zag way kids draw it): ~10 strokes alternating sharp tips and inner dents, no crossings.
fn is_outline(v: &[V], d: f64) -> bool {
    let s = v.len() - 1;
    if d < MIN_OUTLINE_SIZE || !(8..=12).contains(&s) || dist(v[0], v[s]) > 0.35 * d {
        return false;
    }
    let turns: Vec<(usize, f64)> = (1..s).map(|i| (i, turn(v[i - 1], v[i], v[i + 1]))).collect();
    let dom = turns.iter().map(|t| t.1).sum::<f64>().signum();
    let mut tips = vec![];
    let mut inner = vec![];
    for &(i, t) in &turns {
        if t.signum() == dom && (95.0..=170.0).contains(&t.abs()) {
            tips.push(i);
        } else if t.signum() != dom && (25.0..=125.0).contains(&t.abs()) {
            inner.push(i);
        } else {
            return false;
        }
    }
    // tips and dents must take turns: tip, dent, tip, dent...
    let alternates = (1..s - 1).all(|i| tips.contains(&i) != tips.contains(&(i + 1)));
    if !alternates || !(4..=5).contains(&tips.len()) || !(3..=6).contains(&inner.len()) {
        return false;
    }
    // the inner strokes of a star outline are all about the same length (first/last may be partial)
    let lens: Vec<f64> = v.windows(2).map(|w| dist(w[0], w[1])).collect();
    let mid = &lens[1..lens.len() - 1];
    let (lmin, lmax) = mid.iter().fold((f64::MAX, 0.0f64), |a, &l| (a.0.min(l), a.1.max(l)));
    if lmin < 0.4 * lmax {
        return false;
    }
    if crossings(v, true) > 1 {
        return false;
    }
    let mut tip_pts: Vec<V> = tips.iter().map(|&i| v[i]).collect();
    let c = centroid(&v[..s]);
    if tip_pts.len() == 4 {
        // the start/end point is the fifth tip (or the drawing started on a dent)
        let start_r = dist(v[0], c);
        let tip_r = tip_pts.iter().map(|p| dist(*p, c)).sum::<f64>() / 4.0;
        if start_r > 0.75 * tip_r {
            tip_pts.push(v[0]);
        }
    }
    let tr: Vec<f64> = tip_pts.iter().map(|p| dist(*p, c)).collect();
    if tr.iter().cloned().fold(f64::MAX, f64::min) < 0.6 * tr.iter().cloned().fold(0.0, f64::max) {
        return false; // the points of a star stick out about equally
    }
    let tip_r = tr.iter().sum::<f64>() / tr.len() as f64;
    let in_r = inner.iter().map(|&i| dist(v[i], c)).sum::<f64>() / inner.len() as f64;
    tip_pts.len() >= 4 && tip_r >= 1.35 * in_r && spread_around(&tip_pts, c)
}

fn looks_like_star(sub: &[V]) -> bool {
    let d = diag(sub);
    if !(MIN_SIZE..=MAX_SIZE).contains(&d) {
        return false;
    }
    let mut v = corners(sub, 0.07 * d);
    tidy(&mut v, d);
    v.len() >= 6 && (is_pentagram(&v, d) || is_outline(&v, d))
}

/// Does the path end with a star? Tries start points that come back near the current point
/// (a star ends where it began), at most MAX_CANDIDATES of them.
fn detect(raw: &VecDeque<P>) -> bool {
    let r = resample(raw);
    if r.len() < 15 {
        return false;
    }
    // light smoothing against hand tremor
    let mut pts: Vec<V> = Vec::with_capacity(r.len());
    for i in 0..r.len() {
        if i == 0 || i + 1 == r.len() {
            pts.push((r[i].x, r[i].y));
        } else {
            pts.push(((r[i - 1].x + r[i].x + r[i + 1].x) / 3.0, (r[i - 1].y + r[i].y + r[i + 1].y) / 3.0));
        }
    }
    let end = pts.len() - 1;
    let e = pts[end];
    let (mut x0, mut x1, mut y0, mut y1) = (e.0, e.0, e.1, e.1);
    let mut len = 0.0;
    // (how close the start is to the current point, relative to size; start index)
    let mut cands: Vec<(f64, usize)> = Vec::new();
    for s in (0..end).rev() {
        len += dist(pts[s], pts[s + 1]);
        let p = pts[s];
        x0 = x0.min(p.0);
        x1 = x1.max(p.0);
        y0 = y0.min(p.1);
        y1 = y1.max(p.1);
        let d = (x1 - x0).hypot(y1 - y0);
        if d < MIN_SIZE {
            continue;
        }
        let ratio = len / d;
        if ratio > 8.0 || d > MAX_SIZE {
            break;
        }
        let gap = dist(p, e) / d;
        if ratio >= 2.0 && gap <= 0.45 && r[end].t.saturating_sub(r[s].t) >= MIN_DRAW_MS {
            cands.push((gap, s));
        }
    }
    cands.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut tried: Vec<usize> = Vec::new();
    for &(_, s) in &cands {
        if tried.iter().any(|&t| t.abs_diff(s) < 4) {
            continue;
        }
        tried.push(s);
        if looks_like_star(&pts[s..]) {
            return true;
        }
        if tried.len() >= MAX_CANDIDATES {
            break;
        }
    }
    false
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

    /// Small deterministic RNG for the hand-drawn-star tests.
    struct Rng(u64);
    impl Rng {
        fn f(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 33) as f64 / (1u64 << 31) as f64
        }
        fn pm(&mut self, a: f64) -> f64 {
            (self.f() * 2.0 - 1.0) * a
        }
    }

    /// Turn corner points into a wobbly hand-drawn path: bowed strokes, rounded corners, tremor.
    fn handdrawn(rng: &mut Rng, corners: &[(f64, f64)], bow: f64, round: bool, tremor: f64) -> Vec<(f64, f64)> {
        let mut ctrl = vec![corners[0]];
        for w in corners.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let k = rng.pm(bow);
            ctrl.push(((a.0 + b.0) / 2.0 - dy * k, (a.1 + b.1) / 2.0 + dx * k));
            ctrl.push(b);
        }
        if round {
            // one Chaikin pass: cuts every corner
            let mut c = vec![ctrl[0]];
            for w in ctrl.windows(2) {
                let (a, b) = (w[0], w[1]);
                c.push((0.75 * a.0 + 0.25 * b.0, 0.75 * a.1 + 0.25 * b.1));
                c.push((0.25 * a.0 + 0.75 * b.0, 0.25 * a.1 + 0.75 * b.1));
            }
            c.push(*ctrl.last().unwrap());
            ctrl = c;
        }
        let mut out = vec![];
        for w in ctrl.windows(2) {
            let (a, b) = (w[0], w[1]);
            let n = ((b.0 - a.0).hypot(b.1 - a.1) / 6.0).ceil().max(1.0) as usize;
            for i in 0..n {
                let f = i as f64 / n as f64;
                out.push((a.0 + (b.0 - a.0) * f + rng.pm(tremor), a.1 + (b.1 - a.1) * f + rng.pm(tremor)));
            }
        }
        out.push(*ctrl.last().unwrap());
        out
    }

    fn sloppy_pentagram(rng: &mut Rng, r: f64, mess: f64) -> Vec<(f64, f64)> {
        let base = rng.f() * 360.0;
        let dir = if rng.f() < 0.5 { 1.0 } else { -1.0 };
        let mut c: Vec<(f64, f64)> = (0..5)
            .map(|k| {
                let a = (base + dir * 144.0 * k as f64 + rng.pm(14.0 * mess)).to_radians();
                let rr = r * (1.0 + rng.pm(0.2 * mess));
                (600.0 + rr * a.cos(), 500.0 + rr * a.sin())
            })
            .collect();
        let gap = r * 0.2 * mess;
        c.push((c[0].0 + rng.pm(gap), c[0].1 + rng.pm(gap))); // doesn't quite close
        handdrawn(rng, &c, 0.07 * mess, true, 2.5)
    }

    fn sloppy_outline(rng: &mut Rng, r: f64, mess: f64) -> Vec<(f64, f64)> {
        let base = rng.f() * 360.0;
        let dir = if rng.f() < 0.5 { 1.0 } else { -1.0 };
        let mut c: Vec<(f64, f64)> = (0..10)
            .map(|k| {
                let a = (base + dir * 36.0 * k as f64 + rng.pm(6.0 * mess)).to_radians();
                let rr = if k % 2 == 0 { r } else { r * 0.42 } * (1.0 + rng.pm(0.15 * mess));
                (600.0 + rr * a.cos(), 500.0 + rr * a.sin())
            })
            .collect();
        let gap = r * 0.12 * mess;
        c.push((c[0].0 + rng.pm(gap), c[0].1 + rng.pm(gap)));
        handdrawn(rng, &c, 0.05 * mess, true, 2.0)
    }

    fn rate(make: impl Fn(&mut Rng, f64) -> Vec<(f64, f64)>, seed: u64) -> f64 {
        let mut rng = Rng(seed);
        let n = 300;
        let mut hits = 0;
        for _ in 0..n {
            let r = 50.0 + rng.f() * 200.0; // stars ~130 px to ~650 px across
            let pts = make(&mut rng, r);
            let path: f64 = pts.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
            let speed = (500.0 + rng.f() * 2000.0) / path; // 0.5 s to 2.5 s per star
            let mut d = StarDetector::new();
            if feed(&mut d, &pts, 0, speed).0 {
                hits += 1;
            }
        }
        hits as f64 / n as f64
    }

    #[test]
    fn hand_drawn_stars_are_recognised() {
        let neat = rate(|g, r| sloppy_pentagram(g, r, 0.5), 1);
        let messy = rate(|g, r| sloppy_pentagram(g, r, 1.0), 2);
        let very = rate(|g, r| sloppy_pentagram(g, r, 1.4), 3);
        let outline = rate(|g, r| sloppy_outline(g, r, 1.0), 4);
        eprintln!("star recognition: neat {neat:.3} messy {messy:.3} very messy {very:.3} outline {outline:.3}");
        assert!(neat >= 0.99, "neat {neat}");
        assert!(messy >= 0.97, "messy {messy}");
        assert!(very >= 0.85, "very messy {very}");
        assert!(outline >= 0.95, "outline {outline}");
    }

    /// Random straight moves inside a 600x600 area. `stop_chance` = how often the cursor
    /// rests on its target (0.4-1.5 s) before the next move. No clicks (they'd reset it anyway).
    fn area_moves_false_alarms(moves: usize, stop_chance: f64, seed: u64) -> usize {
        let mut g = Rng(seed);
        let mut d = StarDetector::new();
        let (mut x, mut y, mut t) = (800.0f64, 500.0f64, 0.0f64);
        let mut alarms = 0;
        for _ in 0..moves {
            let (nx, ny) = (500.0 + g.f() * 600.0, 200.0 + g.f() * 600.0);
            let len = (nx - x).hypot(ny - y);
            let steps = (len / 5.0).ceil().max(1.0) as usize;
            for s in 1..=steps {
                let f = s as f64 / steps as f64;
                t += len / steps as f64 * 0.6;
                if d.push(x + (nx - x) * f, y + (ny - y) * f, t as u64) {
                    alarms += 1;
                }
            }
            x = nx;
            y = ny;
            if g.f() < stop_chance {
                t += 400.0 + g.f() * 1100.0;
            }
        }
        alarms
    }

    #[test]
    fn worst_case_nonstop_scribbling_rate() {
        // Never stopping, never clicking, random straight strokes: the hardest case.
        // Measured ~33 per 10,000 moves (1 per ~300 strokes); this guards against it getting worse.
        let alarms = area_moves_false_alarms(10_000, 0.0, 13);
        eprintln!("non-stop random strokes: {alarms} false stars per 10,000 moves");
        assert!(alarms <= 40, "{alarms}");
    }

    #[test]
    fn slow_careful_star_with_short_hesitations_still_counts() {
        // 2.5 s star, hesitating 0.3 s at two corners
        let pts = star(500.0, 400.0, 150.0, true);
        let mut d = StarDetector::new();
        let mut t = 0.0;
        let mut fired = false;
        for (k, w) in pts.windows(2).enumerate() {
            if k == 1 || k == 3 {
                t += 300.0;
            }
            let (a, b) = (w[0], w[1]);
            for s in 1..=60 {
                let f = s as f64 / 60.0;
                t += 6.0;
                fired |= d.push(a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f, t as u64);
            }
        }
        assert!(fired);
    }

    #[test]
    fn everyday_mouse_movement_never_triggers() {
        // random wandering at different speeds/step sizes
        for (seed, step) in [(7u64, 20.0), (8, 40.0), (9, 90.0)] {
            let mut g = Rng(seed);
            let mut d = StarDetector::new();
            let (mut x, mut y, mut t) = (800.0, 500.0, 0u64);
            for _ in 0..20000 {
                x = (x + g.pm(step)).clamp(0.0, 1900.0);
                y = (y + g.pm(step)).clamp(0.0, 1000.0);
                t += 8;
                assert!(!d.push(x, y, t), "wander seed {seed} false positive at t={t}");
            }
        }
        // CAD-style: quick straight moves between random spots on screen (toolbar, canvas, panels)
        let mut g = Rng(11);
        let mut d = StarDetector::new();
        let mut pts = vec![(800.0, 500.0)];
        for _ in 0..3000 {
            pts.push((g.f() * 1900.0, g.f() * 1000.0));
        }
        let (fired, _) = feed(&mut d, &pts, 0, 0.4);
        assert!(!fired, "random straight moves triggered a star");
        // working inside one area of the canvas: move, stop on something (sometimes), move on.
        // 10,000 moves ~ a long working session without a single mouse click.
        assert_eq!(area_moves_false_alarms(10_000, 0.6, 12), 0, "normal canvas work triggered a star");
        // circling / orbiting / figure-eights / rectangles over and over
        let mut d = StarDetector::new();
        let mut loops = vec![];
        for i in 0..400 {
            let a = (i as f64 * 15.0).to_radians();
            loops.push((700.0 + 200.0 * a.cos(), 500.0 + 120.0 * (2.0 * a).sin()));
        }
        assert!(!feed(&mut d, &loops, 0, 0.8).0, "figure eight");
        let mut d = StarDetector::new();
        let rect: Vec<(f64, f64)> = (0..12).flat_map(|_| [(100.0, 100.0), (500.0, 100.0), (500.0, 400.0), (100.0, 400.0)]).collect();
        assert!(!feed(&mut d, &rect, 0, 0.8).0, "rectangles");
        let mut d = StarDetector::new();
        let tri: Vec<(f64, f64)> = (0..4).flat_map(|_| [(100.0, 400.0), (300.0, 60.0), (500.0, 400.0)]).collect();
        assert!(!feed(&mut d, &tri, 0, 0.8).0, "triangles");
    }




    #[test]
    #[ignore]
    fn bench_cost_per_mouse_move() {
        // canvas-style random strokes, non-stop: the most expensive input for the detector
        let mut g = Rng(21);
        let mut d = StarDetector::new();
        let (mut x, mut y, mut t) = (800.0f64, 500.0f64, 0.0f64);
        let mut n = 0u64;
        let mut worst = std::time::Duration::ZERO;
        let start = std::time::Instant::now();
        for _ in 0..3000 {
            let (nx, ny) = (500.0 + g.f() * 600.0, 200.0 + g.f() * 600.0);
            let len = (nx - x).hypot(ny - y);
            let steps = (len / 5.0).ceil().max(1.0) as usize;
            for s in 1..=steps {
                let f = s as f64 / steps as f64;
                t += len / steps as f64 * 0.6;
                let t0 = std::time::Instant::now();
                d.push(x + (nx - x) * f, y + (ny - y) * f, t as u64);
                worst = worst.max(t0.elapsed());
                n += 1;
            }
            x = nx;
            y = ny;
        }
        let avg = start.elapsed().as_secs_f64() / n as f64 * 1e6;
        eprintln!("BENCH {n} moves: avg {avg:.1} us/move, worst {:.0} us", worst.as_secs_f64() * 1e6);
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
