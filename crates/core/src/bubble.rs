//! The bubble Windows shows when the volume or the brightness changes. The keys for the volume never get as far as Windows,
//! but a gesture on the touchpad, a button on a headset and the keys for the brightness do, and then both the bubble and the
//! pill would have something to say.
use std::time::{Duration, Instant};

/// Windows uses the same window for both and more. It is about the one that changed at the same time.
const TOGETHER: Duration = Duration::from_millis(400);
/// A gesture goes on for a while, and at its end, all the way up or down, nothing changes any more.
const GOES_ON: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Volume,
    Brightness,
}

/// Whether the change or the window comes first is up to chance, so both are remembered.
#[derive(Debug, Default)]
pub struct Bubble {
    changed: Option<(Level, Instant)>,
    window: Option<Instant>,
    /// When the pill last took over.
    taken: Option<Instant>,
}
impl Bubble {
    /// Something has changed. Given back when the pill should say so, and not Windows.
    pub fn changed(&mut self, what: Level, now: Instant) -> Option<Level> {
        self.changed = Some((what, now));
        self.take(now)
    }
    /// Windows has shown its window. What it is about, if that is known.
    pub fn window(&mut self, now: Instant) -> Option<Level> {
        self.window = Some(now);
        self.take(now)
    }
    fn take(&mut self, now: Instant) -> Option<Level> {
        let (what, changed) = self.changed?;
        let within = |t: Option<Instant>, d| t.is_some_and(|t| now.saturating_duration_since(t) <= d);
        let ours = within(Some(changed), TOGETHER) && within(self.window, TOGETHER) || within(self.taken, GOES_ON);
        if ours {
            self.taken = Some(now);
        }
        ours.then_some(what)
    }
}

#[cfg(test)]
mod tests {
    use super::Level::*;
    use super::*;
    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }
    #[test]
    fn whichever_comes_first() {
        let t = Instant::now();
        for what in [Volume, Brightness] {
            let mut b = Bubble::default();
            assert_eq!((b.changed(what, t), b.window(at(t, 40))), (None, Some(what)));
            let mut b = Bubble::default();
            assert_eq!((b.window(t), b.changed(what, at(t, 40))), (None, Some(what)));
        }
    }
    /// A program that sets the volume by itself has no bubble, nor has a screen that gets darker on battery.
    #[test]
    fn one_without_the_other() {
        let t = Instant::now();
        for what in [Volume, Brightness] {
            let mut b = Bubble::default();
            assert_eq!((b.changed(what, t), b.changed(what, at(t, 100))), (None, None));
            assert_eq!((b.window(at(t, 2000)), b.window(at(t, 2100))), (None, None));
        }
    }
    #[test]
    fn a_gesture_that_goes_on() {
        let t = Instant::now();
        let mut b = Bubble::default();
        b.window(t);
        // Windows shows its window once, and the volume changes many times.
        assert!((0..20).all(|i| b.changed(Volume, at(t, 20 + i * 300)) == Some(Volume)));
        // As loud as it gets: only the window comes back.
        assert_eq!(b.window(at(t, 6500)), Some(Volume));
        assert_eq!(b.window(at(t, 8500)), None, "that is something else");
    }
    #[test]
    fn one_after_the_other() {
        let t = Instant::now();
        let mut b = Bubble::default();
        b.window(t);
        assert_eq!(b.changed(Volume, at(t, 20)), Some(Volume));
        assert_eq!(b.changed(Brightness, at(t, 600)), Some(Brightness));
        assert_eq!(b.window(at(t, 640)), Some(Brightness));
    }
}
