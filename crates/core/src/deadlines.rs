//! What has to be done by when. A deadline is a to-do with a time, so whatever is ticked off in one list is ticked off
//! in the other: there is only one of it.
use crate::date::{Date, DAY};
use crate::ics::Event;
use crate::store::Todo;

/// The last minute of a day, for deadlines without a time.
pub const MIDNIGHT: i64 = 23 * 60 + 59;

/// One deadline from a calendar.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// The same for as long as the calendar has it, even if its time changes.
    pub id: String,
    pub title: String,
    pub due: i64,
}

/// Whether an address is a calendar of Canvas, which many universities use. Those are deadlines unless told otherwise.
pub fn is_canvas(url: &str) -> bool {
    let rest = url.split_once("://").map_or(url, |x| x.1).to_lowercase();
    let (host, path) = rest.split_once('/').unwrap_or((&rest, ""));
    path.starts_with("feeds/calendars/") && (host.contains("canvas") || host.ends_with(".instructure.com"))
}

/// When an event is due as a deadline.
pub fn due(e: &Event) -> i64 {
    if e.all_day {
        Date::of(e.start).at(MIDNIGHT)
    } else {
        e.start
    }
}
/// What marks a deadline that somebody picked from the calendar, before the event's own name.
const PICKED: &str = "event:";
pub fn picked(uid: &str) -> Option<String> {
    Some(format!("{PICKED}{uid}"))
}
/// Whether a calendar that is used for deadlines brought it, so that it would come back.
pub fn fed(t: &Todo) -> bool {
    t.from.as_ref().is_some_and(|f| !f.starts_with(PICKED))
}
/// Deadlines picked from the calendar move along with their events. One that repeats has no single new time, so those
/// stay. Returns whether anything changed.
pub fn follow(list: &mut [Todo], events: &[Event]) -> bool {
    let mut changed = false;
    for t in list.iter_mut().filter(|t| t.due.is_some()) {
        let Some(uid) = t.from.as_ref().and_then(|f| f.strip_prefix(PICKED)).filter(|u| !u.is_empty()) else { continue };
        let mut same = events.iter().filter(|e| e.uid == uid);
        if let (Some(e), None) = (same.next(), same.next()) {
            if t.due != Some(due(e)) || t.text != e.title {
                (t.due, t.day, t.text) = (Some(due(e)), Date::of(e.start), e.title.clone());
                changed = true;
            }
        }
    }
    changed
}

/// What to call a calendar: the service it comes from, or the site.
pub fn source(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |x| x.1).to_lowercase();
    let host = rest.split('/').next().unwrap_or("").trim_start_matches("www.");
    let on = |site: &str| host == site || host.strip_suffix(site).is_some_and(|h| h.ends_with('.'));
    if is_canvas(url) {
        "Canvas".into()
    } else if ["office365.com", "office.com", "outlook.com", "live.com"].into_iter().any(on) {
        "Outlook".into()
    } else if on("google.com") {
        "Google".into()
    } else if on("icloud.com") {
        "iCloud".into()
    } else {
        host.into()
    }
}

/// The deadlines of one calendar. Canvas says which entries are assignments, and only those count there. In any other
/// calendar every event does.
pub fn find(events: &[Event], now: i64) -> Vec<Found> {
    let assignment = |e: &&Event| e.uid.starts_with("event-assignment-");
    let canvas = events.iter().any(|e| e.uid.starts_with("event-assignment-") || e.uid.starts_with("event-calendar-event-"));
    let id = |e: &Event| if canvas && !e.uid.is_empty() { e.uid.clone() } else { format!("{}|{}|{}", e.uid, e.title, e.start) };
    events.iter().filter(|e| !canvas || assignment(e)).filter(|e| due(e) >= now).map(|e| Found { id: id(e), title: e.title.clone(), due: due(e) }).collect()
}

/// Bring the list up to date with what the calendars say. `whole`: every calendar could be read, so what is missing
/// there is gone. Returns whether anything changed.
pub fn absorb(list: &mut Vec<Todo>, found: &[Found], whole: bool, now: i64) -> bool {
    let was = list.clone();
    for f in found {
        match list.iter_mut().find(|t| t.from.as_deref() == Some(&f.id)) {
            Some(t) => (t.text, t.due, t.day) = (f.title.clone(), Some(f.due), Date::of(f.due)),
            None => list.push(Todo { text: f.title.clone(), done: false, day: Date::of(f.due), due: Some(f.due), from: Some(f.id.clone()), listed: false, hidden: false }),
        }
    }
    if whole {
        // One that is over stays until it is tidied away; a calendar only tells what is still to come.
        list.retain(|t| !fed(t) || t.listed || t.due.is_some_and(|d| d < now) || found.iter().any(|f| t.from.as_deref() == Some(&f.id)));
    }
    *list != was
}

/// Whether an entry has done its duty and can go.
pub fn over(t: &Todo, now: i64) -> bool {
    let today = Date::of(now);
    match (t.due, fed(t)) {
        // As long as a calendar may still mention it, it has to stay ticked off. Whether something was handed in no
        // calendar says, so one that nobody ticked off goes a day after it was due.
        (Some(due), true) => due + DAY < now && (t.done || !t.listed),
        (Some(due), false) => t.done && Date::of(due) < today,
        (None, _) => t.done && t.day < today,
    }
}

/// The deadlines to show, the next one first and those ticked off last, by their places in the list.
pub fn order(list: &[Todo]) -> Vec<usize> {
    let mut v: Vec<usize> = (0..list.len()).filter(|&i| list[i].due.is_some() && !list[i].hidden).collect();
    v.sort_by_key(|&i| (list[i].done, list[i].due));
    v
}

/// How long there is left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Left {
    Over,
    Minutes(i64),
    Hours(i64),
    Days(i64),
}
pub fn left(due: i64, now: i64) -> Left {
    let s = due - now;
    if s < 0 {
        Left::Over
    } else if s < 3600 {
        Left::Minutes(s / 60)
    } else if s < DAY {
        Left::Hours(s / 3600)
    } else {
        Left::Days(Date::of(due).days() - Date::of(now).days())
    }
}

/// How much it presses: 0 not yet, 1 within three days, 2 within a day or over.
pub fn pressing(due: i64, now: i64) -> u8 {
    match due - now {
        s if s < DAY => 2,
        s if s < 3 * DAY => 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const D: Date = Date { y: 2026, m: 12, d: 26 };
    fn event(uid: &str, title: &str, start: i64) -> Event {
        Event { uid: uid.into(), title: title.into(), place: String::new(), start, end: start, all_day: false, link: None }
    }
    #[test]
    fn canvas_by_its_address() {
        assert!(is_canvas("https://canvas.example.ac.uk/feeds/calendars/user_x.ics"));
        assert!(is_canvas("https://school.instructure.com/feeds/calendars/user_x.ics"));
        assert!(!is_canvas("https://outlook.office365.com/owa/calendar/x/calendar.ics"));
        assert!(!is_canvas("https://example.com/canvas/feeds/calendars/x.ics"));
    }
    #[test]
    fn calendars_have_names() {
        let of = |u: &str| source(u);
        assert_eq!(of("https://canvas.example.ac.uk/feeds/calendars/user_x.ics"), "Canvas");
        assert_eq!(of("https://outlook.office365.com/owa/calendar/x/calendar.ics"), "Outlook");
        assert_eq!(of("https://calendar.google.com/calendar/ical/x/basic.ics"), "Google");
        assert_eq!(of("https://p01-caldav.icloud.com/published/2/x"), "iCloud");
        assert_eq!(of("https://www.example.org/a.ics"), "example.org");
        assert_eq!(of("https://notgoogle.com/a.ics"), "notgoogle.com");
    }
    #[test]
    fn only_assignments_count_in_canvas() {
        let now = D.at(600);
        let all = [event("event-assignment-1", "Report", D.add(3).at(720)), event("event-calendar-event-2", "Lecture", D.add(1).at(600)), event("event-assignment-3", "Old", D.add(-9).at(0))];
        assert_eq!(find(&all, now).iter().map(|f| f.title.as_str()).collect::<Vec<_>>(), ["Report"]);
        assert_eq!(find(&all[1..2], now), [], "a Canvas calendar without assignments has no deadlines");
        let other = [event("a", "Tax return", D.add(3).at(720)), Event { all_day: true, ..event("b", "Rent", D.at(0)) }];
        let f = find(&other, now);
        assert_eq!((f.len(), f[1].due), (2, D.at(MIDNIGHT)));
    }
    #[test]
    fn a_calendar_never_undoes_what_was_ticked() {
        let now = D.at(600);
        let mut list = vec![];
        let mut f = vec![Found { id: "1".into(), title: "Report".into(), due: D.add(3).at(0) }];
        assert!(absorb(&mut list, &f, true, now));
        assert!(!absorb(&mut list, &f, true, now));
        (list[0].done, list[0].listed) = (true, true);
        f[0].due = D.add(5).at(0);
        assert!(absorb(&mut list, &f, true, now));
        assert_eq!((list.len(), list[0].done, list[0].listed, list[0].due), (1, true, true, Some(D.add(5).at(0))));
        // One that was taken off the list does not come back.
        (list[0].hidden, list[0].listed) = (true, false);
        absorb(&mut list, &f, true, now);
        assert!(order(&list).is_empty());
        absorb(&mut list, &[], false, now);
        assert_eq!(list.len(), 1, "the calendar could not be read");
        absorb(&mut list, &[], true, now);
        assert!(list.is_empty());
    }
    #[test]
    fn a_picked_deadline_moves_with_its_event() {
        let pick = |uid: &str, due: i64| Todo { due: Some(due), from: picked(uid), ..Todo::new("Exam".into(), D) };
        let mut list = vec![pick("a", D.at(600)), pick("b", D.at(600)), pick("", D.at(600))];
        let events = [event("a", "Exam", D.add(1).at(700)), event("b", "Exam", D.at(600)), event("b", "Exam", D.add(7).at(600))];
        assert!(follow(&mut list, &events));
        assert_eq!(list.iter().map(|t| t.due.unwrap()).collect::<Vec<_>>(), [D.add(1).at(700), D.at(600), D.at(600)]);
        assert!(!follow(&mut list, &events));
        absorb(&mut list, &[], true, D.at(0));
        assert_eq!(list.len(), 3, "no calendar takes back what somebody picked");
    }
    #[test]
    fn what_goes_and_what_stays() {
        let now = D.at(600);
        let t = |done, due: Option<i64>, from: Option<&str>| Todo { text: "x".into(), done, day: D.add(-3), due, from: from.map(Into::into), listed: false, hidden: false };
        assert!(over(&t(true, None, None), now) && !over(&t(false, None, None), now));
        assert!(!over(&t(true, Some(D.add(2).at(0)), None), now), "done early, but not over yet");
        assert!(!over(&t(false, Some(D.add(-9).at(0)), None), now), "late, but still to do");
        assert!(over(&t(false, Some(D.add(-2).at(0)), Some("1")), now));
        assert!(!over(&t(true, Some(D.add(2).at(0)), Some("1")), now));
    }
    #[test]
    fn next_first_and_done_last() {
        let t = |done, due| Todo { text: "x".into(), done, day: D, due, from: None, listed: false, hidden: false };
        assert_eq!(order(&[t(false, Some(9)), t(true, Some(1)), t(false, None), t(false, Some(5))]), [3, 0, 1]);
    }
    #[test]
    fn time_left() {
        let now = D.at(600);
        assert_eq!(left(now - 1, now), Left::Over);
        assert_eq!(left(now + 1800, now), Left::Minutes(30));
        assert_eq!(left(D.at(MIDNIGHT), now), Left::Hours(13));
        assert_eq!(left(D.add(2).at(MIDNIGHT), now), Left::Days(2));
        assert_eq!([4, 2, 0].map(|d| pressing(D.add(d).at(MIDNIGHT), now)), [0, 1, 2]);
    }
}
