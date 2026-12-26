//! Alt+Tab: live pictures of every window, the one used last first, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::layout::flow;
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
/// How high a picture is when there is room.
const HIGH: f32 = 176.0;
/// Around a picture: the edges of its tile, and the title above it.
const MORE: (f32, f32) = (22.0, 45.0);

/// Wide rather than tall, so that going through it is mostly one way.
fn tiles(st: &State, ctx: Ctx) -> ((f32, f32), Vec<Rect>) {
    let shapes: Vec<f32> = st.switch.iter().map(|h| st.shapes.get(h).copied().unwrap_or(1.6)).collect();
    flow(&shapes, (ctx.w * 0.92 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD), HIGH, MORE)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if st.switch.is_empty() {
        return (380.0, 130.0 + filter);
    }
    let (w, h) = tiles(st, ctx).0;
    ((w + 2.0 * PAD).max(260.0).ceil(), (h + 2.0 * PAD + filter).ceil())
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    let ((wide, _), tiles) = tiles(st, ui.ctx);
    let left = a.cx() - wide / 2.0;
    let mut closes = vec![];
    for (i, (hwnd, tile)) in st.switch.iter().zip(tiles).enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let r = tile.offset(left, a.y).inset(4.0, 4.0);
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        closes.push((t.cut_right(22.0).center(22.0, 22.0), format!("{} {}", tr("Close"), win.title), *hwnd));
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.p.fill(shot, 11.0, c.card);
        if win.minimized {
            // The window manager keeps the last picture of it, which covers this. One that was never open has none.
            ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
        }
        ui.out.thumbs.push((*hwnd, shot));
    }
    // After all windows, so that these keep their order for the arrow keys.
    for (r, name, hwnd) in closes {
        ui.icon_button(r, g::CLOSE, &name, Act::CloseWindow(hwnd));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimized_windows_have_a_picture_too() {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for (hwnd, minimized) in [(1, false), (2, true)] {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor: 0 });
            st.switch.push(hwnd);
        }
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(&st, ctx);
        let mut shown = vec![];
        let gfx = smooth_compose::Gfx::new().unwrap();
        gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
            p.inner(rect(0.0, 0.0, w, h), |p| {
                let mut ui = Ui::new(p, &st, ctx);
                draw(&mut ui);
                shown = ui.out.thumbs.iter().map(|t| t.0).collect();
            })
        })
        .unwrap();
        assert_eq!(shown, [1, 2]);
    }
}
