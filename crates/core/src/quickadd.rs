//! "Dentist tomorrow 3pm" / "Dentysta jutro 15:30" → a title, a day and maybe a time.
use crate::date::Date;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub title: String,
    pub day: Date,
    /// Minutes after midnight. `None` means a thing to do, not an appointment.
    pub minutes: Option<i64>,
}

const DAYS: [&[&str]; 7] = [
    &["monday", "mon", "poniedziałek", "poniedzialek", "pon"],
    &["tuesday", "tue", "wtorek", "wt"],
    &["wednesday", "wed", "środa", "środę", "sroda", "srode", "śr"],
    &["thursday", "thu", "czwartek", "czw"],
    &["friday", "fri", "piątek", "piatek", "pt"],
    &["saturday", "sat", "sobota", "sobotę", "sobote", "sob"],
    &["sunday", "sun", "niedziela", "niedzielę", "niedziele", "nd"],
];

const MONTHS: [&[&str]; 12] = [
    &["january", "jan", "stycznia", "sty"],
    &["february", "feb", "lutego", "lut"],
    &["march", "mar", "marca"],
    &["april", "apr", "kwietnia", "kwi"],
    &["may", "maja"],
    &["june", "jun", "czerwca", "cze"],
    &["july", "jul", "lipca", "lip"],
    &["august", "aug", "sierpnia", "sie"],
    &["september", "sept", "sep", "września", "wrz"],
    &["october", "oct", "października", "paź"],
    &["november", "nov", "listopada", "lis"],
    &["december", "dec", "grudnia", "gru"],
];

/// "15 jan", "jan 15", "15th january 2027", "15/01": the day, and how many of the next words belong to it. Without a
/// year it is the next such day.
fn date(tok: &str, next: Option<&str>, after: Option<&str>, before: Option<&str>, today: Date) -> Option<(Date, usize)> {
    let clean = |s: &str| s.trim_matches([',', ';', '.']).to_lowercase();
    let month = |s: &str| MONTHS.iter().position(|n| n.contains(&clean(s).as_str())).map(|i| i as u8 + 1);
    let number = |s: &str| {
        let s = clean(s);
        let digits = ["st", "nd", "rd", "th"].iter().find_map(|e| s.strip_suffix(e)).unwrap_or(&s);
        digits.parse::<u8>().ok().filter(|d| digits.len() <= 2 && (1..=31).contains(d))
    };
    let year = |s: &str| clean(s).parse::<i32>().ok().filter(|y| (2000..2100).contains(y));
    let day = |d: u8, m: u8, y: Option<i32>| {
        let fits = |y: i32| Some(Date::new(y, m, d)).filter(|_| (1..=12).contains(&m) && d >= 1 && d <= Date::new(y, m, 1).month_len());
        match y {
            Some(y) => fits(y),
            // The 29th of February may be some years away.
            None => (today.y..today.y + 9).filter_map(fits).find(|x| *x >= today),
        }
    };
    if let Some(n) = next {
        if let Some((d, m)) = number(tok).zip(month(n)).or(number(n).zip(month(tok))) {
            let y = after.and_then(year);
            return Some((day(d, m, y)?, 1 + y.is_some() as usize));
        }
    }
    let p: Vec<&str> = tok.split('/').collect();
    let (d, m) = (number(p.first()?)?, p.get(1)?.parse::<u8>().ok()?);
    let y = match p.len() {
        2 => None,
        3 => Some(year(p[2]).or(p[2].parse::<i32>().ok().filter(|_| p[2].len() == 2).map(|y| 2000 + y))?),
        _ => return None,
    };
    // "Part 1/2" is no date.
    let sure = y.is_some() || p[1].len() == 2 || d > 12 || before.is_some_and(|w| ["on", "by", "due"].contains(&w.to_lowercase().as_str()));
    day(d, m, y).filter(|_| sure).map(|d| (d, 0))
}

fn time(tok: &str) -> Option<i64> {
    let t = tok.to_lowercase();
    let (body, pm) = if let Some(b) = t.strip_suffix("pm") {
        (b.to_string(), Some(true))
    } else if let Some(b) = t.strip_suffix("am") {
        (b.to_string(), Some(false))
    } else {
        (t, None)
    };
    let (h, m) = match body.split_once([':', '.']) {
        Some((h, m)) if m.len() == 2 => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?),
        Some(_) => return None,
        None if pm.is_some() => (body.parse().ok()?, 0),
        None => return None,
    };
    let h = match pm {
        Some(p) if (1..=12).contains(&h) => h % 12 + if p { 12 } else { 0 },
        Some(_) => return None,
        None => h,
    };
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

pub fn parse(text: &str, today: Date) -> Option<Entry> {
    let mut day = today;
    let mut minutes = None;
    let mut words: Vec<&str> = Vec::new();
    let toks: Vec<&str> = text.split_whitespace().collect();
    let mut i = 0;
    while i < toks.len() {
        let raw = toks[i];
        let low = raw.trim_matches([',', ';']).to_lowercase();
        i += 1;
        if minutes.is_none() {
            // "3 pm"
            if let Some(next) = toks.get(i).map(|t| t.to_lowercase()).filter(|t| t == "pm" || t == "am") {
                if let Some(m) = time(&format!("{low}{next}")) {
                    minutes = Some(m);
                    i += 1;
                    drop_joiner(&mut words);
                    continue;
                }
            }
            if let Some(m) = time(&low) {
                minutes = Some(m);
                drop_joiner(&mut words);
                continue;
            }
        }
        if day == today {
            if let Some((d, n)) = date(&low, toks.get(i).copied(), toks.get(i + 1).copied(), words.last().copied(), today) {
                day = d;
                i += n;
                drop_joiner(&mut words);
                continue;
            }
            let hit = match low.as_str() {
                "today" | "dzisiaj" | "dziś" | "dzis" => Some(today),
                "tomorrow" | "jutro" => Some(today.add(1)),
                "pojutrze" => Some(today.add(2)),
                _ => DAYS.iter().position(|n| n.contains(&low.as_str())).map(|wd| {
                    let ahead = (wd as i64 - today.weekday() as i64).rem_euclid(7);
                    today.add(if ahead == 0 { 7 } else { ahead })
                }),
            };
            if let Some(d) = hit {
                day = d;
                drop_joiner(&mut words);
                continue;
            }
        }
        words.push(raw);
    }
    let title = words.join(" ").trim_matches([',', ' ']).to_string();
    (!title.is_empty()).then_some(Entry { title, day, minutes })
}

fn drop_joiner(words: &mut Vec<&str>) {
    if words.last().is_some_and(|w| ["at", "on", "by", "due", "o", "w", "we", "na", "do", "@"].contains(&w.to_lowercase().as_str())) {
        words.pop();
    }
}

/// `25`, `10m`, `1h 30m`, `90s`, `1:30` → seconds.
pub fn duration(text: &str) -> Option<i64> {
    let t = text.trim().to_lowercase();
    if let Ok(m) = t.parse::<i64>() {
        return (1..=1440).contains(&m).then(|| m * 60);
    }
    if let Some((m, s)) = t.split_once(':') {
        let v = m.trim().parse::<i64>().ok()?.checked_mul(60)?.checked_add(s.trim().parse().ok()?)?;
        return (v > 0 && v <= DAY_MAX).then_some(v);
    }
    let (mut total, mut num) = (0i64, String::new());
    let mut unit = String::new();
    let mut flush = |num: &mut String, unit: &mut String| -> Option<()> {
        if num.is_empty() && unit.is_empty() {
            return Some(());
        }
        let k = match unit.as_str() {
            "h" | "hr" | "hour" | "hours" | "godz" | "g" => 3600,
            "m" | "min" | "mins" | "minutes" | "minut" => 60,
            "s" | "sec" | "secs" | "sek" => 1,
            _ => return None,
        };
        let secs = (num.replace(',', ".").parse::<f64>().ok()? * k as f64).round();
        if !(0.0..=DAY_MAX as f64).contains(&secs) {
            return None;
        }
        total = total.checked_add(secs as i64)?;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in t.chars() {
        if c.is_ascii_digit() {
            if !unit.is_empty() {
                flush(&mut num, &mut unit)?;
            }
            num.push(c);
        } else if matches!(c, '.' | ',') && !num.is_empty() && unit.is_empty() {
            // "1.5h", or "2,5 min" the way it is written in Polish.
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        }
    }
    flush(&mut num, &mut unit)?;
    (total > 0 && total <= DAY_MAX).then_some(total)
}
const DAY_MAX: i64 = 86_400;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands() {
        let t = Date::new(2026, 12, 24); // Thursday
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day, e.minutes));
        assert_eq!(p("Dentist 3pm"), Some(("Dentist".into(), t, Some(900))));
        assert_eq!(p("Dentist at 3 pm tomorrow"), Some(("Dentist".into(), t.add(1), Some(900))));
        assert_eq!(p("Dentysta jutro o 15:30"), Some(("Dentysta".into(), t.add(1), Some(930))));
        assert_eq!(p("Call Sam on Friday"), Some(("Call Sam".into(), t.add(1), None)));
        assert_eq!(p("Obiad w czwartek 12.00"), Some(("Obiad".into(), t.add(7), Some(720))));
        assert_eq!(p("Buy 2 tickets"), Some(("Buy 2 tickets".into(), t, None)));
        assert_eq!(p("15:00"), None);
        assert_eq!(p("  "), None);
    }
    #[test]
    fn dates() {
        let t = Date::new(2026, 12, 24);
        let p = |s: &str| parse(s, t).map(|e| (e.title, e.day.key(), e.minutes));
        let on = |title: &str, day: &str, m| Some((title.to_string(), day.to_string(), m));
        assert_eq!(p("Report 15 jan"), on("Report", "2027-01-15", None));
        assert_eq!(p("Report due 15th January 17:00"), on("Report", "2027-01-15", Some(1020)));
        assert_eq!(p("Report by Jan 15, 5pm"), on("Report", "2027-01-15", Some(1020)));
        assert_eq!(p("Report 28 dec"), on("Report", "2026-12-28", None));
        assert_eq!(p("Report 3 may 2028"), on("Report", "2028-05-03", None));
        assert_eq!(p("Report 15/01"), on("Report", "2027-01-15", None));
        assert_eq!(p("Report by 5/2"), on("Report", "2027-02-05", None));
        assert_eq!(p("Report 5/2/27"), on("Report", "2027-02-05", None));
        assert_eq!(p("Raport do 15 stycznia"), on("Raport", "2027-01-15", None));
        assert_eq!(p("Lab 29 feb"), on("Lab", "2028-02-29", None));
        for plain in ["Part 1/2", "Lab 31 feb", "Ask May", "Chapter 12", "Sheet 40/50"] {
            assert_eq!(p(plain), on(plain, "2026-12-24", None));
        }
    }
    #[test]
    fn durations() {
        for (s, v) in [
            ("25", 1500),
            ("10m", 600),
            ("1h 30m", 5400),
            ("1h30", 0),
            ("90s", 90),
            ("1:30", 90),
            ("5 min", 300),
            ("0", 0),
            ("abc", 0),
            ("99999999999999999999h", 0),
            ("1.5h", 5400),
            ("2,5 min", 150),
            ("0.5 h 10m", 2400),
            ("1..5h", 0),
            ("1.5", 0),
        ] {
            assert_eq!(duration(s).unwrap_or(0), v, "{s}");
        }
    }
}
