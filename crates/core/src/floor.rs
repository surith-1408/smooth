//! What is behind the bar where a window reaches it: that window's own colours, as if it went on to the edge of the screen.

pub type Rgb = [u8; 3];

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

/// How many pixels are looked at together, so that letters and icons do not count.
const CELL: usize = 24;
/// As different as two colours can be and still be the same surface.
const SAME: i32 = 9;
/// With more surfaces than this it is a picture, and one colour looks calmer.
const MOST: usize = 4;

fn apart(a: Rgb, b: Rgb) -> i32 {
    (0..3).map(|i| (a[i] as i32 - b[i] as i32).abs()).max().unwrap_or(0)
}
fn middle(v: &[Rgb]) -> Rgb {
    [0, 1, 2].map(|i| {
        let mut c: Vec<u8> = v.iter().map(|p| p[i]).collect();
        c.sort_unstable();
        c[c.len() / 2]
    })
}

/// The surfaces along a row of pixels, a sidebar and a page for example: from, to, colour.
pub fn surfaces(row: &[Rgb]) -> Vec<(usize, usize, Rgb)> {
    if row.is_empty() {
        return vec![];
    }
    let cells: Vec<Rgb> = row.chunks(CELL).map(middle).collect();
    // In cells: from, to, colour.
    let mut runs: Vec<(usize, usize, Rgb)> = vec![];
    for (i, c) in cells.iter().enumerate() {
        match runs.last_mut().filter(|r| apart(r.2, *c) <= SAME) {
            Some(r) => r.1 = i + 1,
            None => runs.push((i, i + 1, *c)),
        }
    }
    for r in &mut runs {
        r.2 = middle(&cells[r.0..r.1]);
    }
    let whole = runs.iter().max_by_key(|r| r.1 - r.0).map_or([0; 3], |r| r.2);
    // Short ones are things that lie on a surface. They go to the neighbour they resemble more.
    let least = (cells.len() / 12).max(4).min(cells.len());
    while let Some(i) = (0..runs.len()).filter(|&i| runs[i].1 - runs[i].0 < least).min_by_key(|&i| runs[i].1 - runs[i].0).filter(|_| runs.len() > 1) {
        let r = runs.remove(i);
        let far = |k: Option<usize>| k.and_then(|k| runs.get(k)).map_or(i32::MAX, |o| apart(o.2, r.2));
        if far(i.checked_sub(1)) <= far(Some(i)) {
            runs[i - 1].1 = r.1;
        } else {
            runs[i].0 = r.0;
        }
        // What it kept apart may be one.
        let mut k = 1;
        while k < runs.len() {
            if apart(runs[k - 1].2, runs[k].2) <= SAME {
                runs[k - 1].1 = runs[k].1;
                runs.remove(k);
            } else {
                k += 1;
            }
        }
    }
    if runs.len() > MOST {
        return vec![(0, row.len(), whole)];
    }
    let mut out: Vec<(usize, usize, Rgb)> = runs.iter().map(|r| (r.0 * CELL, (r.1 * CELL).min(row.len()), r.2)).collect();
    // Where exactly one ends and the next begins.
    for k in 1..out.len() {
        let (a, b, at) = (out[k - 1].2, out[k].2, out[k].0);
        let (lo, hi) = (at.saturating_sub(CELL), (at + CELL).min(row.len()));
        let mut wrong: i32 = row[lo..hi].iter().map(|p| apart(*p, b)).sum();
        let mut best = (wrong, lo);
        for (x, p) in row.iter().enumerate().take(hi).skip(lo) {
            wrong += apart(*p, a) - apart(*p, b);
            if wrong < best.0 {
                best = (wrong, x + 1);
            }
        }
        out[k - 1].1 = best.1;
        out[k].0 = best.1;
    }
    out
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
    fn sidebar_and_page_meet_where_they_do() {
        let (side, page) = ([32, 32, 32], [250, 250, 250]);
        let mut row = vec![side; 1500];
        row[347..].fill(page);
        assert_eq!(surfaces(&row), [(0, 347, side), (347, 1500, page)]);
        // Letters and a button do not change that.
        for x in (400..900).step_by(9) {
            row[x..x + 3].fill([10, 10, 10]);
        }
        row[1200..1260].fill([200, 30, 90]);
        assert_eq!(surfaces(&row), [(0, 347, side), (347, 1500, page)]);
    }
    #[test]
    fn a_picture_becomes_one_colour() {
        let row: Vec<Rgb> = (0..1900).map(|x| [(x / 190 * 25) as u8, 90, 40]).collect();
        assert_eq!(surfaces(&row).len(), 1);
        for n in [1, 5, 23, 24, 25, 97] {
            assert_eq!(surfaces(&vec![[7, 8, 9]; n]), [(0, n, [7, 8, 9])]);
        }
        assert!(surfaces(&[]).is_empty());
        // Whatever there is, all of it is covered, without gaps.
        for seed in 1..200usize {
            let row: Vec<Rgb> = (0..1000).map(|x| [((x / (seed * 3)) * 77 % 256) as u8, (x * seed % 256) as u8, 0]).collect();
            let v = surfaces(&row);
            assert!(v[0].0 == 0 && v[v.len() - 1].1 == 1000 && v.windows(2).all(|p| p[0].1 == p[1].0) && v.len() <= MOST);
        }
    }
}
