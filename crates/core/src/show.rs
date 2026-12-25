//! What the bar does to music: which colours lie where along it, and how the waves and bars are shaped.
use crate::color::{rgb, Color};

/// How many colours lie along the bar.
pub const STOPS: usize = 15;
/// Where the colour `i` is, 0–1. The outermost ones are close to the next: there it all fades out.
pub fn stop(i: usize) -> f32 {
    match i {
        0 => 0.0,
        i if i + 1 >= STOPS => 1.0,
        i => 0.035 + 0.93 * (i - 1) as f32 / (STOPS - 3) as f32,
    }
}

/// A colour as the eye has it: lightness, and how much of two pairs of opposites. Mixtures of these stay clean.
type Lab = [f32; 3];
fn lab(c: Color) -> Lab {
    let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (f(c.r), f(c.g), f(c.b));
    let l = (0.41222147 * r + 0.53633254 * g + 0.051445995 * b).cbrt();
    let m = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
    let s = (0.08830246 * r + 0.28171884 * g + 0.6299787 * b).cbrt();
    [0.21045426 * l + 0.7936178 * m - 0.004072047 * s, 1.9779985 * l - 2.4285922 * m + 0.4505937 * s, 0.025904037 * l + 0.78277177 * m - 0.80867577 * s]
}
fn unlab([l, a, b]: Lab) -> Color {
    let (x, y, z) = ((l + 0.39633778 * a + 0.21580376 * b).powi(3), (l - 0.105561346 * a - 0.06385417 * b).powi(3), (l - 0.08948418 * a - 1.2914855 * b).powi(3));
    let f = |c: f32| if c <= 0.0031308 { c.max(0.0) * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }.min(1.0);
    Color { r: f(4.0767417 * x - 3.3077116 * y + 0.23096994 * z), g: f(-1.268438 * x + 2.6097574 * y - 0.34131938 * z), b: f(-0.0041960863 * x - 0.7034186 * y + 1.7076147 * z), a: 1.0 }
}
/// The same colour with this lightness and strength, turned a little around the circle.
fn tuned(c: Color, light: f32, strong: f32, turn: f32) -> Lab {
    let [_, a, b] = lab(c);
    let (h, n) = (b.atan2(a) + turn, if a.hypot(b) < 0.01 { 0.0 } else { strong });
    [light, h.cos() * n, h.sin() * n]
}

/// What there is to take colours from. Places are 0–1 along the bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sources {
    pub cover: Option<Color>,
    /// Where the music itself stands in the bar: there its colour is strongest.
    pub at: f32,
    /// From, to and the colour of each window, from left to right.
    pub windows: Vec<(f32, f32, Color)>,
    /// From left to right.
    pub wallpaper: Vec<Color>,
    /// If nothing else has a colour.
    pub other: Option<Color>,
    /// How light it is behind the bar, from left to right.
    pub ground: Vec<f32>,
}

/// The colours along the bar, flowing into each other.
pub fn colours(s: &Sources) -> [Color; STOPS] {
    let one = [(0.0, 1.0, s.other.unwrap_or(rgb(0x7aa2f7)))];
    let windows = if s.cover.is_none() && s.wallpaper.is_empty() && s.windows.is_empty() { &one[..] } else { &s.windows };
    std::array::from_fn(|i| {
        let x = stop(i);
        let mut sum = [0f32; 4];
        let mut add = |k: f32, c: Lab| {
            (0..3).for_each(|i| sum[i] += k * c[i]);
            sum[3] += k;
        };
        if let Some(c) = s.cover {
            // One colour would be dull by itself, so it wanders towards its neighbours at both ends.
            let k = 0.35 + 0.9 * (-((x - s.at) / 0.17).powi(2)).exp();
            add(k, tuned(c, 0.66, 0.19, (x - s.at) * 1.1));
        }
        for &(from, to, c) in windows {
            // Half of it at its edge. An end of the bar is not an edge.
            let side = |d: f32| 1.0 / (1.0 + (-d / 0.05).exp());
            let k = if from <= 0.02 { 1.0 } else { side(x - from) } * if to >= 0.98 { 1.0 } else { side(to - x) };
            add(0.9 * k, tuned(c, 0.70, 0.13, 0.0));
        }
        if !s.wallpaper.is_empty() {
            let p = x * (s.wallpaper.len() - 1) as f32;
            let (a, t) = (p as usize, p.fract());
            let (a, b) = (tuned(s.wallpaper[a], 0.70, 0.15, 0.0), tuned(s.wallpaper[(a + 1).min(s.wallpaper.len() - 1)], 0.70, 0.15, 0.0));
            add(if s.windows.is_empty() { 0.9 } else { 0.7 }, [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t));
        }
        let [mut l, mut a, mut b] = [0, 1, 2].map(|i| sum[i] / sum[3].max(1e-3));
        // Opposites make grey where they meet.
        let k = (0.135 / a.hypot(b).max(0.01)).clamp(1.0, 6.0);
        (a, b) = (a * k, b * k);
        // On white a light line can hardly be seen.
        if !s.ground.is_empty() {
            let light = s.ground[((x * s.ground.len() as f32) as usize).min(s.ground.len() - 1)];
            l -= 0.12 * ((light - 0.45) / 0.3).clamp(0.0, 1.0);
        }
        unlab([l, a, b])
    })
}

/// A ribbon: its length until it repeats, how far it goes in a second, how high it swings, where it starts, and which level
/// moves it. Sizes are units of the interface.
pub struct Ribbon {
    pub length: f32,
    pub speed: f32,
    high: f32,
    phase: f32,
    pub level: usize,
}
pub const RIBBONS: [Ribbon; 4] = [
    Ribbon { length: 1360.0, speed: 30.0, high: 14.0, phase: 0.4, level: 0 },
    Ribbon { length: 1720.0, speed: -24.0, high: 15.2, phase: 1.9, level: 1 },
    Ribbon { length: 1050.0, speed: 44.0, high: 12.0, phase: 3.1, level: 2 },
    Ribbon { length: 1210.0, speed: -37.0, high: 13.2, phase: 4.4, level: 3 },
];
impl Ribbon {
    /// How far from the middle its two edges are at `x`. They cross now and then, as if it turned.
    pub fn at(&self, x: f32) -> (f32, f32) {
        let (a, p) = (x / self.length * std::f32::consts::TAU, self.phase);
        let y = self.high * (0.66 * (2.0 * a + p).sin() + 0.34 * (4.0 * a + p * 2.3).sin());
        let w = 7.0 * (a + p * 1.7).sin();
        (y + w, y - w)
    }
}

/// A ribbon is plucked: to which side, and whether there was a beat or it only took too long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pluck {
    pub up: bool,
    pub beat: bool,
}

/// Listens for beats. Each ribbon belongs to a part of the music and changes sides when something new sounds there.
#[derive(Clone, Debug, Default)]
pub struct Strings([Listener; RIBBONS.len()]);
#[derive(Clone, Copy, Debug, Default)]
struct Listener {
    usual: f32,
    before: f32,
    since: f32,
    up: bool,
}
impl Strings {
    /// `seconds` since the last time. What happens to each ribbon, if anything does.
    pub fn hear(&mut self, levels: &[f32; 5], seconds: f32) -> [Option<Pluck>; RIBBONS.len()] {
        // Faster than this looks nervous. And a long note should not freeze the picture.
        const SOON: f32 = 0.24;
        const LATE: f32 = 1.3;
        let dt = seconds.clamp(0.0, 0.5);
        std::array::from_fn(|i| {
            let (l, v) = (&mut self.0[i], levels[RIBBONS[i].level]);
            l.since += dt;
            // Above what it has been like lately, and still on its way up.
            let beat = v - l.usual > 0.07 && v - l.before > 0.03 && l.since >= SOON;
            let go = v > 0.2 && (beat || l.since >= LATE);
            l.usual += (v - l.usual) * (1.0 - (-dt / 0.25).exp());
            l.before = v;
            go.then(|| {
                (l.since, l.up) = (0.0, !l.up);
                Pluck { up: l.up, beat }
            })
        })
    }
}

/// How high the bar number `n` is when its part of the music is at its loudest, 0–1.
pub fn bar(n: usize) -> f32 {
    let mix = (n as u32 ^ 0x9e37).wrapping_mul(0x9e37_79b1);
    0.6 + 0.4 * ((mix ^ mix >> 15) % 1000) as f32 / 999.0
}
/// The two levels that move the bars of a stretch and how much of the second, for `part` of `parts` from left to right.
/// The low notes are outside. `kind` 0–2: neighbours do not move as one.
pub fn moved_by(part: usize, parts: usize, kind: usize) -> (usize, usize, f32) {
    let from_edge = part.min(parts - 1 - part) as f32 / ((parts / 2).max(2) - 1) as f32 * 4.0;
    let e = (from_edge + [0.0, 1.4, -1.4][kind % 3]).clamp(0.0, 4.0);
    let a = (e as usize).min(3);
    (a, a + 1, e - a as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hue(c: Color) -> f32 {
        c.hsl().0
    }
    fn near(c: Color, h: f32) -> bool {
        let d = (hue(c) - h).rem_euclid(360.0);
        d.min(360.0 - d) < 28.0
    }
    #[test]
    fn colours_survive_the_way_there_and_back() {
        for c in [0xeb233f, 0x2884a9, 0xffffff, 0x000000, 0x7a45c8] {
            assert_eq!(unlab(lab(rgb(c))).hex(), rgb(c).hex());
        }
    }
    #[test]
    fn every_source_shows_where_it_is() {
        let (red, blue, green) = (rgb(0xeb233f), rgb(0x2884e9), rgb(0x30b050));
        let split = Sources { at: 0.5, windows: vec![(0.0, 0.5, blue), (0.5, 1.0, green)], ..Default::default() };
        let c = colours(&split);
        assert!(near(c[1], hue(blue)) && near(c[STOPS - 2], hue(green)), "{:?}", c.map(Color::hex));
        // The cover is strongest where the music is, and the windows keep the ends.
        let c = colours(&Sources { cover: Some(red), ..split.clone() });
        assert!(near(c[STOPS / 2], hue(red)) && !near(c[1], hue(red)), "{:?}", c.map(Color::hex));
        // Alone it is still not one flat colour.
        let c = colours(&Sources { cover: Some(red), at: 0.5, ..Default::default() });
        assert!(near(c[STOPS / 2], hue(red)) && (0..STOPS - 1).all(|i| c[i] != c[i + 1]));
        // Nothing turns grey, whatever meets.
        for c in colours(&Sources { cover: Some(red), wallpaper: vec![green, blue, rgb(0x808080)], ..split }) {
            assert!(c.hsl().1 > 0.2, "{}", c.hex());
        }
    }
    #[test]
    fn there_is_always_a_colour() {
        assert!(near(colours(&Sources { other: Some(rgb(0x30b050)), ..Default::default() })[3], hue(rgb(0x30b050))));
        let grey = colours(&Sources { cover: Some(rgb(0x777777)), windows: vec![(0.4, 0.4, rgb(0x888888))], ground: vec![f32::NAN], ..Default::default() });
        assert!(grey.iter().all(|c| [c.r, c.g, c.b].iter().all(|v| (0.0..=1.0).contains(v))));
    }
    #[test]
    fn darker_on_white() {
        let s = |ground| colours(&Sources { cover: Some(rgb(0xeb233f)), ground, ..Default::default() });
        let (dark, half) = (s(vec![0.1]), s(vec![0.1, 0.95]));
        assert_eq!(dark[1], half[1]);
        assert!(half[STOPS - 2].luminance() < dark[STOPS - 2].luminance() * 0.8);
    }
    #[test]
    fn ribbons_join_and_stay_inside() {
        for r in &RIBBONS {
            let ((a, b), (c, d)) = (r.at(0.0), r.at(r.length));
            assert!((a - c).abs() < 0.01 && (b - d).abs() < 0.01, "no jump where it repeats");
            // The strip is 48 high, and a line has some width and a glow.
            assert!((0..2500).all(|x| r.at(x as f32).0.abs().max(r.at(x as f32).1.abs()) < 22.0));
            assert!(r.level < 5);
        }
    }
    #[test]
    fn beats_pluck_in_time() {
        // Two beats a second in the bass, over a steady tone further up.
        let mut s = Strings::default();
        let mut at = [vec![], vec![]];
        for n in 0..300 {
            let t = n as f32 / 30.0;
            let kick = (-(t * 2.0).fract() * 4.0).exp();
            let go = s.hear(&[0.5 + 0.45 * kick, 0.8, 0.0, 0.0, 0.0], 1.0 / 30.0);
            (0..2).for_each(|i| at[i].extend(go[i].map(|p| (t, p.up, p.beat))));
            assert_eq!(go[2..], [None, None], "nothing moves to silence");
        }
        let bass = &at[0][1..];
        assert!((17..=20).contains(&bass.len()) && bass.iter().all(|b| (b.0 * 2.0 + 0.01).fract() < 0.2), "{bass:?}");
        assert!(bass.windows(2).all(|w| w[0].1 != w[1].1), "from side to side");
        assert!(bass.iter().all(|b| b.2) && at[1][1..].iter().all(|b| !b.2));
        assert!((6..=9).contains(&at[1].len()), "slowly, without beats");
    }
    #[test]
    fn bars_mirror_and_differ() {
        for kind in 0..3 {
            for p in 0..12 {
                let (a, b, t) = moved_by(p, 12, kind);
                assert!(b < 5 && a < b && (0.0..=1.0).contains(&t));
                assert_eq!(moved_by(p, 12, kind), moved_by(11 - p, 12, kind));
            }
        }
        assert_eq!((moved_by(0, 12, 0), moved_by(5, 12, 0)), ((0, 1, 0.0), (3, 4, 1.0)));
        assert!((0..500).all(|n| (0.6..=1.0).contains(&bar(n))) && (0..20).any(|n| (bar(n) - bar(n + 1)).abs() > 0.2));
    }
    #[test]
    fn stops_are_in_order() {
        assert_eq!((stop(0), stop(STOPS - 1)), (0.0, 1.0));
        assert!((1..STOPS).all(|i| stop(i) > stop(i - 1)) && (stop(1) - 0.035).abs() < 1e-6 && (stop(STOPS - 2) - 0.965).abs() < 1e-6);
    }
}
