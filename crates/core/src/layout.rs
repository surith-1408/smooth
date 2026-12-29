//! Where the islands go: side by side, a row in the middle of the screen and one at each end. On an upright bar a row is
//! a column, and what is a width here is a height there.

use crate::config::Edge;
use crate::{rect, Rect};

/// A place as the bar sees it: where along the bar it begins and how long it is, how far from the edge of the screen it
/// begins and how deep it reaches into it. For a bar that lies those are a width and a height, for an upright one the
/// other way round.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seat {
    pub at: f32,
    pub len: f32,
    pub off: f32,
    pub deep: f32,
}
impl Seat {
    pub fn end(self) -> f32 {
        self.at + self.len
    }
    pub fn middle(self) -> f32 {
        self.at + self.len / 2.0
    }
    /// How far from the edge it ends.
    pub fn far(self) -> f32 {
        self.off + self.deep
    }
}

/// Everything about the bar is said along it and across it, and only here it is known which way that is.
impl Edge {
    pub fn upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
    /// Is the edge at the end of the way across, where the numbers are large?
    fn last(self) -> bool {
        matches!(self, Edge::Bottom | Edge::Right)
    }
    /// A point or a size as `(along, across)`, and such a pair as a point or a size again.
    pub fn turn(self, (x, y): (f32, f32)) -> (f32, f32) {
        if self.upright() {
            (y, x)
        } else {
            (x, y)
        }
    }
    /// So far away from the edge, into the screen.
    pub fn inward(self, by: f32) -> (f32, f32) {
        self.turn((0.0, if self.last() { -by } else { by }))
    }
    /// The same place, but it begins there along the bar.
    pub fn slide(self, r: Rect, at: f32) -> Rect {
        let (x, y) = self.turn((at, self.turn((r.x, r.y)).1));
        rect(x, y, r.w, r.h)
    }
    /// The middle of the side towards the edge, as a part of a width and a height.
    pub fn anchor(self) -> (f32, f32) {
        self.turn((0.5, if self.last() { 1.0 } else { 0.0 }))
    }
    pub fn seat(self, screen: (f32, f32), r: Rect) -> Seat {
        let ((at, y), (len, deep)) = (self.turn((r.x, r.y)), self.turn((r.w, r.h)));
        Seat { at, len, off: if self.last() { self.turn(screen).1 - y - deep } else { y }, deep }
    }
    pub fn place(self, screen: (f32, f32), s: Seat) -> Rect {
        let y = if self.last() { self.turn(screen).1 - s.off - s.deep } else { s.off };
        let ((x, y), (w, h)) = (self.turn((s.at, y)), self.turn((s.len, s.deep)));
        rect(x, y, w, h)
    }
}

/// Left, top, right and bottom, in pixels.
pub type Sides = [i32; 4];

/// Where a maximised window belongs once the room for windows is another one. It reaches beyond the room by its own border,
/// `most` at most and the same on every side. `None` for one that does not fill the old room, such as one that has followed
/// already.
pub fn follow_room(window: Sides, old: Sides, new: Sides, most: i32) -> Option<Sides> {
    let beyond = [old[0] - window[0], old[1] - window[1], window[2] - old[2], window[3] - old[3]];
    let (least, largest) = (*beyond.iter().min()?, *beyond.iter().max()?);
    (old != new && least >= 0 && largest <= most && largest - least <= 2).then(|| std::array::from_fn(|i| window[i] + new[i] - old[i]))
}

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

/// The three rows of a bar, from left to right: one at each end, and one in the middle of the screen, which steps aside
/// only when one of the others needs the room. When nothing helps they are one long row, and never lie on each other.
pub fn rows<K: Copy>(parts: [&[Item<K>]; 3], width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    // Each with the gap behind it.
    let [left, middle, right] = parts.map(|v| v.iter().map(|i| i.w + gap).sum::<f32>());
    let centred = |w: f32| ((width - w + gap) / 2.0).round();
    let (from, to) = (margin + left, (width - margin + gap - right).floor());
    let starts = if from + middle <= to {
        [margin, centred(middle).min(to - middle).max(from), to]
    } else {
        let x = centred(left + middle + right);
        [x, x + left, x + left + middle]
    };
    let mut out = Vec::with_capacity(parts.iter().map(|p| p.len()).sum());
    for (v, mut x) in parts.into_iter().zip(starts) {
        for i in v {
            out.push(Placed { kind: i.kind, x, w: i.w });
            x += i.w + gap;
        }
    }
    out
}

/// A part of a screen: from where and how wide, in twelfths, and which half of the height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Zone {
    pub x: u8,
    pub w: u8,
    pub y: High,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum High {
    Full,
    Top,
    Bottom,
}
const fn zone(x: u8, w: u8, y: High) -> Zone {
    Zone { x, w, y }
}
impl Zone {
    pub fn rect(self, work: Rect) -> Rect {
        let x = |n: u8| (work.x + work.w * n as f32 / 12.0).round();
        let mid = (work.y + work.h / 2.0).round();
        let (top, bottom) = match self.y {
            High::Full => (work.y, work.bottom()),
            High::Top => (work.y, mid),
            High::Bottom => (mid, work.bottom()),
        };
        rect(x(self.x), top, x(self.x + self.w) - x(self.x), bottom - top)
    }
    /// The side of the screen it is reached from.
    fn side(self) -> Side {
        if self.x > 0 && self.x + self.w == 12 {
            Side::Right
        } else {
            Side::Left
        }
    }
    /// Windows has keys for halves and quarters. The rest begins as one of those.
    pub fn plain(self) -> bool {
        self.w == 6 && (self.x == 0 || self.x == 6)
    }
    /// What to press next, with Win, so that Windows puts the window on the side and the height of this zone; nothing when
    /// it is there. `now`: where Windows has it, if it has put it anywhere. One at a time: up maximises a window that is not
    /// on a side yet, and down minimises it.
    pub fn key(self, now: Option<(Side, High)>) -> Option<Arrow> {
        match (now, self.y) {
            (Some((s, y)), to) if s == self.side() => match (y, to) {
                (a, b) if a == b => None,
                // From a quarter back to the half first.
                (High::Top, _) | (High::Full, High::Bottom) => Some(Arrow::Down),
                (High::Bottom, _) | (High::Full, _) => Some(Arrow::Up),
            },
            // From the other side it first comes off.
            _ => Some(if self.side() == Side::Left { Arrow::Left } else { Arrow::Right }),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Neither,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

/// The ways to divide a screen that Windows offers too, in its order: the larger part is on the left. `size`: the screen in units of the interface.
pub fn divisions(size: (f32, f32)) -> &'static [&'static [Zone]] {
    use High::*;
    const WIDE: &[&[Zone]] = &[
        &[zone(0, 6, Full), zone(6, 6, Full)],
        &[zone(0, 8, Full), zone(8, 4, Full)],
        &[zone(0, 6, Full), zone(6, 6, Top), zone(6, 6, Bottom)],
        &[zone(0, 6, Top), zone(6, 6, Top), zone(0, 6, Bottom), zone(6, 6, Bottom)],
        &[zone(0, 4, Full), zone(4, 4, Full), zone(8, 4, Full)],
        &[zone(0, 3, Full), zone(3, 6, Full), zone(9, 3, Full)],
    ];
    const TALL: &[&[Zone]] = &[
        &[zone(0, 12, Top), zone(0, 12, Bottom)],
        &[zone(0, 6, Full), zone(6, 6, Full)],
        &[zone(0, 12, Top), zone(0, 6, Bottom), zone(6, 6, Bottom)],
        &[zone(0, 6, Top), zone(6, 6, Top), zone(0, 6, Bottom), zone(6, 6, Bottom)],
    ];
    match size {
        (w, h) if h > w => TALL,
        // Three beside each other need the room.
        (w, _) if w >= 1800.0 => WIDE,
        _ => &WIDE[..4],
    }
}
/// A small picture of each of them, side by side.
pub const TILE: (f32, f32) = (76.0, 48.0);
const PAD: f32 = 12.0;
const BETWEEN: f32 = 18.0;
pub fn chooser(n: usize) -> (f32, f32) {
    (PAD * 2.0 + n as f32 * (TILE.0 + BETWEEN) - BETWEEN, PAD * 2.0 + TILE.1)
}
/// Where a zone of the picture number `n` is on it.
pub fn small(n: usize, z: Zone) -> Rect {
    z.rect(rect(PAD + n as f32 * (TILE.0 + BETWEEN), PAD, TILE.0, TILE.1)).inset(1.5, 1.5)
}
/// Which picture and which zone in it is at this point. What lies between two belongs to the nearer one.
pub fn choose(all: &[&[Zone]], (x, y): (f32, f32)) -> Option<(usize, usize)> {
    let (w, h) = chooser(all.len());
    if !rect(0.0, 0.0, w, h).contains(x, y) {
        return None;
    }
    let n = (((x - PAD + BETWEEN / 2.0) / (TILE.0 + BETWEEN)).max(0.0) as usize).min(all.len() - 1);
    let far = |z: &Zone| {
        let r = small(n, *z);
        (r.x - x).max(x - r.right()).max(0.0).hypot((r.y - y).max(y - r.bottom()).max(0.0))
    };
    let k = (0..all[n].len()).min_by(|a, b| far(&all[n][*a]).total_cmp(&far(&all[n][*b])))?;
    Some((n, k))
}

/// The part of a screen a window takes when it is let go near an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Snap {
    /// At the sides half of it, in the corners a quarter.
    Zone(Zone),
    /// At the top: all of it.
    Whole,
}
/// `work`: the screen without the bar. The sides are generous, since that is where most windows are taken; the top is not,
/// or one could not move a window up there.
pub fn snap(at: (f32, f32), work: Rect) -> Option<Snap> {
    let (side, corner) = (work.w * 0.1, work.h * 0.2);
    let x = match at.0 {
        x if x < work.x + side => 0,
        x if x >= work.right() - side => 6,
        _ => return (at.1 < work.y + work.h * 0.035).then_some(Snap::Whole),
    };
    let y = match at.1 {
        y if y < work.y + corner => High::Top,
        y if y >= work.bottom() - corner => High::Bottom,
        _ => High::Full,
    };
    Some(Snap::Zone(zone(x, 6, y)))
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

/// Where a dragged island belongs, held with its middle at `x`: of all the places it could have, the one closest to
/// that. `parts` are the rows without it, `now` is where it was, and so is the answer: which row, and which number in it.
/// What the bar looks like in the meantime plays no part, so nothing can jump to and fro.
pub fn drop_at<K: Copy>(parts: [&[Item<K>]; 3], held: Item<K>, x: f32, now: (usize, usize), width: f32, gap: f32, margin: f32) -> (usize, usize) {
    let away = |(z, n): (usize, usize)| {
        let mut all = parts.map(<[_]>::to_vec);
        all[z].insert(n, held);
        let before: usize = all[..z].iter().map(Vec::len).sum();
        let p = rows([&all[0], &all[1], &all[2]], width, gap, margin)[before + n];
        (p.x + p.w / 2.0 - x).abs()
    };
    let places = (0..3).flat_map(|z| (0..=parts[z].len()).map(move |n| (z, n)));
    // On a full bar the end of one row and the beginning of the next are the same place.
    let least = |p: &(usize, usize)| away(*p) - if *p == now { 1.0 } else { 0.0 };
    places.min_by(|a, b| least(a).total_cmp(&least(b))).unwrap_or(now)
}

/// One island of a bar takes a different width, and those it would touch make room. `hold` says which
/// point of it stays where it was: 0 is the left edge, 1 the right one. Who no longer fits is left out.
pub fn grow<K: Copy + PartialEq>(row: &[Placed<K>], who: K, w: f32, hold: f32, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(p) = row.iter().find(|p| p.kind == who) else { return row.to_vec() };
    let last = (width - margin - w).max(margin);
    make_room(row, Placed { x: (p.x + (p.w - w) * hold).round().clamp(margin, last), w, ..*p }, width, gap, margin)
}

/// One island of a bar is somewhere else now, or larger, and the others give way as far as it touches them.
pub fn make_room<K: Copy + PartialEq>(row: &[Placed<K>], new: Placed<K>, width: f32, gap: f32, margin: f32) -> Vec<Placed<K>> {
    let Some(at) = row.iter().position(|p| p.kind == new.kind) else { return row.to_vec() };
    let mut out = vec![new];
    let mut x = new.x;
    for p in row[..at].iter().rev() {
        x = (x - gap - p.w).min(p.x);
        if x < margin {
            break;
        }
        out.insert(0, Placed { x, ..*p });
    }
    let mut x = new.x + new.w + gap;
    for p in &row[at + 1..] {
        x = x.max(p.x);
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

/// `now` is a new order for some of `all`: they share the places they had, and those that are new come last.
pub fn reorder(all: &[String], now: &[String]) -> Vec<String> {
    let mut next = now.iter();
    let mut out: Vec<String> = all.iter().filter_map(|k| if now.contains(k) { next.next() } else { Some(k) }).cloned().collect();
    out.extend(next.cloned());
    out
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

/// Tight bounding box `(x, y, w, h)` covering `boxes`, clamped to `0..w` and `0..h`.
/// Empty input yields `(0, 0, 1, 1)` so an input window stays tiny and never spans the screen.
pub fn input_bounds(boxes: &[(i32, i32, i32, i32, i32)], w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (mw, mh) = (w.max(0), h.max(0));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for &(l, t, r, b, _) in boxes {
        let (l, t, r, b) = (l.clamp(0, mw), t.clamp(0, mh), r.clamp(0, mw), b.clamp(0, mh));
        if r > l && b > t {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        }
    }
    if min_x < max_x && min_y < max_y {
        (min_x, min_y, max_x - min_x, max_y - min_y)
    } else {
        (0, 0, 1, 1)
    }
}

/// How high the window that draws is to be, on a screen of `full`. `rest`: what the bar needs, or `None` while something is open
/// that can be anywhere. It grows at once, and shrinks only when nothing moves any more.
pub fn show_height(now: i32, rest: Option<i32>, full: i32, still: bool) -> i32 {
    let want = rest.map_or(full, |r| r.clamp(1, full.max(1)));
    if want > now || still {
        want
    } else {
        now
    }
}

/// How much of a screen's height is left above the keyboard on it, both as `left, top, right, bottom`.
/// A small keyboard that floats somewhere, or one on another screen, takes nothing.
pub fn above_keyboard(screen: (i32, i32, i32, i32), keyboard: (i32, i32, i32, i32)) -> i32 {
    let (left, top, right, bottom) = screen;
    let whole = bottom - top;
    let across = keyboard.2.min(right) - keyboard.0.max(left);
    let docked = keyboard.1 > top && keyboard.1 < bottom && keyboard.3 >= bottom - 8 && across * 2 > right - left;
    if docked {
        // On a very low screen there is no place for both.
        (keyboard.1 - top).max(whole / 3)
    } else {
        whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_snap_to_the_edges() {
        // Also on a screen to the left of the main one, and one with an odd width.
        for work in [rect(0.0, 0.0, 1920.0, 1130.0), rect(-1367.0, 40.0, 1367.0, 700.0)] {
            let at = |x: f32, y: f32| snap((work.x + work.w * x, work.y + work.h * y), work);
            let (Some(Snap::Zone(l)), Some(Snap::Zone(r))) = (at(0.02, 0.5), at(0.98, 0.5)) else { panic!("no halves") };
            let (l, r) = (l.rect(work), r.rect(work));
            assert_eq!((l.x, r.right(), l.right()), (work.x, work.right(), r.x), "nothing between them, nothing left over");
            assert_eq!((l.h, r.h), (work.h, work.h));
            assert_eq!((at(0.5, 0.01), at(0.5, 0.5), at(0.2, 0.9)), (Some(Snap::Whole), None, None));
            let quarter = |x, y| Some(Snap::Zone(zone(x, 6, y)));
            assert_eq!([at(0.0, 0.0), at(0.99, 0.1), at(0.05, 0.9), at(1.0, 1.0)], [quarter(0, High::Top), quarter(6, High::Top), quarter(0, High::Bottom), quarter(6, High::Bottom)]);
        }
    }
    #[test]
    fn divisions_fill_the_screen() {
        for (size, n) in [((1534.0, 958.0), 4), ((1920.0, 1080.0), 6), ((1080.0, 1920.0), 4)] {
            let all = divisions(size);
            assert_eq!(all.len(), n);
            let work = rect(-1367.0, 13.0, 1367.0, 701.0);
            for (i, d) in all.iter().enumerate() {
                let sum: f32 = d.iter().map(|z| z.rect(work)).map(|r| r.w * r.h).sum();
                assert!((sum - work.w * work.h).abs() < 1.0, "{d:?}");
                for (k, z) in d.iter().enumerate() {
                    let r = small(i, *z);
                    assert_eq!(choose(all, (r.cx(), r.cy())), Some((i, k)));
                }
            }
            let (w, h) = chooser(n);
            assert!(choose(all, (1.0, 1.0)) == Some((0, 0)) && choose(all, (w + 1.0, 5.0)).is_none() && choose(all, (5.0, h + 1.0)).is_none());
        }
    }
    #[test]
    fn keys_lead_to_every_zone() {
        // What Windows 11 does with Win and an arrow.
        type At = Option<(Side, High)>;
        let press = |at: At, k: Arrow| -> At {
            use {Arrow::*, High::*};
            match (at, k) {
                (None, Left) => Some((Side::Left, Full)),
                (None, Right) => Some((Side::Right, Full)),
                (Some((Side::Left, _)), Right) | (Some((Side::Right, _)), Left) => None,
                (Some((s, Full)), Up) => Some((s, Top)),
                (Some((s, Full)), Down) => Some((s, Bottom)),
                (Some((s, Top)), Down) | (Some((s, Bottom)), Up) => Some((s, Full)),
                (at, _) => at,
            }
        };
        let highs = [High::Full, High::Top, High::Bottom];
        let from: Vec<At> = [Side::Left, Side::Right].iter().flat_map(|s| highs.map(|h| Some((*s, h)))).chain([None]).collect();
        for d in [divisions((1920.0, 1080.0)), divisions((1080.0, 1920.0))].concat() {
            for z in d {
                for at in &from {
                    let (mut at, mut n) = (*at, 0);
                    while let Some(k) = z.key(at) {
                        assert!(at.is_some() || matches!(k, Arrow::Left | Arrow::Right));
                        at = press(at, k);
                        n += 1;
                        assert!(n < 4, "{z:?}");
                    }
                    assert_eq!(at, Some((z.side(), z.y)));
                }
            }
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
    fn a_place_is_the_same_seen_from_every_edge() {
        let screen = (1920.0, 1080.0);
        let seat = Seat { at: 100.0, len: 42.0, off: 8.0, deep: 46.0 };
        for (edge, r, anchor, inward) in [
            (Edge::Bottom, rect(100.0, 1026.0, 42.0, 46.0), (0.5, 1.0), (0.0, -3.0)),
            (Edge::Top, rect(100.0, 8.0, 42.0, 46.0), (0.5, 0.0), (0.0, 3.0)),
            (Edge::Left, rect(8.0, 100.0, 46.0, 42.0), (0.0, 0.5), (3.0, 0.0)),
            (Edge::Right, rect(1866.0, 100.0, 46.0, 42.0), (1.0, 0.5), (-3.0, 0.0)),
        ] {
            assert_eq!((edge.place(screen, seat), edge.seat(screen, r)), (r, seat), "{edge:?}");
            assert_eq!((edge.anchor(), edge.inward(3.0)), (anchor, inward), "{edge:?}");
            assert_eq!(edge.turn(edge.turn((3.0, 4.0))), (3.0, 4.0));
            assert_eq!(edge.slide(r, 7.0), edge.place(screen, Seat { at: 7.0, ..seat }));
        }
        assert_eq!((seat.end(), seat.middle(), seat.far()), (142.0, 121.0, 54.0));
    }
    #[test]
    fn a_docked_keyboard_takes_room_and_a_floating_one_does_not() {
        let screen = (0, 0, 2880, 1920);
        assert_eq!(above_keyboard(screen, (0, 1100, 2880, 1920)), 1100);
        assert_eq!(above_keyboard(screen, (1800, 1300, 2700, 1800)), 1920);
        assert_eq!(above_keyboard(screen, (0, 200, 2880, 1920)), 640);
        // Hidden below the edge, and on the screen next to it.
        assert_eq!(above_keyboard(screen, (0, 1920, 2880, 2700)), 1920);
        assert_eq!(above_keyboard(screen, (2880, 1100, 5760, 1920)), 1920);
        assert_eq!(above_keyboard((-1920, -200, 0, 880), (-1920, 500, 0, 880)), 700);
    }
    #[test]
    fn a_maximised_window_follows_the_room() {
        let (all, taskbar, bar) = ([0, 0, 2560, 1440], [0, 0, 2560, 1392], [0, 0, 2560, 1382]);
        assert_eq!(follow_room([-8, -8, 2568, 1400], taskbar, all, 20), Some([-8, -8, 2568, 1448]));
        assert_eq!(follow_room([-8, -8, 2568, 1448], all, bar, 20), Some([-8, -8, 2568, 1390]));
        assert_eq!(follow_room([0, 0, 2560, 1392], taskbar, bar, 20), Some(bar), "without a border");
        // To the other side of the screen, and on a screen to the left of the main one.
        assert_eq!(follow_room([-1928, 352, 8, 1390], [-1920, 360, 0, 1382], [-1920, 418, 0, 1440], 20), Some([-1928, 410, 8, 1448]));
        // It is there already, it is not that large, it was never the size of the room, or nothing has changed.
        assert_eq!(follow_room([-8, -8, 2568, 1400], bar, taskbar, 20), None);
        assert_eq!(follow_room([100, 100, 900, 700], taskbar, all, 20), None);
        assert_eq!(follow_room([-8, -8, 1288, 1400], taskbar, all, 20), None);
        assert_eq!(follow_room([-8, -8, 2568, 1400], taskbar, taskbar, 20), None);
    }
    #[test]
    fn who_is_away_keeps_the_place() {
        let s = |v: &str| v.chars().map(String::from).collect::<Vec<_>>();
        assert_eq!(reorder(&s("axbyc"), &s("cab")), s("cxayb"));
        assert_eq!(reorder(&s("ax"), &s("nam")), s("nxam"));
        assert_eq!(reorder(&[], &s("ab")), s("ab"));
    }
    #[test]
    fn the_drawing_window_is_no_larger_than_the_bar_at_rest() {
        assert_eq!(show_height(1080, Some(94), 1080, true), 94);
        // A panel opens: there is room before it is drawn. It closes: the room stays until it is gone.
        assert_eq!(show_height(94, None, 1080, false), 1080);
        assert_eq!(show_height(1080, Some(94), 1080, false), 1080);
        // A notification makes the pill taller.
        assert_eq!(show_height(94, Some(110), 1080, false), 110);
        assert_eq!(show_height(94, Some(2000), 1080, true), 1080);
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
    fn row(items: &[Item<char>], width: f32) -> Vec<Placed<char>> {
        rows([&[], items, &[]], width, 8.0, 8.0)
    }
    fn names(p: &[Placed<char>]) -> String {
        p.iter().map(|p| p.kind).collect()
    }
    #[test]
    fn the_middle_row_is_centred_whatever_is_in_it() {
        for items in [vec![it('p', 230.0)], vec![it('s', 232.0), it('p', 230.0), it('a', 346.0), it('i', 96.0)], vec![it('p', 200.0), it('a', 300.0)]] {
            // Too narrow a screen loses the same on both sides.
            for w in [1920.0, 400.0] {
                let p = row(&items, w);
                let last = p.last().unwrap();
                assert!(even(&p) && p.len() == items.len(), "{p:?}");
                assert!((p[0].x - (w - last.x - last.w)).abs() <= 1.0, "{p:?}");
            }
        }
    }
    #[test]
    fn the_rows_at_the_ends_stay_there() {
        let (l, m, r) = ([it('d', 100.0)], [it('p', 200.0), it('a', 300.0)], [it('t', 60.0), it('s', 140.0)]);
        let p = rows([&l, &m, &r], 1920.4, 8.0, 8.0);
        assert_eq!((names(&p).as_str(), p[0].x, p[1].x, p[4].x + p[4].w), ("dpats", 8.0, 706.0, 1912.0));
        // Too little room for the middle to be in the middle: it goes as far aside as it has to.
        let p = rows([&l, &m, &r], 900.0, 8.0, 8.0);
        assert_eq!((p[0].x, p[1].x, p[3].x, p[2].x + p[2].w), (8.0, 168.0, 684.0, 676.0));
        for w in (300..2000).step_by(7) {
            for parts in [[&l[..], &m, &r], [&l, &m, &[]], [&[], &m, &r], [&m, &[], &l], [&[], &[], &m]] {
                let p = rows(parts, w as f32, 8.0, 8.0);
                assert!(p.windows(2).all(|w| w[1].x - w[0].x - w[0].w >= 8.0), "{p:?} on {w}");
                let all: f32 = p.iter().map(|p| p.w + 8.0).sum::<f32>() + 8.0;
                assert!(all > w as f32 || p[0].x >= 8.0 && p.iter().all(|p| p.x + p.w <= w as f32 - 8.0), "{p:?} on {w}");
            }
        }
    }
    #[test]
    fn a_dragged_island_takes_the_place_closest_to_the_hand() {
        let (l, m, r) = ([it('d', 100.0)], [it('p', 200.0), it('a', 300.0)], [it('s', 140.0)]);
        let at = |held, parts, x, now| drop_at(parts, held, x, now, 1920.0, 8.0, 8.0);
        let c = |x| at(it('c', 120.0), [&l, &m, &r], x, (1, 2));
        // From one end of the bar to the other.
        let mut way: Vec<_> = (0..1920).map(|x| c(x as f32)).collect();
        way.dedup();
        assert_eq!(way, [(0, 0), (0, 1), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1)]);
        // With nothing at the end yet, it is enough to come closer to that than to the row in the middle.
        assert_eq!(at(it('p', 200.0), [&[], &m[1..], &[]], 350.0, (1, 0)), (0, 0));
        assert_eq!(at(it('p', 200.0), [&[], &m[1..], &[]], 600.0, (1, 0)), (1, 0));
        // What is held at its far end can still be pushed into the corner of a narrow screen.
        let wide = |x, now| drop_at([&[], &[it('s', 230.0), it('p', 230.0)], &[]], it('a', 700.0), x, now, 1366.0, 8.0, 8.0);
        assert_eq!((wide(445.0, (1, 0)), wide(370.0, (1, 0)), wide(1000.0, (1, 0))), ((1, 0), (0, 0), (2, 0)));
        // Where two places are the same nobody moves for nothing.
        let full = |now| drop_at([&[it('d', 400.0)], &[it('p', 392.0)], &[]], it('c', 176.0), 504.0, now, 1000.0, 8.0, 8.0);
        assert_eq!((full((0, 1)), full((1, 0))), ((0, 1), (1, 0)));
    }
    #[test]
    fn neighbours_step_back_from_the_one_that_grows() {
        let r = row(&[it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1200.0);
        let p = grow(&r, 'p', 400.0, 0.5, 1200.0, 8.0, 8.0);
        assert!(even(&p) && p.len() == 3);
        assert_eq!(p[1].x + 200.0, r[1].x + 100.0, "it stays over the same place");
        // The one at the end grows outwards and nobody has to move.
        let p = grow(&r, 's', 300.0, 1.0, 1200.0, 8.0, 8.0);
        assert_eq!((p[0].x + p[0].w, p[1], p[2]), (r[0].x + r[0].w, r[1], r[2]));
    }
    #[test]
    fn a_panel_at_one_end_leaves_the_others_alone_until_it_touches_them() {
        let r = rows([&[it('d', 100.0)], &[it('p', 200.0)], &[it('t', 60.0), it('s', 140.0)]], 1920.0, 8.0, 8.0);
        let p = grow(&r, 's', 400.0, 1.0, 1920.0, 8.0, 8.0);
        assert_eq!((&p[..2], p[2].x, p[3].x), (&r[..2], 1444.0, 1512.0));
        let p = grow(&r, 'd', 1000.0, 0.0, 1920.0, 8.0, 8.0);
        assert_eq!((p[0].x, p[1].x, &p[2..]), (8.0, 1016.0, &r[2..]));
    }
    #[test]
    fn what_grows_stays_on_the_screen() {
        let r = row(&[it('w', 100.0), it('s', 200.0), it('p', 200.0), it('a', 300.0)], 1000.0);
        let p = grow(&r, 's', 400.0, 1.0, 1000.0, 8.0, 8.0);
        assert_eq!(p[0], Placed { kind: 's', x: 8.0, w: 400.0 });
        assert!(even(&p) && p.last().unwrap().x + p.last().unwrap().w <= 992.0);
        assert_eq!(names(&p), "spa", "the outermost gives way");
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
    #[test]
    fn input_bounds_tightly_wraps_active_regions() {
        assert_eq!(input_bounds(&[], 1920, 1080), (0, 0, 1, 1));
        assert_eq!(input_bounds(&[(500, 500, 500, 520, 0), (-50, -50, -10, -10, 0)], 1920, 1080), (0, 0, 1, 1));
        let bar_and_panel = [(400, 1020, 1520, 1080, 20), (760, 420, 1160, 1020, 24)];
        let b = input_bounds(&bar_and_panel, 1920, 1080);
        assert_eq!(b, (400, 420, 1120, 660));
        assert!(b.2 < 1920 && b.3 < 1080);
        assert_eq!(input_bounds(&[(-40, 1030, 2000, 1120, 18)], 1920, 1080), (0, 1030, 1920, 50));
    }
}
