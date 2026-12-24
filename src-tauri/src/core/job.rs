// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Which labels a job holds, in what order, with which counter values.
use super::model::{Ctx, Design, Kind, Record};
use super::template;
use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MOST: u64 = 100_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counter {
    pub name: String,
    pub next: i64,
    pub step: i64,
    /// Zeros are added in front up to this many digits.
    pub width: u32,
    /// Moves on with every label, or only with every record.
    pub per_label: bool,
}
impl Counter {
    pub fn show(&self, v: i64) -> String {
        let n = format!("{:0>w$}", v.unsigned_abs(), w = self.width.min(20) as usize);
        if v < 0 { format!("-{n}") } else { n }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Copies {
    Same { n: u32 },
    /// A column says how many of each.
    Column { name: String },
    /// One number for each record, in order.
    Each { n: Vec<u32> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub row: usize,
    pub copy: u64,
    pub copies: u64,
    /// Exactly like the label before it.
    pub same: bool,
    pub counters: BTreeMap<String, String>,
    /// Where each used counter stands once this label is printed.
    after: Vec<i64>,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub units: Vec<Unit>,
    used: Vec<Counter>,
    pub records: u64,
    pub now: DateTime,
}
impl Plan {
    /// The counters after the first `n` labels have been printed.
    pub fn counters_after(&self, n: usize) -> Vec<Counter> {
        let Some(u) = n.checked_sub(1).and_then(|i| self.units.get(i)) else { return vec![] };
        self.used.iter().zip(&u.after).map(|(c, next)| Counter { next: *next, ..c.clone() }).collect()
    }
    pub fn ctx(&self, u: &Unit) -> Ctx {
        Ctx { now: self.now, record: u.row as u64 + 1, records: self.records, copy: u.copy, copies: u.copies, counters: u.counters.clone() }
    }
}

/// Templates in a design.
pub fn texts(d: &Design) -> impl Iterator<Item = &str> {
    d.objects.iter().filter_map(|o| match &o.kind {
        Kind::Text { text, .. } => Some(text.as_str()),
        Kind::Barcode { data, .. } => Some(data.as_str()),
        _ => None,
    })
}

pub fn plan(d: &Design, rows: &[Record], copies: &Copies, counters: &[Counter], now: DateTime) -> Result<Plan, String> {
    let conditions = || d.objects.iter().filter_map(|o| o.when.as_ref()).flat_map(|w| &w.rules);
    let uses = |needle: &str| texts(d).any(|t| t.contains(&format!("{{{needle}")) || t.contains(&format!("{{ {needle}"))) || conditions().any(|r| r.field.trim().starts_with(needle));
    let used: Vec<&Counter> = counters.iter().filter(|c| uses(&format!("#counter:{}", c.name))).collect();
    // Copies only differ when something on the label counts them.
    let differs = uses("#copy") || used.iter().any(|c| c.per_label);
    let mut at: Vec<i64> = used.iter().map(|c| c.next).collect();
    let empty = [Record::new()];
    let rows = if rows.is_empty() { &empty[..] } else { rows };
    let mut units = vec![];
    for (i, r) in rows.iter().enumerate() {
        let n = match copies {
            Copies::Same { n } => *n,
            Copies::Each { n } => n.get(i).copied().unwrap_or(1),
            Copies::Column { name } => {
                let v = template::lookup(r, name).ok_or_else(|| format!("There is no column called “{name}” to take quantities from."))?;
                if v.trim().is_empty() {
                    0
                } else {
                    let q = template::number(v).map_err(|_| format!("Row {}: the quantity “{v}” is not a number.", i + 1))?;
                    if q < 0.0 || q.fract() != 0.0 || q > MOST as f64 {
                        return Err(format!("Row {}: the quantity “{v}” is not a whole number of labels.", i + 1));
                    }
                    q as u32
                }
            }
        };
        if units.len() as u64 + u64::from(n) > MOST {
            return Err(format!("This job is over {MOST} labels. Print it in parts."));
        }
        for c in 0..n {
            let counters = used.iter().zip(&at).map(|(k, v)| (k.name.clone(), k.show(*v))).collect();
            for (k, v) in used.iter().zip(&mut at) {
                if k.per_label || c + 1 == n {
                    *v = v.saturating_add(k.step);
                }
            }
            units.push(Unit { row: i, copy: u64::from(c) + 1, copies: u64::from(n), same: c > 0 && !differs, counters, after: at.clone() });
        }
    }
    let used = used.into_iter().cloned().collect();
    Ok(Plan { units, used, records: rows.len() as u64, now })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::*;
    fn design(text: &str) -> Design {
        let mut d = crate::core::starters::blank();
        d.objects.push(Obj {
            id: "t".into(),
            name: String::new(),
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
            rot: 0.0,
            locked: false,
            hidden: false,
            when: None,
            kind: Kind::Text { text: text.into(), font: "Barlow".into(), weight: 400, italic: false, size: 8.0, align: Align::Left, valign: VAlign::Top, leading: 1.2, tracking: 0.0, fit: Fit::Wrap, color: "#000000".into(), caps: false },
        });
        d
    }
    fn rows(q: &[&str]) -> Vec<Record> {
        q.iter().map(|v| [("Qty".to_owned(), (*v).to_owned())].into()).collect()
    }
    fn count(per_label: bool) -> Counter {
        Counter { name: "Box".into(), next: 98, step: 1, width: 4, per_label }
    }
    fn go(text: &str, c: Copies, k: Counter) -> (Vec<(usize, u64, bool, String)>, i64) {
        let p = plan(&design(text), &rows(&["2", "", "1"]), &c, &[k], DateTime::default()).unwrap();
        (p.units.iter().map(|u| (u.row, u.copy, u.same, u.counters.get("Box").cloned().unwrap_or_default())).collect(), p.counters_after(p.units.len()).first().map_or(0, |c| c.next))
    }
    #[test]
    fn counts_by_label_and_by_record() {
        let col = || Copies::Column { name: "qty".into() };
        let s = String::from;
        assert_eq!(go("{#counter:Box}", col(), count(true)), (vec![(0, 1, false, s("0098")), (0, 2, false, s("0099")), (2, 1, false, s("0100"))], 101));
        assert_eq!(go("{#counter:Box}", col(), count(false)), (vec![(0, 1, false, s("0098")), (0, 2, true, s("0098")), (2, 1, false, s("0099"))], 100));
        // A counter nobody shows stays where it is.
        assert_eq!(go("plain", Copies::Same { n: 2 }, count(true)).0.iter().filter(|u| u.2).count(), 3);
        assert!(!go("{#copy} of {#copies}", col(), count(false)).0[1].2);
    }
    #[test]
    fn refuses_nonsense() {
        let e = |q: &str, c| plan(&design(""), &rows(&[q]), &c, &[], DateTime::default()).unwrap_err();
        assert!(e("two", Copies::Column { name: "Qty".into() }).contains("“two”"));
        assert!(e("1.5", Copies::Column { name: "Qty".into() }).contains("whole"));
        assert!(e("1", Copies::Column { name: "Amount".into() }).contains("“Amount”"));
        assert!(e("1", Copies::Same { n: 100_001 }).contains("in parts"));
        assert_eq!(Counter { next: 0, step: 1, width: 4, name: String::new(), per_label: true }.show(-7), "-0007");
    }
}
