//! English is the source language; Russian is loaded from `lang/ru.txt`.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static RUSSIAN: AtomicBool = AtomicBool::new(false);

pub fn set_russian(on: bool) {
    RUSSIAN.store(on, Ordering::Relaxed);
}
pub fn russian() -> bool {
    RUSSIAN.load(Ordering::Relaxed)
}

struct Dict {
    tr: HashMap<&'static str, &'static str>,
    plurals: HashMap<&'static str, [&'static str; 3]>,
}

fn dict() -> &'static Dict {
    static D: OnceLock<Dict> = OnceLock::new();
    D.get_or_init(|| {
        let mut tr = HashMap::new();
        let mut plurals = HashMap::new();
        for line in include_str!("lang/ru.txt").lines() {
            if line.starts_with('@') {
                continue;
            }
            let Some((k, v)) = line.split_once(" = ") else { continue };
            if k.contains('|') {
                let mut forms = v.split('|');
                if let (Some(a), Some(b), Some(c)) = (forms.next(), forms.next(), forms.next()) {
                    plurals.insert(k, [a, b, c]);
                }
            } else {
                tr.insert(k, v);
            }
        }
        Dict { tr, plurals }
    })
}

pub fn tr(en: &'static str) -> &'static str {
    if russian() {
        dict().tr.get(en).copied().unwrap_or(en)
    } else {
        en
    }
}
pub fn known(en: &str) -> bool {
    dict().tr.contains_key(en) || dict().plurals.contains_key(en)
}

/// `n` of something, with East-Slavic plural forms when Russian is active.
pub fn plural(n: u64, one: &str, many: &str) -> String {
    let word = if russian() {
        let key = format!("{one}|{many}");
        match dict().plurals.get(key.as_str()) {
            Some(forms) => {
                let idx = match (n % 10, n % 100) {
                    (1, t) if t != 11 => 0,
                    (2..=4, t) if !(12..=14).contains(&t) => 1,
                    _ => 2,
                };
                forms[idx]
            }
            None => if n == 1 { one } else { many },
        }
    } else if n == 1 {
        one
    } else {
        many
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_RU: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
const MONTHS_RU_NOM: [&str; 12] = ["Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь"];
const MONTHS_SHORT: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MONTHS_RU_SHORT: [&str; 12] = ["янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_RU: [&str; 7] = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];
const SHORT_RU: [&str; 7] = ["пн", "вт", "ср", "чт", "пт", "сб", "вс"];

pub fn weekday(w: usize) -> &'static str {
    if russian() {
        DAYS_RU[w % 7]
    } else {
        DAYS[w % 7]
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    if russian() {
        SHORT_RU[w % 7]
    } else {
        &DAYS[w % 7][..3]
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    if russian() {
        MONTHS_RU_NOM[i]
    } else {
        MONTHS[i]
    }
}
pub fn month_short(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    if russian() {
        MONTHS_RU_SHORT[i]
    } else {
        MONTHS_SHORT[i]
    }
}
/// Russian weekday names are lowercase, except at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Sunday, December 27` / `воскресенье, 27 декабря`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    if russian() {
        format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_RU[i])
    } else {
        format!("{}, {} {}", weekday(d.weekday()), MONTHS[i], d.d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        set_russian(false);
        assert_eq!((plural(1, "item", "items"), plural(2, "item", "items")), ("1 item".into(), "2 items".into()));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");
        set_russian(true);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "ПонедельникВторникСредаЧетвергПятницаСубботаВоскресенье");
        assert_eq!(
            [1, 2, 5, 11, 21, 22].map(|n| plural(n, "day", "days")),
            ["1 день", "2 дня", "5 дней", "11 дней", "21 день", "22 дня"].map(String::from)
        );
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "четверг, 24 декабря");
        assert_eq!(tr("Quick settings"), "Быстрые настройки");
        set_russian(false);
    }
}
