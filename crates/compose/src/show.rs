//! What moves along the bar to music. Everything is painted once and white; the compositor slides and stretches it and
//! puts the colours in, so it costs the program no more than telling five numbers now and then.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, single, span, ui_color, wander, Glass};
use smooth_shapes::color::Color;
use smooth_shapes::rect;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

/// A ribbon that repeats after `length` and moves `speed` in a second. `at`: how far its edges are from the middle.
/// Sizes here and in `Bars` are units of the interface.
pub struct Ribbon<'a> {
    pub length: f32,
    pub speed: f32,
    pub level: usize,
    pub at: &'a dyn Fn(f32) -> (f32, f32),
}
/// `high`: how high the bar of that number gets, 0–1. `by`: which two levels move the bars of a part, and how much of the
/// second; three kinds of them alternate.
pub struct Bars<'a> {
    pub parts: usize,
    pub strength: f32,
    pub high: &'a dyn Fn(usize) -> f32,
    pub by: &'a dyn Fn(usize, usize) -> (usize, usize, f32),
}
pub struct Plan<'a> {
    /// The strip, in pixels of the overlay.
    pub at: smooth_shapes::Rect,
    pub scale: f32,
    /// The bar is at the top, so bars hang.
    pub hangs: bool,
    /// Where the colours lie, 0–1.
    pub stops: &'a [f32],
    pub ribbons: Vec<Ribbon<'a>>,
    /// They swell when plucked instead of changing sides.
    pub pulse: bool,
    pub bars: Option<Bars<'a>>,
    /// How strongly the islands glow.
    pub halo: Option<f32>,
    /// How much of it shows through the islands.
    pub through: Option<f32>,
    /// Islands higher than this are panels, and stay as they are.
    pub island: f32,
}

const LEVEL: [&str; 5] = ["a", "b", "c", "d", "e"];
/// How far the glow reaches, and the corner of its picture.
const REACH: f32 = 11.0;
const CORNER: f32 = 17.0;

pub struct Show {
    /// Belongs behind the islands.
    pub visual: ContainerVisual,
    inner: ContainerVisual,
    props: CompositionPropertySet,
    gfx: Rc<Gfx>,
    at: smooth_shapes::Rect,
    stops: Vec<f32>,
    halo: Option<(f32, CompositionNineGridBrush)>,
    reach: f32,
    /// How much of it shows through the islands, and the picture of it.
    picture: Option<(f32, CompositionVisualSurface)>,
    island: f32,
    strings: usize,
    pulse: bool,
    /// They own the pictures.
    _layers: Vec<Layer>,
}

impl Show {
    pub fn new(gfx: &Rc<Gfx>, p: &Plan, colours: &[Color]) -> Result<Show> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in LEVEL.iter().chain(&["on", "m"]) {
            props.InsertScalar(&HSTRING::from(*n), 0.0)?;
        }
        for (i, col) in ends(colours).enumerate() {
            props.InsertColor(&HSTRING::from(format!("c{i}")), ui_color(col))?;
        }
        let (visual, inner) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        for v in [&visual, &inner] {
            v.SetSize(v2(p.at.w, p.at.h))?;
        }
        visual.SetOffset(v3(p.at.x, p.at.y))?;
        inner.SetOpacity(0.0)?;
        // To be seen in several places it is drawn once, and all of them show that picture.
        let picture = match p.through {
            None => {
                visual.Children()?.InsertAtTop(&inner)?;
                None
            }
            Some(k) => {
                let whole = c.CreateContainerVisual()?;
                whole.SetSize(v2(p.at.w, p.at.h))?;
                whole.Children()?.InsertAtTop(&inner)?;
                let s = c.CreateVisualSurface()?;
                s.SetSourceVisual(&whole)?;
                s.SetSourceSize(v2(p.at.w, p.at.h))?;
                let b = c.CreateSurfaceBrushWithSurface(&s)?;
                b.SetStretch(CompositionStretch::None)?;
                b.SetHorizontalAlignmentRatio(0.0)?;
                b.SetVerticalAlignmentRatio(0.0)?;
                let v = c.CreateSpriteVisual()?;
                v.SetSize(v2(p.at.w, p.at.h))?;
                v.SetBrush(&b)?;
                visual.Children()?.InsertAtTop(&v)?;
                Some((k, s))
            }
        };
        let mut s = Show {
            visual,
            inner,
            props,
            gfx: gfx.clone(),
            at: p.at,
            stops: p.stops.to_vec(),
            halo: None,
            reach: (REACH * p.scale).round(),
            picture,
            island: p.island,
            strings: 0,
            pulse: p.pulse,
            _layers: vec![],
        };
        if let Some(b) = &p.bars {
            s.bars(b, p.scale, p.hangs)?;
        }
        for r in &p.ribbons {
            s.ribbon(r, p.scale)?;
        }
        if let Some(k) = p.halo {
            let inset = s.reach + (CORNER * p.scale).round();
            let n = inset as u32 * 2 + 2;
            let l = gfx.layer()?;
            l.paint(n as f32, n as f32, 1.0, |q| q.raw(n, n, &glow_pixels(n, s.reach, inset - s.reach, p.scale)))?;
            l.stretch()?;
            let nine = c.CreateNineGridBrush()?;
            nine.SetInsets(inset)?;
            nine.SetSource(l.brush())?;
            s.halo = Some((k, nine));
            s._layers.push(l);
        }
        Ok(s)
    }

    fn expr(&self, e: &str) -> Result<ExpressionAnimation> {
        let e = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("p"), &self.props)?;
        Ok(e)
    }
    /// The colours as they lie along the bar, for something that begins at `from` and ends at `to`.
    fn gradient(&self, from: f32, to: f32) -> Result<CompositionLinearGradientBrush> {
        let c = &self.gfx.compositor;
        let g = c.CreateLinearGradientBrush()?;
        let x = |i: usize| self.stops[i] * self.at.w;
        let last = self.stops.len() - 1;
        let a = (0..last).rev().find(|i| x(*i) <= from).unwrap_or(0);
        let b = (1..=last).find(|i| x(*i) >= to).unwrap_or(last);
        g.SetMappingMode(CompositionMappingMode::Absolute)?;
        g.SetStartPoint(v2(x(a) - from, 0.0))?;
        g.SetEndPoint(v2(x(b) - from, 0.0))?;
        for i in a..=b {
            let s = c.CreateColorGradientStopWithOffsetAndColor((x(i) - x(a)) / (x(b) - x(a)), ui_color(Color::WHITE))?;
            s.StartAnimation(h!("Color"), &self.expr(&format!("p.c{i}"))?)?;
            g.ColorStops()?.Append(&s)?;
        }
        Ok(g)
    }
    fn masked(&self, colour: &CompositionLinearGradientBrush, mask: &impl Interface) -> Result<SpriteVisual> {
        let b = self.gfx.compositor.CreateMaskBrush()?;
        b.SetSource(colour)?;
        b.SetMask(&mask.cast::<CompositionBrush>()?)?;
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.SetBrush(&b)?;
        Ok(v)
    }

    /// One fixed shape, long enough to be pushed along until it repeats. Louder is higher.
    fn ribbon(&mut self, r: &Ribbon, scale: f32) -> Result<()> {
        const STEP: f32 = 6.0;
        let (w, h) = (self.at.w / scale, self.at.h / scale);
        let mid = h / 2.0;
        let l = self.gfx.layer()?;
        l.paint(w + r.length, h, scale, |p| {
            let n = ((w + r.length) / STEP) as i32 + 2;
            let (up, down): (Vec<_>, Vec<_>) = (-1..=n)
                .map(|i| {
                    let x = i as f32 * STEP;
                    let (a, b) = (r.at)(x);
                    ((x, mid + a), (x, mid + b))
                })
                .unzip();
            let inside: Vec<_> = up.iter().chain(down.iter().rev()).copied().collect();
            p.line(&inside, 0.0, Color::WHITE.alpha(0.2));
            for side in [&up, &down] {
                for (width, a) in [(7.0, 0.16), (4.0, 0.3), (2.2, 0.95)] {
                    p.line(side, width, Color::WHITE.alpha(a));
                }
            }
        })?;
        let c = &self.gfx.compositor;
        let far = r.length * scale;
        let (from, to) = if r.speed > 0.0 { (0.0, -far) } else { (-far, 0.0) };
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(0.0, from)?;
        a.InsertKeyFrameWithEasingFunction(1.0, to, &c.CreateLinearEasingFunction()?)?;
        a.SetDuration(span(Duration::from_secs_f32(r.length / r.speed.abs())))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        let b = l.brush();
        b.StartAnimation(h!("Offset.X"), &a)?;
        b.SetCenterPoint(v2(0.0, self.at.h / 2.0))?;
        // A string: it swings through the middle from one side to the other whenever it is plucked, further when it is loud.
        // Music is seldom quiet, so only the upper part of the level counts.
        let n = self.strings;
        self.strings += 1;
        let first = if self.pulse {
            0.0
        } else if n % 2 == 0 {
            1.0
        } else {
            -1.0
        };
        self.props.InsertScalar(&HSTRING::from(format!("s{n}")), first)?;
        let loud = format!("Clamp((p.{} - 0.3) / 0.5, 0, 1)", LEVEL[r.level]);
        let tall = if self.pulse {
            format!("((0.25 + 0.75 * p.m) * (0.12 + 0.28 * {loud} + 0.6 * p.s{n}))")
        } else {
            format!("Clamp(p.s{n} * 0.96 * (0.25 + 0.75 * p.m) * (0.45 + 0.55 * {loud}), -1.05, 1.05)")
        };
        b.StartAnimation(h!("Scale.Y"), &self.expr(&tall)?)?;
        let v = self.masked(&self.gradient(0.0, self.at.w)?, b)?;
        v.SetSize(v2(self.at.w, self.at.h))?;
        self.inner.Children()?.InsertAtTop(&v)?;
        self._layers.push(l);
        // Squeezed flat the picture has no lines left, so a straight one takes their place on the way through.
        let l = self.gfx.layer()?;
        let high = 10.0;
        l.paint(4.0, high, scale, |p| {
            for (width, a) in [(7.0, 0.16), (4.0, 0.3), (1.7, 0.95)] {
                p.fill(rect(-4.0, (high - width) / 2.0, 12.0, width), 0.0, Color::WHITE.alpha(a));
            }
        })?;
        l.stretch()?;
        let v = self.masked(&self.gradient(0.0, self.at.w)?, l.brush())?;
        let high = (high * scale).ceil();
        v.SetSize(v2(self.at.w, high))?;
        v.SetOffset(v3(0.0, (self.at.h - high) / 2.0))?;
        v.StartAnimation(h!("Opacity"), &self.expr(&format!("Clamp(1 - Abs({tall}) / 0.3, 0, 1)"))?)?;
        self.inner.Children()?.InsertAtTop(&v)?;
        self._layers.push(l);
        Ok(())
    }

    /// Three pictures of every third bar each. Parts of them are stretched.
    fn bars(&mut self, b: &Bars, scale: f32, hangs: bool) -> Result<()> {
        let (w, h) = (self.at.w, self.at.h);
        let step = (8.8 * scale).round().max(4.0);
        let thick = (step * 0.45).round();
        let n = (w / step).ceil() as usize;
        let kinds = (0..3)
            .map(|kind| {
                let l = self.gfx.layer()?;
                l.paint(w, h, 1.0, |p| {
                    for i in (kind..n).step_by(3) {
                        let high = (h - 4.0 * scale) * (b.high)(i);
                        let x = i as f32 * step + ((step - thick) / 2.0).round();
                        for (more, a) in [(2.0 * scale, b.strength * 0.2), (0.0, b.strength)] {
                            // The end at the edge is not to be seen.
                            let (y, tall) = if hangs { (-thick, high + thick + more) } else { (h - high - more, high + thick + more) };
                            p.fill(rect(x - more, y, thick + 2.0 * more, tall), thick / 2.0 + more, Color::WHITE.alpha(a));
                        }
                    }
                })?;
                Ok(l)
            })
            .collect::<Result<Vec<_>>>()?;
        let edge = |part: usize| ((part * n / b.parts) as f32 * step).min(w);
        for part in 0..b.parts {
            let (from, to) = (edge(part), if part + 1 == b.parts { w } else { edge(part + 1) });
            if to <= from {
                continue;
            }
            let colour = self.gradient(from, to)?;
            for (kind, l) in kinds.iter().enumerate() {
                let mask = l.view()?;
                mask.SetOffset(v2(-from, 0.0))?;
                let v = self.masked(&colour, &mask)?;
                v.SetSize(v2(to - from, h))?;
                v.SetOffset(v3(from, 0.0))?;
                v.SetCenterPoint(v3(0.0, if hangs { 0.0 } else { h }))?;
                let (x, y, t) = (b.by)(part, kind);
                v.StartAnimation(h!("Scale.Y"), &self.expr(&format!("0.07 + 0.93 * Min(1, 0.3 + p.m) * (p.{} * {} + p.{} * {t})", LEVEL[x], 1.0 - t, LEVEL[y]))?)?;
                self.inner.Children()?.InsertAtTop(&v)?;
            }
        }
        self._layers.extend(kinds);
        Ok(())
    }

    /// Let an island take part. `n`: any number, so that not all of them do the same.
    pub fn dress(&self, g: &Glass, n: usize) -> Result<()> {
        g.undress()?;
        let flat = format!("Clamp(({} - g.h) / {}, 0, 1)", self.island * 1.5, self.island * 0.4);
        let c = &self.gfx.compositor;
        if let Some((k, s)) = &self.picture {
            // No larger than the island: what is cut off would cost as much as what is seen.
            let b = c.CreateSurfaceBrushWithSurface(s)?;
            b.SetStretch(CompositionStretch::None)?;
            b.SetHorizontalAlignmentRatio(0.0)?;
            b.SetVerticalAlignmentRatio(0.0)?;
            b.StartAnimation(h!("Offset"), &g.expr(&HSTRING::from(format!("Vector2({} - g.px + g.w * g.ax, {} - g.py + g.h * g.ay)", self.at.x, self.at.y)))?)?;
            let v = c.CreateSpriteVisual()?;
            v.SetBrush(&b)?;
            v.StartAnimation(h!("Offset"), &g.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            v.StartAnimation(h!("Size"), &g.expr(h!("Vector2(g.w, g.h)"))?)?;
            v.StartAnimation(h!("Opacity"), &g.expr(&HSTRING::from(format!("{k} * {flat}")))?)?;
            g.inside(&v)?;
        }
        if let Some((k, nine)) = &self.halo {
            let r = self.reach;
            let colour = self.gradient(0.0, self.at.w)?;
            colour.StartAnimation(h!("Offset"), &g.expr(&HSTRING::from(format!("Vector2(g.w * g.ax - g.px + {r}, 0)")))?)?;
            let v = self.masked(&colour, nine)?;
            v.StartAnimation(h!("Offset"), &g.expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - {r}, 0)")))?)?;
            v.StartAnimation(h!("Size"), &g.expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)?;
            let e = g.expr(&HSTRING::from(format!("{k} * p.on * (0.35 + 0.65 * p.{}) * {flat}", LEVEL[n % 5])))?;
            e.SetReferenceParameter(h!("p"), &self.props)?;
            v.StartAnimation(h!("Opacity"), &e)?;
            g.around(&v)?;
        }
        Ok(())
    }

    /// Loudness of each part of the music, 0–1; it is reached in `time`.
    pub fn set(&self, levels: &[f32; 5], time: Duration) -> Result<()> {
        LEVEL.iter().zip(levels).try_for_each(|(n, v)| self.go(n, v.clamp(0.0, 1.0), time))
    }
    fn go(&self, name: &str, v: f32, time: Duration) -> Result<()> {
        let c = &self.gfx.compositor;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrameWithEasingFunction(1.0, v, &c.CreateLinearEasingFunction()?)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        self.props.StartAnimation(&HSTRING::from(name), &a)
    }
    /// A ribbon goes to the other side. It gets there on a spring, so it swings on for a moment. Or it swells at once and
    /// sinks slowly, but only on a `beat`.
    pub fn pluck(&self, n: usize, up: bool, beat: bool) -> Result<()> {
        if n >= self.strings || self.pulse && !beat {
            return Ok(());
        }
        let name = HSTRING::from(format!("s{n}"));
        let c = &self.gfx.compositor;
        if self.pulse {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrame(0.08, 1.0)?;
            a.InsertKeyFrameWithEasingFunction(1.0, 0.0, &c.CreateCubicBezierEasingFunction(v2(0.3, 0.3), v2(0.6, 1.0))?)?;
            a.SetDuration(span(Duration::from_millis(620)))?;
            return self.props.StartAnimation(&name, &a);
        }
        let a = c.CreateSpringScalarAnimation()?;
        a.SetDampingRatio(0.55)?;
        a.SetPeriod(span(Duration::from_millis(34)))?;
        a.SetFinalValue(&single(if up { 1.0 } else { -1.0 })?)?;
        self.props.StartAnimation(&name, &a)
    }
    /// Move slowly without any music to follow, or stop that. What is heard next takes over by itself.
    pub fn calm(&self, on: bool) -> Result<()> {
        // Times that do not fit each other, so that it does not look like a pattern.
        for (n, t) in LEVEL.iter().zip([5300, 7100, 6100, 8300, 4700]) {
            if on {
                wander(&self.props, &HSTRING::from(*n), "0.55", Duration::from_millis(t))?;
            } else {
                self.go(n, 0.0, Duration::from_millis(250))?;
            }
        }
        for n in 0..self.strings {
            let name = HSTRING::from(format!("s{n}"));
            if on {
                wander(&self.props, &name, if self.pulse { "0.6" } else { "-this.StartingValue" }, Duration::from_millis(7000 + 1700 * n as u64))?;
            } else {
                let home = if self.pulse { 0.0 } else { [1.0, -1.0][n % 2] };
                self.go(&format!("s{n}"), home, Duration::from_millis(300))?;
            }
        }
        Ok(())
    }
    /// How far it moves, 0–1.
    pub fn swing(&self, v: f32, time: Duration) -> Result<()> {
        self.go("m", v, time)
    }
    pub fn colours(&self, colours: &[Color], time: Duration) -> Result<()> {
        let c = &self.gfx.compositor;
        for (i, col) in ends(colours).enumerate() {
            let a = c.CreateColorKeyFrameAnimation()?;
            a.InsertKeyFrame(1.0, ui_color(col))?;
            a.SetDuration(span(time.max(Duration::from_millis(1))))?;
            self.props.StartAnimation(&HSTRING::from(format!("c{i}")), &a)?;
        }
        Ok(())
    }
    pub fn show(&self, on: bool, time: Duration) -> Result<()> {
        let k = on as u8 as f32;
        fade(&self.inner, None, k, time, Duration::ZERO)?;
        self.go("on", k, time)
    }
}

/// It fades out towards the ends of the bar.
fn ends(colours: &[Color]) -> impl Iterator<Item = Color> + '_ {
    colours.iter().enumerate().map(|(i, c)| if i == 0 || i + 1 == colours.len() { c.alpha(0.12) } else { *c })
}

/// A glow around a rounded box: strongest at its edge, and hardly any inside.
fn glow_pixels(n: u32, reach: f32, corner: f32, scale: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (qx, qy) = ((x as f32 + 0.5 - half).abs() - edge + corner, (y as f32 + 0.5 - half).abs() - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            let soft = (1.0 - (d / reach).clamp(0.0, 1.0)).powi(2) * 0.6;
            let line = (1.0 - (d / (1.8 * scale)).clamp(0.0, 1.0)) * 0.4;
            let a = ((soft + line) * (1.0 + d.min(0.0) / (3.0 * scale)).max(0.0) * 255.0).round() as u8;
            out.extend_from_slice(&[a; 4]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_glows_around_and_not_inside() {
        let n = 64;
        let p = glow_pixels(n, 11.0, 20.0, 1.0);
        let at = |x: u32, y: u32| p[((y * n + x) * 4) as usize];
        assert!(at(32, 0) < 8 && at(0, 0) == 0 && at(32, 32) == 0);
        assert!(at(32, 10) > 200 && at(32, 10) > at(32, 6) && at(32, 6) > at(32, 2));
    }
}
