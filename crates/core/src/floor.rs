//! What is behind the bar where a window reaches it: that window, as if it went on below frosted glass.

/// The parts of the bar's length that belong to windows. `windows`: left and right end of each that reaches the bar, from
/// front to back. Returns which one, from where, to where.
pub fn along(windows: &[(i32, i32)], (from, to): (i32, i32)) -> Vec<(usize, i32, i32)> {
    let mut free = vec![(from, to)];
    let mut out = vec![];
    for (n, &(l, r)) in windows.iter().enumerate() {
        let mut left = vec![];
        for (a, b) in free {
            let (x, y) = (a.max(l), b.min(r));
            if y <= x {
                left.push((a, b));
                continue;
            }
            out.push((n, x, y));
            left.extend([(a, x), (y, b)].into_iter().filter(|f| f.1 > f.0));
        }
        free = left;
    }
    // A thin rest of a window further back is an accident, not something to see.
    out.retain(|p| p.2 - p.1 >= 16);
    out.sort_by_key(|p| p.1);
    out
}

/// How far from the bar `clear` wants to see, in units: from there, to there.
pub const LOOK: (f32, f32) = (3.0, 60.0);
/// How wide the pieces are for which `clear` decides, in pixels.
const PIECE: usize = 24;

/// The rows to frost, out of a picture of everything within `LOOK`. Those are the ones right at the bar, just clear of the shadows of
/// the islands. Only where a strip or a card floats there, with the window going on below it, it is what lies behind that.
/// `unit`: pixels in a unit; `below`: that is where the bar is. Returns the pixels and how many rows they are.
pub fn clear(bgra: &[u8], (w, h): (usize, usize), unit: f32, below: bool) -> (Vec<u8>, usize) {
    // Rows by how far they are from the bar.
    let row = |far: f32| (((far - LOOK.0) * unit).round() as usize).min(h);
    let high = row(LOOK.0 + 12.0).max(1);
    if w == 0 || bgra.len() < w * h * 4 || h < high {
        return (vec![], 0);
    }
    let at = |y: usize| if below { h - 1 - y } else { y };
    let mut some: Vec<u8> = vec![];
    let mut most = |(x0, x1): (usize, usize), (y0, y1): (usize, usize)| {
        [0, 1, 2].map(|c| {
            some.clear();
            for y in y0..y1 {
                some.extend(bgra[(at(y) * w + x0) * 4..(at(y) * w + x1) * 4].as_chunks::<4>().0.iter().map(|q| q[c]));
            }
            let mid = some.len() / 2;
            *some.select_nth_unstable(mid).1 as f32
        })
    };
    // For each piece: what is right there, and what it is instead, if that only floats.
    let from = [12.0, 24.0, 36.0, 48.0].map(|far| row(far).min(h - high));
    let piece = |n: usize| (n * PIECE, ((n + 1) * PIECE).min(w));
    let mut all: Vec<([f32; 3], Option<[f32; 3]>, bool)> = (0..w.div_ceil(PIECE))
        .map(|n| {
            let edge = most(piece(n), (0, row(6.0).max(1)));
            let near = most(piece(n), (from[0], from[0] + high));
            if in_shadow(edge, near) {
                return (near, None, true);
            }
            let past = from[1..].iter().map(|&y| most(piece(n), (y, y + high))).find(|&c| in_shadow(edge, c));
            (near, past, past.is_some())
        })
        .collect();
    // Where something else is behind the strip, a picture for example, its neighbours know what the window looks like.
    let mut follow = |i: usize, of: usize| {
        if !all[i].2 && all[of].1.is_some() && alike(all[i].0, all[of].0) {
            (all[i].1, all[i].2) = (all[of].1, true);
        }
    };
    (1..w.div_ceil(PIECE)).for_each(|i| follow(i, i - 1));
    (1..w.div_ceil(PIECE)).rev().for_each(|i| follow(i - 1, i));
    let mut out = vec![0u8; w * high * 4];
    for (n, (_, past, _)) in all.iter().enumerate() {
        let (x0, x1) = piece(n);
        for y in 0..high {
            // The same way up as it was.
            let (to, of) = (if below { high - 1 - y } else { y }, at(from[0] + y));
            let to = &mut out[(to * w + x0) * 4..(to * w + x1) * 4];
            match past {
                Some(c) => to.as_chunks_mut::<4>().0.iter_mut().for_each(|q| *q = [c[0] as u8, c[1] as u8, c[2] as u8, 255]),
                None => to.copy_from_slice(&bgra[(of * w + x0) * 4..(of * w + x1) * 4]),
            }
        }
    }
    (out, high)
}
/// Whether the first is the second, perhaps in the shadow of an island.
fn in_shadow(a: [f32; 3], b: [f32; 3]) -> bool {
    let (x, y): (f32, f32) = (a.iter().sum(), b.iter().sum());
    let dark = if y > 0.0 { (x / y).clamp(0.45, 1.0) } else { 1.0 };
    alike(a, b.map(|c| c * dark))
}
fn alike(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 14.0)
}

/// A picture so small and soft that only its large surfaces are left, for something to stretch it again. `bgra`: `w` by
/// `h` pixels; `to`: the size of the result; `flip`: upside down, so that what was next to the edge stays next to it.
/// `tint`: blue, green, red to mix in, and how much of it.
pub fn frost(bgra: &[u8], (w, h): (usize, usize), to: (usize, usize), flip: bool, (tint, much): ([f32; 3], f32)) -> Vec<u8> {
    let (tw, th) = (to.0.clamp(1, w.max(1)), to.1.clamp(1, h.max(1)));
    if w == 0 || h == 0 || bgra.len() < w * h * 4 {
        return vec![];
    }
    let mut v = vec![[0f32; 3]; tw * th];
    let mut some: Vec<u8> = vec![];
    for (y, row) in v.chunks_mut(tw).enumerate() {
        let y = if flip { th - 1 - y } else { y };
        let (y0, y1) = (y * h / th, ((y + 1) * h / th).max(y * h / th + 1));
        for (x, out) in row.iter_mut().enumerate() {
            let (x0, x1) = (x * w / tw, ((x + 1) * w / tw).max(x * w / tw + 1));
            // What most of it looks like, not the average: letters and lines leave no trace.
            for (i, c) in out.iter_mut().enumerate() {
                some.clear();
                for sy in y0..y1 {
                    some.extend(bgra[(sy * w + x0) * 4..(sy * w + x1) * 4].as_chunks::<4>().0.iter().map(|q| q[i]));
                }
                let mid = some.len() / 2;
                *c = *some.select_nth_unstable(mid).1 as f32;
            }
        }
    }
    // Neighbours run into each other. Twice, or one would see the steps.
    for _ in 0..2 {
        let old = v.clone();
        for (i, out) in v.iter_mut().enumerate() {
            let (x, y) = ((i % tw) as i32, (i / tw) as i32);
            let at = |dx: i32, dy: i32| old[((y + dy).clamp(0, th as i32 - 1) * tw as i32 + (x + dx).clamp(0, tw as i32 - 1)) as usize];
            let (mut sum, mut all) = ([0f32; 3], 0.0);
            for dy in -1..=1i32 {
                for dx in -2..=2i32 {
                    let k = [4.0, 3.0, 1.0][dx.unsigned_abs() as usize] * [2.0, 1.0][dy.unsigned_abs() as usize];
                    let p = at(dx, dy);
                    (0..3).for_each(|c| sum[c] += p[c] * k);
                    all += k;
                }
            }
            *out = sum.map(|c| c / all);
        }
    }
    v.iter().flat_map(|p| [0, 1, 2].map(|i| (p[i] + (tint[i] - p[i]) * much).round().clamp(0.0, 255.0) as u8).into_iter().chain([255])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_in_front_counts() {
        assert_eq!(along(&[(-8, 1928)], (0, 1920)), [(0, 0, 1920)]);
        // Split screen, with a third one behind both, and one that shows between two.
        assert_eq!(along(&[(960, 1920), (0, 960), (0, 1920)], (0, 1920)), [(1, 0, 960), (0, 960, 1920)]);
        assert_eq!(along(&[(500, 900), (0, 1920)], (0, 1920)), [(1, 0, 500), (0, 500, 900), (1, 900, 1920)]);
        assert_eq!(along(&[(0, 955), (0, 960)], (0, 1920)), [(0, 0, 955)], "no slivers");
        assert!(along(&[], (0, 1920)).is_empty() && along(&[(2000, 2500)], (0, 1920)).is_empty());
    }
    /// A window from the bar away: colours with how many units each is high. What `clear` makes of the middle of it.
    fn cleared(unit: f32, flip: bool, bands: &[([u8; 3], f32)]) -> [u8; 3] {
        let (w, h) = (100, ((LOOK.1 - LOOK.0) * unit) as usize);
        let mut p = vec![];
        for y in 0..h {
            let mut far = LOOK.0 + (if flip { h - 1 - y } else { y } as f32 + 0.5) / unit;
            let c = bands.iter().find(|b| {
                far -= b.1;
                far < 0.0
            });
            let c = c.unwrap_or(&bands[bands.len() - 1]).0;
            p.extend([c[0], c[1], c[2], 0].repeat(w));
        }
        let (v, high) = clear(&p, (w, h), unit, flip);
        assert_eq!(v.len(), w * high * 4);
        let i = (high / 2 * w + 50) * 4;
        [v[i], v[i + 1], v[i + 2]]
    }
    #[test]
    fn a_strip_that_floats_is_not_the_window() {
        let (black, green, blue, white, grey) = ([0, 0, 0], [100, 216, 25], [204, 122, 0], [255, 255, 255], [150, 150, 150]);
        for (unit, flip) in [(1.0, true), (1.25, true), (1.5, false), (2.0, true)] {
            // Spotify while it plays on another device: 24 high, 7 from the edge.
            assert_eq!(cleared(unit, flip, &[(black, 7.0), (green, 24.0), (black, 40.0)]), black, "{unit}");
            // On white, with the shadow of an island on the edge.
            assert_eq!(cleared(unit, flip, &[(grey, 7.0), (green, 24.0), (white, 40.0)]), white, "{unit}");
            // A status bar belongs to the edge, and what is larger is the window.
            assert_eq!(cleared(unit, flip, &[(blue, 22.0), (black, 50.0)]), blue, "{unit}");
            assert_eq!(cleared(unit, flip, &[(black, 7.0), (green, 80.0)]), green, "{unit}");
            assert_eq!(cleared(unit, flip, &[(white, 80.0)]), white, "{unit}");
        }
        assert_eq!(clear(&[], (0, 0), 1.0, true).1, 0);
    }
    /// `SHOT=file W=1910 H=71 cargo test -p smooth-core shot -- --ignored --nocapture`, with BGRA of what is within `LOOK`.
    #[test]
    #[ignore]
    fn shot() {
        let n = |k: &str| std::env::var(k).unwrap().parse::<usize>().unwrap();
        let (p, w, h) = (std::fs::read(std::env::var("SHOT").unwrap()).unwrap(), n("W"), n("H"));
        let t = std::time::Instant::now();
        let (v, high) = clear(&p, (w, h), 1.25, true);
        let v = frost(&v, (w, high), (w / 24, 2), true, ([0.0; 3], 0.0));
        println!("{:?} {:?}", t.elapsed(), v.as_chunks::<4>().0.iter().step_by(3).map(|q| [q[2], q[1], q[0]]).collect::<Vec<_>>());
    }
    #[test]
    fn only_surfaces_are_left() {
        let none = ([0.0; 3], 0.0);
        let (w, h) = (1920, 90);
        // Dark on the left, white on the right, with black letters all over it and a red line at the bottom.
        let mut p = vec![255u8; w * h * 4];
        for (i, q) in p.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i % w, i / w);
            let c = if x < 960 {
                [40, 30, 30]
            } else if x % 9 < 3 && y % 3 < 2 {
                [0, 0, 0]
            } else {
                [250, 250, 250]
            };
            q[..3].copy_from_slice(&c);
        }
        let v = frost(&p, (w, h), (80, 5), true, none);
        assert_eq!(v.len(), 80 * 5 * 4);
        let at = |x: usize, y: usize| v[(y * 80 + x) * 4];
        assert_eq!((at(0, 0), at(30, 4)), (40, 40));
        assert_eq!((at(60, 2), at(61, 0)), (250, 250), "no letters");
        assert!((38..44).all(|x| at(x, 2) <= at(x + 1, 2)) && at(40, 2) > 80 && at(40, 2) < 235, "no seam between two windows");
        // Upside down, tinted, and opaque.
        let two: Vec<u8> = [[10u8, 10, 10, 0]; 50].concat().into_iter().chain([[200u8, 200, 200, 0]; 50].concat()).collect();
        let (up, down) = (frost(&two, (10, 10), (2, 5), false, none), frost(&two, (10, 10), (2, 5), true, none));
        assert!(up[0] < up[4 * 9] && down[0] > down[4 * 9]);
        assert_eq!(frost(&two, (10, 10), (1, 1), false, ([0.0, 100.0, 255.0], 1.0)), [0, 100, 255, 255]);
        assert!(frost(&[], (0, 0), (3, 3), false, none).is_empty());
    }
}
