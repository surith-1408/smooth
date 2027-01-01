//! Small cards that come up while the pointer rests on an island: the few things one looks for most, and
//! nothing that has to be read. A click on the island still opens all of it.
use super::bar::*;
use super::{home, widgets};
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Island;
use smooth_core::date::minutes;
use smooth_core::i18n::{capital, span, tr};
use smooth_core::{rect, Rect};
use smooth_platform::stats::By;

const PAD: f32 = 14.0;
const HEAD: f32 = 26.0;
const ROW: f32 = 28.0;
/// How many programs, events and tasks fit on a card.
const FEW: usize = 3;
const EVENTS: usize = 4;

/// The card for what an island would open, if there is one.
pub fn of(st: &State, act: &Act, from: Island, monitor: isize) -> Option<Peek> {
    let Act::Toggle(w) = act else { return None };
    match w {
        What::Home | What::Player if from == Island::Pill && st.pill(monitor) == Pill::Media => Some(Peek::Media),
        What::Home => Some(Peek::Today),
        What::Weather => Some(Peek::Weather),
        What::Quick(_) => Some(Peek::System),
        What::Widget(i) if !matches!(i, Island::Apps | Island::Wallpaper) => Some(Peek::Widget(*i)),
        _ => None,
    }
}

fn todos(st: &State) -> impl Iterator<Item = &smooth_core::store::Todo> {
    st.to_do().map(|t| t.1).filter(|t| !t.done)
}
fn open(st: &State) -> impl Iterator<Item = &smooth_core::store::Todo> {
    smooth_core::deadlines::order(&st.todos).into_iter().map(|i| &st.todos[i]).filter(|t| !t.done)
}
fn limits(st: &State) -> usize {
    widgets::plans(st).map(|p| p.windows.len()).sum::<usize>().min(6)
}

pub fn size(st: &State, p: Peek) -> (f32, f32) {
    let rows = |n: usize| PAD * 2.0 + HEAD + n.max(1) as f32 * ROW;
    match p {
        Peek::Media => (380.0, 116.0 + 16.0),
        Peek::Today => {
            let more = todos(st).count().min(FEW);
            (300.0, rows(st.agenda(st.today()).len().min(EVENTS)) + if more > 0 { 8.0 + more as f32 * ROW } else { 0.0 })
        }
        Peek::Weather => (330.0, PAD * 2.0 + HEAD + 20.0 + 70.0),
        Peek::System => (280.0, PAD * 2.0 + 34.0 + 8.0 + ROW * (1 + st.battery.is_some() as usize) as f32),
        Peek::Widget(i) => match i {
            Island::Cpu => (280.0, rows(FEW) + 50.0),
            Island::Memory => (280.0, rows(FEW)),
            Island::Disk => (280.0, rows(st.stats.disks.len().min(EVENTS))),
            Island::Ai => (300.0, rows(limits(st))),
            Island::ScreenTime => (260.0, rows(st.screen.top(st.today(), FEW).len())),
            Island::Deadlines => (300.0, rows(open(st).count().min(EVENTS))),
            _ => (250.0, rows(2)),
        },
    }
}

fn head(ui: &mut Ui, a: &mut Rect, s: &str, right: &str) {
    let mut h = a.cut_top(HEAD);
    h.h -= 6.0;
    let w = ui.p.measure(right, 12.5, 600) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 600, ui.c.dim);
    ui.text(s, h, 13.5, 600, ui.c.text);
}
/// One line: what, and how much.
fn line(ui: &mut Ui, r: Rect, what: &str, much: &str) {
    let mut r = r;
    let w = ui.p.measure(much, 12.5, 600) + 6.0;
    ui.right(much, r.cut_right(w), 12.5, 600, ui.c.text);
    ui.text(what, r, 12.5, 400, ui.c.dim);
}
/// The same with a bar between them.
fn level(ui: &mut Ui, mut r: Rect, what: &str, v: f32, shown: f32, much: &str) {
    let c = ui.c;
    ui.right(much, r.cut_right(62.0), 12.5, 600, c.text);
    ui.text(what, r.cut_left(104.0), 12.5, 400, c.dim);
    let b = rect(r.x + 6.0, r.cy() - 3.0, r.w - 10.0, 6.0);
    ui.p.fill(b, 3.0, load_track(&c, v));
    if shown > 0.0 {
        ui.p.fill(rect(b.x, b.y, (b.w * shown.min(1.0)).max(6.0), b.h), 3.0, load_color(&c, v));
    }
}

pub fn draw(ui: &mut Ui, p: Peek) {
    let (st, c) = (ui.st, ui.c);
    let whole = ui.p.area();
    let mut a = whole.inset(PAD, PAD);
    match p {
        Peek::Media => home::media(ui, whole.inset(8.0, 8.0)),
        Peek::Today => today(ui, a),
        Peek::Weather => {
            let Some(w) = &st.weather else { return };
            let day = w.days.first().map_or(String::new(), |d| format!("{} / {}", degrees(st, d.low), degrees(st, d.high)));
            head(ui, &mut a, &format!("{}  {}", degrees(st, w.temp), widgets::sky_name(w.sky)), &day);
            ui.text(&format!("{} {}", tr("Feels like"), degrees(st, w.feels)), a.cut_top(20.0), 12.0, 400, c.dim);
            for (r, h) in a.columns(6, 0.0).into_iter().zip(w.hours.iter().skip(1).step_by(2)) {
                ui.center(&st.clock(h.hour as i64 * 60), rect(r.x, r.y + 4.0, r.w, 14.0), 10.5, 400, c.faint);
                ui.p.text(sky_glyph(h.sky, h.light), rect(r.x, r.y + 19.0, r.w, 20.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
                ui.center(&degrees(st, h.temp), rect(r.x, r.y + 40.0, r.w, 16.0), 12.5, 600, c.text);
                ui.center(&if h.rain >= 10.0 { smooth_core::i18n::percent(h.rain.round()) } else { String::new() }, rect(r.x, r.y + 56.0, r.w, 13.0), 10.0, 400, c.accent);
            }
        }
        Peek::System => {
            ui.slider(a.cut_top(34.0), if st.sound.muted { 0.0 } else { st.sound.volume }, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
            a.cut_top(8.0);
            let mut r = a.cut_top(ROW);
            ui.p.icon(net_glyph(st), r.cut_left(24.0), 14.0, if st.net.online { c.text } else { c.dim });
            ui.text(if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, r, 12.5, 400, c.text);
            if let Some(b) = &st.battery {
                let mut r = a.cut_top(ROW);
                ui.p.icon(battery_glyph(b), r.cut_left(24.0), 16.0, c.text);
                let left = b.minutes.map_or(String::new(), |m| format!("{} {}", span(m as i64 * 60), tr("left")));
                line(ui, r, &left, &format!("{}%", b.percent));
            }
        }
        Peek::Widget(i) => widget(ui, a, i),
    }
}

fn today(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, &capital(&st.long_date(st.today())), "");
    let list = st.agenda(st.today());
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(ROW), 12.5, 400, c.dim);
    }
    // What is still to come matters more than what is over.
    let over = |e: &Entry| e.1.max(e.0) < st.now;
    let from = list.iter().take_while(|e| over(e)).count().min(list.len().saturating_sub(EVENTS));
    for e in list.iter().skip(from).take(EVENTS) {
        let mut r = a.cut_top(ROW);
        let col = if over(e) { c.faint } else { c.accent };
        ui.p.fill(rect(r.x, r.y + 6.0, 3.0, r.h - 12.0), 1.5, col);
        r.cut_left(11.0);
        let when = if e.1 - e.0 >= 86400 { tr("All day").to_string() } else { st.clock(minutes(e.0)) };
        ui.text(&when, r.cut_left(60.0), 12.5, 600, c.dim);
        ui.text(&e.2, r, 12.5, 400, if over(e) { c.dim } else { c.text });
    }
    if todos(st).next().is_some() {
        a.cut_top(8.0);
        for t in todos(st).take(FEW) {
            let mut r = a.cut_top(ROW);
            ui.p.icon(g::TODO, r.cut_left(22.0), 12.0, c.faint);
            ui.text(&t.text, r, 12.5, 400, c.text);
        }
    }
}

fn widget(ui: &mut Ui, mut a: Rect, i: Island) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.stats;
    match i {
        Island::Memory => {
            head(ui, &mut a, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            widgets::few(ui, a, By::Memory, FEW, ROW);
        }
        Island::Cpu => {
            head(ui, &mut a, tr("Processor"), &percent(s.cpu));
            let mut h: Vec<f32> = st.cpu.iter().copied().collect();
            while h.len() < 60 {
                h.insert(0, 0.0);
            }
            ui.p.chart(a.cut_top(42.0), &h, 1.8, load_color(&c, s.cpu), true);
            a.cut_top(8.0);
            widgets::few(ui, a, By::Cpu, FEW, ROW);
        }
        Island::Disk => {
            head(ui, &mut a, tr("Disks"), tr("free"));
            for d in s.disks.iter().take(EVENTS) {
                let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
                let name = if d.label.is_empty() { format!("{}:", d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                level(ui, a.cut_top(ROW), &name, v, v, &bytes(d.free));
            }
        }
        Island::Network => {
            head(ui, &mut a, if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, "");
            line(ui, a.cut_top(ROW), tr("Download"), &speed(&st.cfg.bar, s.down));
            line(ui, a.cut_top(ROW), tr("Upload"), &speed(&st.cfg.bar, s.up));
        }
        Island::Ai => {
            head(ui, &mut a, tr("AI limits"), "");
            if limits(st) == 0 {
                ui.text(tr("No numbers yet"), a.cut_top(ROW), 12.5, 400, c.dim);
            }
            let all = widgets::plans(st).flat_map(|p| p.windows.iter().map(move |w| (p, w)));
            for (p, w) in all.take(limits(st)) {
                let w = w.current(utc(st));
                let v = w.used / 100.0;
                let shown = st.cfg.ai.shown(v);
                level(ui, a.cut_top(ROW), &format!("{} · {}", p.name, widgets::window_name(&w)), v, shown, &percent(shown));
            }
        }
        Island::ScreenTime => {
            head(ui, &mut a, tr("Screen time"), &span(st.screen.total(st.today())));
            for (id, secs) in st.screen.top(st.today(), FEW) {
                let mut r = a.cut_top(ROW);
                ui.picture(&IconRef::App(id.clone()), r.cut_left(20.0).center(18.0, 18.0));
                r.cut_left(8.0);
                line(ui, r, &st.app_name(&id), &span(secs));
            }
        }
        Island::Deadlines => {
            head(ui, &mut a, tr("Deadlines"), "");
            if open(st).next().is_none() {
                ui.text(tr("Nothing due"), a.cut_top(ROW), 12.5, 400, c.dim);
            }
            for t in open(st).take(EVENTS) {
                let mut r = a.cut_top(ROW);
                let due = t.due.unwrap_or_default();
                let left = until(due, st.now, true);
                let w = ui.p.measure(&left, 12.5, 600) + 6.0;
                ui.right(&left, r.cut_right(w), 12.5, 600, press_color(&c, due, st.now));
                ui.text(&t.text, r, 12.5, 400, c.text);
            }
        }
        Island::Github => {
            head(ui, &mut a, "GitHub", &st.cfg.feeds.github);
            let day = st.today();
            let sum = |n: i64| st.github.iter().filter(|d| d.0 > day.add(-n) && d.0 <= day).map(|d| d.2 as u64).sum::<u64>();
            line(ui, a.cut_top(ROW), tr("Today"), &sum(1).to_string());
            line(ui, a.cut_top(ROW), tr("Week"), &sum(7).to_string());
        }
        _ => {}
    }
}
