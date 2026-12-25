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
