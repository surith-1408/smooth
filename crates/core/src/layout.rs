//! Where the islands go: side by side, the whole row in the middle of the screen.

use crate::{rect, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item<K> {
    pub kind: K,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed<K> {
    pub kind: K,
    pub x: f32,
    pub w: f32,
}

/// A row of islands, centred as a whole.
pub fn row<K: Copy>(items: &[Item<K>], width: f32, gap: f32) -> Vec<Placed<K>> {
    let total = items.iter().map(|i| i.w + gap).sum::<f32>() - gap;
    let mut x = ((width - total) / 2.0).round();
    let mut out = Vec::with_capacity(items.len());
    for i in items {
        out.push(Placed { kind: i.kind, x, w: i.w });
        x += i.w + gap;
    }
    out
}

/// The part of a screen a window takes when it is let go near an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Snap {
    /// The left or the right half.
    Half(Rect),
    /// At the top: all of it.
    Whole,
}
/// `work`: the screen without the bar. The sides are generous, since that is where most windows are taken; the top is not,
/// or one could not move a window up there.
pub fn snap(at: (f32, f32), work: Rect) -> Option<Snap> {
    let (side, half) = (work.w * 0.1, (work.w / 2.0).round());
    match at {
        (x, _) if x < work.x + side => Some(Snap::Half(rect(work.x, work.y, half, work.h))),
        (x, _) if x >= work.right() - side => Some(Snap::Half(rect(work.x + half, work.y, work.w - half, work.h))),
        (_, y) if y < work.y + work.h * 0.03 => Some(Snap::Whole),
        _ => None,
    }
}

/// Pictures of the given shapes (width over height) side by side in rows, as wide as there is room before another row
/// begins, every row in the middle. All are equally high: `high`, or as much less as it takes to stay within `room`.
/// `more`: what a tile needs around its picture. Returns the size of it all and the tiles in it.
pub fn flow(shapes: &[f32], room: (f32, f32), high: f32, more: (f32, f32)) -> ((f32, f32), Vec<Rect>) {
    let mut h = high;
    loop {
        let mut rows: Vec<(f32, Vec<f32>)> = vec![];
        for s in shapes {
            let w = (h * s.clamp(0.6, 2.4) + more.0).min(room.0);
            match rows.last_mut().filter(|r| r.0 + w <= room.0 + 0.01) {
                Some(r) => {
                    r.0 += w;
                    r.1.push(w);
                }
                None => rows.push((w, vec![w])),
            }
        }
        let tall = h + more.1;
        if rows.len() as f32 * tall > room.1 && h > 24.0 {
            h *= 0.97;
            continue;
        }
        let wide = rows.iter().map(|r| r.0).fold(0.0, f32::max);
        let mut out = Vec::with_capacity(shapes.len());
        for (n, (w, row)) in rows.iter().enumerate() {
            let mut x = (wide - w) / 2.0;
            for w in row {
                out.push(rect(x, n as f32 * tall, *w, tall));
                x += w;
            }
        }
        return ((wide, rows.len() as f32 * tall), out);
    }
}

/// One island of a row takes a different width and the others make room for it. `hold` says which
/// point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == who) else { return row.to_vec() };
    let (old, last) = (row[at], (width - margin - w).max(margin));
    let new = Placed { x: (old.x + (old.w - w) * hold).round().clamp(margin, last), w, ..old };
    let mut out = vec![new];
    let mut x = new.x;
    for p in row[..at].iter().rev() {
        x -= gap + p.w;
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w + gap;
    for p in &row[at + 1..] {
        if x + p.w > width - margin {
            break;
        }
        out.push(Placed { x, ..*p });
        x += p.w + gap;
    }
    out
}

/// How many apps fit. With overflow one slot goes to the "more" button.
pub fn fit_apps(count: usize, slot: f32, pad: f32, room: f32) -> usize {
    let slots = ((room - pad) / slot).floor().max(1.0) as usize;
    if count <= slots {
        count
    } else {
        slots.saturating_sub(1)
    }
}

/// Where a dragged thing belongs, given the centres of all things in order (its own included).
/// A neighbour gives way only once the pointer passes its centre.
pub fn drop_index(centres: &[f32], from: usize, x: f32) -> usize {
    let mut i = from;
    while i + 1 < centres.len() && x > centres[i + 1] {
        i += 1;
    }
    while i > 0 && x < centres[i - 1] {
        i -= 1;
    }
    i
}

pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < v.len() && to < v.len() {
        let x = v.remove(from);
        v.insert(to, x);
    }
}

/// Where a window of that size goes when it is dropped at a point: around it, but never over the
/// edges of `work`, and no larger than that.
pub fn land(size: (f32, f32), at: (f32, f32), work: Rect) -> Rect {
    let (w, h) = (size.0.min(work.w), size.1.min(work.h));
    let within = |v: f32, a: f32, b: f32| v.clamp(a, b.max(a)).round();
    rect(within(at.0 - w / 2.0, work.x, work.right() - w), within(at.1 - h / 2.0, work.y, work.bottom() - h), w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_snap_to_the_edges() {
        // Also on a screen to the left of the main one, and one with an odd width.
        for work in [rect(0.0, 0.0, 1920.0, 1130.0), rect(-1367.0, 40.0, 1367.0, 700.0)] {
            let at = |x: f32, y: f32| snap((work.x + work.w * x, work.y + work.h * y), work);
            let (Some(Snap::Half(l)), Some(Snap::Half(r))) = (at(0.02, 0.5), at(0.98, 0.5)) else { panic!("no halves") };
            assert_eq!((l.x, r.right(), l.right()), (work.x, work.right(), r.x), "nothing between them, nothing left over");
            assert_eq!((l.h, r.h), (work.h, work.h));
            assert_eq!((at(0.5, 0.01), at(0.5, 0.5), at(0.2, 0.9)), (Some(Snap::Whole), None, None));
        }
    }
    #[test]
    fn pictures_fill_the_width_first() {
        let more = (22.0, 45.0);
        for (w, h) in [(1766.0, 799.0), (1256.0, 568.0), (993.0, 1420.0)] {
            for n in 1..60usize {
                // Wide, tall and ordinary ones, and some that are out of all proportion.
                let shapes: Vec<f32> = (0..n).map(|i| [1.78, 0.7, 1.4, 9.0, 0.1][i % 5]).collect();
                let ((tw, th), v) = flow(&shapes, (w, h), 190.0, more);
                assert!(v.len() == n && tw <= w + 0.1 && th <= h + 0.1, "{n} on {w}x{h}: {tw}x{th}");
                assert!(v.iter().all(|r| r.x >= -0.1 && r.right() <= tw + 0.1 && r.w > 30.0));
                assert!(v.windows(2).all(|p| p[1].y > p[0].y || (p[1].x - p[0].right()).abs() < 0.1), "no gaps, no overlaps");
            }
        }
        let rows = |n: usize| flow(&vec![1.78; n], (1766.0, 799.0), 190.0, more).0 .1 / 235.0;
        assert_eq!((rows(1), rows(4), rows(5), rows(9)), (1.0, 1.0, 2.0, 3.0));
    }
    #[test]
    fn a_dropped_window_stays_on_its_screen() {
        let work = rect(-1920.0, 360.0, 1920.0, 1040.0);
        assert_eq!(land((800.0, 600.0), (-960.0, 880.0), work), rect(-1360.0, 580.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1919.0, 361.0), work), rect(-1920.0, 360.0, 800.0, 600.0));
        assert_eq!(land((800.0, 600.0), (-1.0, 1399.0), work), rect(-800.0, 800.0, 800.0, 600.0));
        assert_eq!(land((2560.0, 1400.0), (-5.0, 900.0), work), work);
    }
    fn it(k: char, w: f32) -> Item<char> {
        Item { kind: k, w }
    }
    fn even(p: &[Placed<char>]) -> bool {
        p.windows(2).all(|w| (w[1].x - w[0].x - w[0].w - 8.0).abs() < 1e-3)
    }
    #[test]
    fn the_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            let p = row(&items, 1920.0, 8.0);
            let last = p.last().unwrap();
            assert!(even(&p) && p.len() == items.len(), "{p:?}");
            assert!((p[0].x - (1920.0 - last.x - last.w)).abs() <= 1.0, "{p:?}");
        }
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0, 8.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(p.iter().map(|p| p.kind).collect::<String>(), "spa", "the outermost gives way");
    }
    #[test]
    fn overflow_keeps_room_for_more() {
        assert_eq!(fit_apps(5, 40.0, 10.0, 210.0), 5);
        assert_eq!(fit_apps(6, 40.0, 10.0, 210.0), 4);
        assert_eq!(fit_apps(3, 40.0, 10.0, 0.0), 0);
    }
    #[test]
    fn neighbours_wait_for_the_pointer() {
        let c = [20.0, 60.0, 100.0, 140.0];
        assert_eq!(drop_index(&c, 1, 95.0), 1);
        assert_eq!(drop_index(&c, 1, 101.0), 2);
        assert_eq!(drop_index(&c, 1, 500.0), 3);
        assert_eq!(drop_index(&c, 3, 19.0), 0);
        let mut v = vec![1, 2, 3, 4];
        move_item(&mut v, 0, 2);
        assert_eq!(v, [2, 3, 1, 4]);
    }
}
