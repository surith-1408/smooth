//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color, press_color, until};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::date::{clock, countdown, minutes};
use smooth_core::i18n::{capital, long_date, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
const PAD: f32 = 18.0;
const LIST: f32 = 186.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
/// Always as many as the longest month needs, so that nothing moves from month to month.
fn weeks(st: &State) -> usize {
    if st.month {
        6
    } else {
        1
    }
}
/// The height of one event of the day.
const EVENT: f32 = 40.0;
/// The height of one week.
const WEEK: f32 = 38.0;
/// The space for events before anyone scrolls. Half an event more than fits shows that there is more to come.
const EVENTS: f32 = 2.5 * EVENT;
/// What the list above leaves room for, so that scrolling can make the panel taller.
const GROWN: f32 = 5.0 * EVENT;
/// How tall the list above the calendar is, how much room the events have below it, and how much when the panel is as
/// tall as the screen lets it be.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    list: f32,
    events: f32,
    most: f32,
}
/// How the panel shares out its height. The list gives way first, and the line to add an event is never covered.
/// None of it depends on the day: a calendar that moves while you click through it cannot be clicked.
fn fit(room: f32, tabs: bool) -> Fit {
    // On a low screen the list shrinks to little more than one line, and after that the calendar, which scrolls anyway.
    let list = if tabs { (room - GROWN).clamp(120.0, LIST).min((room - EVENT).max(74.0)) } else { 0.0 };
    let most = room - list;
    Fit { list, events: most.min(EVENTS), most }
}
/// Scrolling by `by` over the calendar. First the panel grows, up to `most` more, then the calendar and the events move
/// inside it; back up it goes the other way round. Gives how much taller it is then, and how far the rest scrolls.
fn travel(by: f32, more: f32, most: f32, at: f32) -> (f32, f32) {
    if by > 0.0 {
        let grow = by.min((most - more).max(0.0));
        (more + grow, by - grow)
    } else {
        let back = (-by).min(at);
        ((more + by + back).max(0.0), -back)
    }
}
/// The wheel over the calendar, which is scrolled down by `at`.
pub fn turn(st: &State, ctx: Ctx, by: f32, at: f32) -> (f32, f32) {
    let f = shares(st, ctx);
    let events = st.agenda(st.day).len() as f32 * EVENT;
    travel(by, st.agenda_more.min(f.most - f.events), f.most.min(events) - f.events, at)
}
/// The room for events now.
fn shown(st: &State, ctx: Ctx) -> f32 {
    let f = shares(st, ctx);
    (f.events + st.agenda_more).min(f.most)
}
/// The weeks and the gap below them.
fn weeks_height(st: &State) -> f32 {
    weeks(st) as f32 * WEEK + 8.0
}
/// Where an event is in the scrolled part.
pub fn event_at(st: &State, i: usize) -> Rect {
    rect(0.0, weeks_height(st) + i as f32 * EVENT, W, EVENT)
}
/// As tall as the panel may be. Beside the bar it has less room than in its place.
fn tallest(st: &State, ctx: Ctx) -> f32 {
    ctx.h - if st.cfg.bar.floating_panels { 76.0 } else { 24.0 }
}
/// Everything but the list and the events.
fn rest(st: &State) -> f32 {
    let h = &st.cfg.home;
    let mut y = PAD + 50.0 + 12.0;
    if h.media && st.track.is_some() {
        y += 116.0 + 10.0;
    }
    if h.timer {
        y += 52.0 + 10.0;
    }
    if tab(st).is_some() {
        y += 36.0 + 10.0 + 10.0;
    }
    if h.calendar {
        y += 34.0 + 22.0 + weeks_height(st) + 8.0 + 40.0 + PAD - 4.0;
    }
    y
}
fn shares(st: &State, ctx: Ctx) -> Fit {
    if st.cfg.home.calendar {
        fit(tallest(st, ctx) - rest(st), tab(st).is_some())
    } else {
        Fit { list: LIST, events: 0.0, most: 0.0 }
    }
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let mut y = rest(st);
    if tab(st).is_some() {
        y += shares(st, ctx).list;
    }
    if st.cfg.home.calendar {
        y += shown(st, ctx);
    }
    (W, y.min(tallest(st, ctx)))
}
pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())).tip = Some(tr("Windows settings").into());
    let own = head.cut_right(34.0);
    ui.icon_button(own.center(34.0, 34.0), g::BRUSH, tr("Smooth settings"), Act::Open(What::Settings(Page::General))).tip = Some(tr("Smooth settings").into());
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if h.media && st.track.is_some() {
        media(ui, a.cut_top(116.0));
        a.cut_top(10.0);
    }
    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }
    if let Some(on) = tab(st) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Stash"), 0),
                    Tab::Todo => (tr("To do"), st.to_do().filter(|t| !t.1.done).count()),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        ui.segments(a.cut_top(36.0), &items);
        a.cut_top(10.0);
        let mut list = a.cut_top(shares(st, ui.ctx).list);
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, if st.due_for.is_some() { tr("When is it due?") } else { tr("Add a to-do") }, Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
            }
        } else {
            let extra = if on == Tab::Todo { 0.0 } else { 34.0 };
            ui.out.body = Some((list, rows as f32 * row_height(on) + extra));
        }
    }
    if h.calendar {
        calendar(ui, a);
    }
}

/// One dot for each app that plays something, the one shown here filled.
pub fn players(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = st.track.as_ref().filter(|t| t.sources > 1) else { return };
    let n = t.sources.min(6);
    for i in 0..n {
        let on = i == t.source.min(n - 1);
        ui.p.circle(r.cx() + (i as f32 - (n - 1) as f32 / 2.0) * 7.0, r.cy(), if on { 1.9 } else { 1.5 }, if on { c.text } else { c.faint });
    }
}
pub fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(92.0);
    ui.spot(cover, tr("Open the player"), 13.0, Act::Player);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.p.fill(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    if t.can_shuffle {
        // Only where the player lets others change it.
        let b = top.cut_right(30.0);
        let b = rect(b.x, b.y, 28.0, 28.0);
        ui.p.icon(g::SHUFFLE, b, 14.0, if t.shuffle { tint.mix(c.text, 0.3) } else { c.dim });
        if t.shuffle {
            ui.p.circle(b.cx(), b.bottom() - 2.0, 1.6, tint.mix(c.text, 0.3));
        }
        let s = ui.spot(b, tr("Shuffle"), 14.0, Act::Media(smooth_platform::media::Cmd::Shuffle(!t.shuffle)));
        s.role = Role::Toggle(t.shuffle);
        s.tip = Some(tr("Shuffle").into());
    }
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other(false))).tip = Some(tr("Another player").into());
    }
    ui.spot(rect(top.x - 6.0, top.y - 3.0, top.w + 6.0, 43.0), tr("Open the player"), 9.0, Act::Player).detail = t.title.clone();
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        let line = rect(a.x, a.y + 3.0, a.w, 14.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 11.5, 400, c.dim);
    }
    players(ui, rect(r.x, r.bottom() - 9.0, r.w, 5.0));
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, a, 12.5, 400, c.dim);
        return;
    }
    let focus = a.cut_right(118.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(focus, Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    for n in [15, 5] {
        ui.button(a.cut_right(if n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} {}", tr("min")), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), tr("min"));
        a.cut_right(6.0);
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.to_do().count(),
        Tab::Notes => st.notes.len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            for (i, t) in st.to_do() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                let flag = r.cut_right(28.0).center(26.0, 26.0);
                if smooth_core::deadlines::fed(t) {
                    ui.p.icon(g::FLAG, flag, 13.0, c.accent);
                } else {
                    super::widgets::link(ui, flag, g::FLAG, tr("Also a deadline"), t.due.is_some(), Act::TodoDue(i));
                }
                if let Some(due) = t.due.filter(|_| !t.done) {
                    ui.right(&until(due, st.now, false), r.cut_right(62.0).inset(6.0, 0.0), 12.0, 600, press_color(&c, due, st.now));
                }
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Notes => {
            for n in &st.notes {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
            ui.button(a.center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
        }
    }
}

fn calendar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    ui.out.rolls = Some(rect(0.0, a.y, a.right() + PAD, ui.p.area().bottom() - a.y));
    let mut head = a.cut_top(34.0);
    let step = |n: i64| Act::Day(if st.month { st.day.add_months(n as i32) } else { st.day.add(n * 7) });
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = smooth_core::i18n::month_year(st.day);
    let w = ui.p.measure(&title, 14.0, 600) + 34.0;
    let mut t = head.cut_left(w);
    ui.spot(t.inset(-4.0, 3.0), tr("Whole month"), 9.0, Act::Month).role = Role::Toggle(st.month);
    ui.p.icon(g::DOWN, t.cut_right(20.0), 10.0, c.dim);
    ui.text(&title, t, 14.0, 600, c.text);

    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first(st).add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    let view = a.cut_top((weeks_height(st) + shown(st, ui.ctx)).max(WEEK));
    ui.out.low = Some((view, weeks_height(st) + st.agenda(st.day).len().max(1) as f32 * EVENT));
    a.cut_top(8.0);
    ui.out.foot = Some(a.cut_top(40.0));
}

/// The first day the calendar shows.
fn first(st: &State) -> smooth_core::date::Date {
    if st.month { smooth_core::date::Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(st.cfg.general.week_starts_monday)
}

/// The line to add an event stays while the calendar above it moves.
pub fn foot(ui: &mut Ui, r: Rect) {
    let hint = if ui.st.day == ui.st.today() { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(r, Field::Agenda, hint, Some(g::ADD), 13.0);
}

/// The weeks and the events of the day, which scroll as one.
pub fn low(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let first = first(st);
    let mut a = ui.p.area();
    for week in 0..weeks(st) {
        for (i, r) in a.cut_top(WEEK).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if st.month && d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.5, 600, col);
            let dots = st.agenda(d).len().min(3);
            for k in 0..dots {
                let n = dots as f32;
                ui.p.circle(q.cx() + (k as f32 - (n - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), 12.0, Act::Day(d)).role = Role::Radio(on);
        }
    }
    a.cut_top(8.0);
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(EVENT).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (start, end, title, place, own) in &list {
        let mut r = a.cut_top(EVENT).inset(0.0, 2.0);
        ui.p.fill(r, 11.0, c.card);
        let s = ui.spot(r, title, 11.0, Act::Open(What::Menu(Menu::Event(*start, title.clone()))));
        s.alt = Act::Open(What::Menu(Menu::Event(*start, title.clone())));
        let all_day = end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0);
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if st.as_todo(*start, title).and_then(|x| x.1).is_some_and(|i| st.todos[i].due.is_some() && !st.todos[i].hidden) {
            ui.p.icon(g::FLAG, r.cut_right(24.0), 12.0, c.accent);
        }
        r.cut_right(8.0);
        // Two events can differ only in the room, so the title gives way to it.
        let room = if place.is_empty() { 0.0 } else { ui.p.measure(place, 12.0, 400).ceil().min(r.w * 0.4) + 10.0 };
        let w = ui.p.measure(title, 13.0, 400).ceil().min(r.w - room);
        ui.text(title, rect(r.x, r.y, w, r.h), 13.0, 400, if past { c.dim } else { c.text });
        if room > 0.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, room - 10.0, r.h), 12.0, 400, c.faint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_busy_day_leaves_room_to_add_an_event() {
        for room in -100..900 {
            let room = room as f32;
            let f = fit(room, true);
            assert!(f.list + f.most <= room, "{room}: {f:?}");
            assert!((74.0..=LIST).contains(&f.list) && f.events <= f.most);
        }
        assert_eq!(fit(500.0, true), Fit { list: LIST, events: EVENTS, most: 500.0 - LIST });
    }
    #[test]
    fn the_wheel_makes_it_taller_first_and_goes_back_the_same_way() {
        assert_eq!(travel(30.0, 0.0, 80.0, 0.0), (30.0, 0.0));
        assert_eq!(travel(90.0, 30.0, 80.0, 0.0), (80.0, 40.0), "what is left of it scrolls");
        assert_eq!(travel(-90.0, 80.0, 80.0, 40.0), (30.0, -40.0));
        assert_eq!(travel(-90.0, 30.0, 80.0, 0.0), (0.0, 0.0));
        assert_eq!(travel(50.0, 60.0, -20.0, 0.0), (60.0, 50.0), "a quiet day does not make it lower");
        assert_eq!(travel(-20.0, 60.0, -20.0, 0.0), (40.0, 0.0));
    }
}
