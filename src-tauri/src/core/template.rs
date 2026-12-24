// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Text with fields: `Best before {#date|add:30d|date:dd.MM.yyyy}`.
//!
//! `{Name}` is a column. `{#date}`, `{#time}`, `{#counter:Batch}`, `{#record}`, `{#records}`,
//! `{#copy}` and `{#copies}` come from the job. Filters follow after `|`. `{{` is a plain bracket.
use super::model::{Ctx, Record, Test, When};
use jiff::civil::{Date, DateTime};

/// Fill in a template. Errors are plain sentences.
pub fn fill(text: &str, rec: &Record, ctx: &Ctx) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut it = text.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        match c {
            '{' if it.peek().is_some_and(|n| n.1 == '{') => {
                it.next();
                out.push('{');
            }
            '}' if it.peek().is_some_and(|n| n.1 == '}') => {
                it.next();
                out.push('}');
            }
            '{' => {
                let end = text[i..].find('}').map(|e| i + e).ok_or("A { is not closed. Write {{ for a plain bracket.")?;
                out.push_str(&expr(&text[i + 1..end], rec, ctx)?);
                while it.peek().is_some_and(|n| n.0 <= end) {
                    it.next();
                }
            }
            _ => out.push(c),
        }
    }
    Ok(out)
}

/// Column names a template uses.
pub fn fields(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        rest = &rest[i + 1..];
        if let Some(r) = rest.strip_prefix('{') {
            rest = r;
            continue;
        }
        let Some(e) = rest.find('}') else { break };
        let name = rest[..e].split('|').next().unwrap_or("").trim();
        if !name.starts_with('#') && !name.is_empty() {
            out.push(name.to_owned());
        }
        rest = &rest[e + 1..];
    }
    out
}

pub fn lookup<'a>(rec: &'a Record, name: &str) -> Option<&'a String> {
    rec.get(name).or_else(|| rec.iter().find(|(k, _)| k.trim().eq_ignore_ascii_case(name.trim())).map(|(_, v)| v))
}

fn source(name: &str, rec: &Record, ctx: &Ctx) -> Result<String, String> {
    let name = name.trim();
    if let Some(s) = name.strip_prefix('#') {
        let (what, arg) = s.split_once(':').unwrap_or((s, ""));
        return Ok(match what {
            "date" => ctx.now.date().to_string(),
            "time" => format!("{:02}:{:02}", ctx.now.hour(), ctx.now.minute()),
            "record" => ctx.record.to_string(),
            "records" => ctx.records.to_string(),
            "copy" => ctx.copy.to_string(),
            "copies" => ctx.copies.to_string(),
            "counter" => ctx.counters.get(arg.trim()).cloned().ok_or_else(|| format!("There is no counter called “{}”.", arg.trim()))?,
            _ => return Err(format!("“#{what}” is not something Tagpress can fill in.")),
        });
    }
    lookup(rec, name).cloned().ok_or_else(|| if name.is_empty() { "An empty { } has no field name.".into() } else { format!("There is no column called “{name}”.") })
}

fn expr(body: &str, rec: &Record, ctx: &Ctx) -> Result<String, String> {
    let mut parts = body.split('|');
    let mut v = source(parts.next().unwrap_or(""), rec, ctx)?;
    for f in parts {
        let (name, arg) = f.split_once(':').unwrap_or((f, ""));
        v = filter(name.trim(), arg, v)?;
    }
    Ok(v)
}

fn count(arg: &str) -> Result<usize, String> {
    arg.trim().parse().ok().filter(|n| *n <= 200).ok_or_else(|| format!("“{arg}” should be a whole number up to 200."))
}

fn filter(name: &str, arg: &str, v: String) -> Result<String, String> {
    Ok(match name {
        "upper" => v.to_uppercase(),
        "lower" => v.to_lowercase(),
        "title" => {
            let mut start = true;
            v.chars()
                .flat_map(|c| {
                    let up = std::mem::replace(&mut start, !c.is_alphanumeric() && c != '\'' && c != '’');
                    if up { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() }
                })
                .collect()
        }
        "trim" => v.trim().into(),
        "pad" => format!("{v:0>w$}", w = count(arg)?),
        "left" => v.chars().take(count(arg)?).collect(),
        "right" => {
            let n = v.chars().count().saturating_sub(count(arg)?);
            v.chars().skip(n).collect()
        }
        "default" if v.trim().is_empty() => arg.into(),
        "default" => v,
        "prefix" if v.trim().is_empty() => v,
        "prefix" => format!("{arg}{v}"),
        "suffix" if v.trim().is_empty() => v,
        "suffix" => format!("{v}{arg}"),
        "allergens" => super::allergens::bold(&v),
        _ if v.trim().is_empty() && matches!(name, "number" | "price" | "times" | "date" | "add") => String::new(),
        "number" => money(number(&v)?, &"0".repeat(count(arg)?), '.', None, "", ""),
        "times" => {
            let by = number(arg)?;
            let n = number(&v)? * by;
            format!("{}", (n * 1e6).round() / 1e6)
        }
        "price" => {
            let n = number(&v)?;
            price(n, if arg.trim().is_empty() { "1,234.50" } else { arg })?
        }
        "date" => show_date(date(&v)?, if arg.trim().is_empty() { "yyyy-MM-dd" } else { arg }),
        "add" => add(date(&v)?, arg)?.to_string(),
        "if" => {
            // if:value:then:else
            let mut p = arg.splitn(3, ':');
            let (want, yes, no) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
            if v.trim().eq_ignore_ascii_case(want.trim()) { yes.into() } else { no.into() }
        }
        _ => return Err(format!("“{name}” is not a known format.")),
    })
}

/// Accepts 4.5, 4,50, 1.234,50, 1,234.50 and currency signs around them.
pub fn number(s: &str) -> Result<f64, String> {
    let bad = || format!("“{}” is not a number.", s.trim());
    let t: String = s.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-')).collect();
    // Letters inside the number mean it is something else, such as 12A3.
    let first = s.find(|c: char| c.is_ascii_digit()).ok_or_else(bad)?;
    let last = s.rfind(|c: char| c.is_ascii_digit()).unwrap_or(first);
    if s[first..=last].chars().any(char::is_alphabetic) {
        return Err(bad());
    }
    let t = t.trim_matches(|c| c == '.' || c == ',');
    let (dot, comma) = (t.rfind('.'), t.rfind(','));
    let clean = match (dot, comma) {
        (Some(d), Some(c)) if d > c => t.replace(',', ""),
        (Some(_), Some(_)) => t.replace('.', "").replace(',', "."),
        // 1,234 is one thousand; 1,5 and 1,25 are fractions.
        (None, Some(c)) if t.matches(',').count() > 1 || (t.len() - c == 4 && !t.starts_with("0,")) => t.replace(',', ""),
        (None, Some(_)) => t.replace(',', "."),
        (Some(_), None) if t.matches('.').count() > 1 => t.replace('.', ""),
        _ => t.into(),
    };
    clean.parse::<f64>().ok().filter(|n| n.is_finite() && n.abs() < 1e12).ok_or_else(bad)
}

/// Write a price the way an example shows it: `$1,234.50`, `1.234,50 €`, `1 234 kr`.
pub fn price(n: f64, like: &str) -> Result<String, String> {
    let a = like.find(|c: char| c.is_ascii_digit());
    let b = like.rfind(|c: char| c.is_ascii_digit());
    let (Some(a), Some(b)) = (a, b) else { return Err(format!("“{like}” is not an example price. Try $1,234.50.")) };
    let mid = &like[a..=b];
    let seps: Vec<(usize, char)> = mid.char_indices().filter(|(_, c)| !c.is_ascii_digit()).collect();
    let (dec, places) = match seps.last() {
        Some((i, c)) if mid.len() - i - c.len_utf8() != 3 && matches!(c, '.' | ',') => (Some(*c), mid.len() - i - 1),
        _ => (None, 0),
    };
    let group = seps.iter().map(|s| s.1).find(|c| Some(*c) != dec);
    Ok(money(n, &"0".repeat(places.min(4)), dec.unwrap_or('.'), group, &like[..a], &like[b + 1..]))
}

fn money(n: f64, places: &str, dec: char, group: Option<char>, before: &str, after: &str) -> String {
    let p = places.len();
    // Round halves up as a till does; the nudge undoes 1.005 being stored a hair low.
    let units = ((n.abs() * 10f64.powi(p as i32)) + 1e-6).round() as u128;
    let scale = 10u128.pow(p as u32);
    let whole = (units / scale).to_string();
    let mut s = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            s.extend(group);
        }
        s.push(c);
    }
    if p > 0 {
        s.push(dec);
        s.push_str(&format!("{:0>p$}", units % scale));
    }
    format!("{}{before}{s}{after}", if n < 0.0 && units > 0 { "-" } else { "" })
}

/// ISO dates, dates with dots, and slashes when they can only mean one thing.
pub fn date(s: &str) -> Result<Date, String> {
    let s = s.trim();
    let head = s.split(['T', ' ']).next().unwrap_or(s);
    let n: Vec<i16> = head.split(['-', '.', '/']).filter_map(|p| p.parse().ok()).collect();
    let bad = || format!("“{s}” is not a date Tagpress can read. Write it as 2027-01-31.");
    let &[a, b, c] = &n[..] else { return Err(bad()) };
    let year = |y: i16| if y < 100 { 2000 + y } else { y };
    let make = |y: i16, m: i16, d: i16| Date::new(year(y), m as i8, d as i8).map_err(|_| bad());
    if a > 31 {
        return make(a, b, c);
    }
    if head.contains('.') || (head.contains('/') && a > 12) {
        return make(c, b, a);
    }
    if head.contains('/') {
        if b > 12 || a == b {
            return make(c, a, b);
        }
        return Err(format!("“{s}” could be day first or month first. Write it as 2027-01-31."));
    }
    Err(bad())
}

fn add(d: Date, arg: &str) -> Result<Date, String> {
    let bad = || format!("“{arg}” is not a length of time. Try 30d, 6w, 3m or 1y.");
    let a = arg.trim();
    let unit = a.chars().last().ok_or_else(bad)?;
    let n: i64 = a[..a.len() - unit.len_utf8()].trim().parse().map_err(|_| bad())?;
    if n.abs() > 40_000 {
        return Err(bad());
    }
    let span = match unit {
        'd' => jiff::Span::new().try_days(n),
        'w' => jiff::Span::new().try_weeks(n),
        'm' => jiff::Span::new().try_months(n),
        'y' => jiff::Span::new().try_years(n),
        _ => return Err(bad()),
    }
    .map_err(|_| bad())?;
    d.checked_add(span).map_err(|_| bad())
}

pub fn show_date(d: Date, pattern: &str) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(c) = rest.chars().next() {
        let n = rest.chars().take_while(|x| *x == c).count();
        let month = MONTHS[(d.month() - 1) as usize];
        match (c, n) {
            ('y', 1..=2) => out.push_str(&format!("{:02}", d.year() % 100)),
            ('y', _) => out.push_str(&format!("{:04}", d.year())),
            ('M', 1) => out.push_str(&d.month().to_string()),
            ('M', 2) => out.push_str(&format!("{:02}", d.month())),
            ('M', 3) => out.push_str(&month[..3]),
            ('M', _) => out.push_str(month),
            ('d', 1) => out.push_str(&d.day().to_string()),
            ('d', 2) => out.push_str(&format!("{:02}", d.day())),
            ('E', 1..=3) => out.push_str(&weekday(d)[..3]),
            ('E', _) => out.push_str(weekday(d)),
            ('D', _) => out.push_str(&format!("{:03}", d.day_of_year())),
            ('W', _) => out.push_str(&format!("{:02}", d.iso_week_date().week())),
            _ => out.extend(std::iter::repeat_n(c, n)),
        }
        rest = &rest[c.len_utf8() * n..];
    }
    out
}

fn weekday(d: Date) -> &'static str {
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][(d.weekday().to_monday_zero_offset() as usize).min(6)]
}

/// Does this object belong on this label?
pub fn holds(w: &When, rec: &Record, ctx: &Ctx) -> Result<bool, String> {
    let mut any = w.rules.is_empty();
    for r in &w.rules {
        let v = source(&r.field, rec, ctx)?;
        let (v, want) = (v.trim(), r.value.trim());
        let compare = || match (number(v), number(want)) {
            (Ok(a), Ok(b)) => a.partial_cmp(&b),
            _ => match (date(v), date(want)) {
                (Ok(a), Ok(b)) => Some(a.cmp(&b)),
                _ => None,
            },
        };
        let same = || v.to_lowercase() == want.to_lowercase() || matches!((v.parse::<f64>(), want.parse::<f64>()), (Ok(a), Ok(b)) if a == b);
        let yes = match r.op {
            Test::Is => same(),
            Test::Not => !same(),
            Test::Contains => v.to_lowercase().contains(&want.to_lowercase()),
            Test::Above => compare() == Some(std::cmp::Ordering::Greater),
            Test::Below => compare() == Some(std::cmp::Ordering::Less),
            Test::Empty => v.is_empty(),
            Test::Filled => !v.is_empty(),
        };
        if w.all && !yes {
            return Ok(false);
        }
        any |= yes;
    }
    Ok(w.all || any)
}

pub fn now() -> DateTime {
    jiff::ZonedDateTime::now().datetime()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::Rule;
    fn rec() -> Record {
        [("Name", "Fig jam"), ("Price", "4.5"), ("Made", "2026-12-24"), ("Vegan", "Yes"), ("Empty", ""), ("In", "Flour (Wheat), coconut milk, whole milk, cocoa butter, Butter")].map(|(a, b)| (a.to_owned(), b.to_owned())).into()
    }
    fn ctx() -> Ctx {
        Ctx { now: jiff::civil::datetime(2026, 1, 31, 9, 5, 0, 0), record: 3, records: 9, copy: 1, copies: 2, counters: [("Batch".into(), "0042".into())].into() }
    }
    fn f(s: &str) -> String {
        fill(s, &rec(), &ctx()).unwrap_or_else(|e| format!("ERR {e}"))
    }
    #[test]
    fn fills() {
        assert_eq!(f("{Name} {{x}} {name|upper}"), "Fig jam {x} FIG JAM");
        assert_eq!(f("{#record}/{#records} {#time} {#counter:Batch}"), "3/9 09:05 0042");
        assert_eq!(f("{#date|add:1m|date:d MMM yyyy}"), "28 Feb 2026");
        assert_eq!(f("{Made|add:18m|date:dd.MM.yy}"), "24.06.28");
        assert_eq!(f("{Price|price:$1,234.50}|{Price|price:1.234,50 €}|{Price|price:¥1,234}"), "$4.50|4,50 €|¥5");
        assert_eq!(f("{Price|times:3|price:£0.00}"), "£13.50");
        assert_eq!(f("{Empty|price:$0.00}{Empty|default:none}{Empty|prefix:Size }"), "none");
        assert_eq!(f("{Vegan|if:yes:VEGAN:}{Price|pad:6}"), "VEGAN0004.5");
        assert_eq!(f("{In|allergens}"), "Flour (**Wheat**), coconut milk, whole **milk**, cocoa butter, **Butter**");
        assert_eq!(fields("{A|upper} {{no}} {#date} {B c}"), ["A", "B c"]);
    }
    #[test]
    fn explains() {
        for (s, says) in [("{Nmae}", "“Nmae”"), ("{Name", "not closed"), ("{Name|price:$1.00}", "not a number"), ("{Name|bold}", "“bold”"), ("{#date|add:3q}", "30d"), ("{#counter:X}", "“X”"), ("{}", "field name")] {
            assert!(f(s).contains(says), "{s}: {}", f(s));
        }
    }
    #[test]
    fn numbers_and_prices() {
        for (s, n) in [("4,50", 4.5), ("1.234,50 €", 1234.5), ("$1,234.50", 1234.5), ("1,234", 1234.0), ("0,125", 0.125), ("-3", -3.0), ("1.234.567", 1_234_567.0)] {
            assert_eq!(number(s), Ok(n), "{s}");
        }
        assert!(number("12A3").is_err() && number("").is_err());
        assert_eq!(price(1.005, "0.00").unwrap(), "1.01");
        assert_eq!(price(1_234_567.891, "1.234,50 €").unwrap(), "1.234.567,89 €");
        assert_eq!(price(-0.001, "$0.00").unwrap(), "$0.00");
        assert_eq!(price(99.0, "1 234 kr").unwrap(), "99 kr");
    }
    #[test]
    fn dates() {
        assert_eq!(date("31/12/2026").unwrap().to_string(), "2026-12-31");
        assert_eq!(date("12/31/26").unwrap().to_string(), "2026-12-31");
        assert_eq!(date("5.4.2026").unwrap().to_string(), "2026-04-05");
        assert!(date("5/4/2026").unwrap_err().contains("day first"));
        assert!(date("2026-02-30").is_err());
    }
    #[test]
    fn conditions() {
        let c = |all, rules: &[(&str, Test, &str)]| holds(&When { all, rules: rules.iter().map(|(f, o, v)| Rule { field: (*f).into(), op: *o, value: (*v).into() }).collect() }, &rec(), &ctx()).unwrap();
        assert!(c(true, &[("Vegan", Test::Is, "yes"), ("Price", Test::Above, "4")]));
        assert!(!c(true, &[("Vegan", Test::Is, "yes"), ("Price", Test::Below, "4")]));
        assert!(c(false, &[("Empty", Test::Filled, ""), ("Name", Test::Contains, "FIG")]));
        assert!(c(true, &[]) && c(false, &[]));
        assert!(c(true, &[("Made", Test::Above, "2026-01-01")]));
    }
}
