// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Finds printed labels by what stood on them: a batch, a date, a number, a name.
use super::proof::title;
use super::run;
use crate::core::model::*;
use crate::core::template;
use crate::db::Db;
use crate::error::Res;
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub job: i64,
    pub at: i64,
    pub design: String,
    pub printer: String,
    /// From one.
    pub row: usize,
    pub name: String,
    pub labels: usize,
    /// The text it was found in.
    pub text: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct Trace {
    pub hits: Vec<Hit>,
    pub jobs: usize,
    pub labels: usize,
    pub cut: bool,
}

/// Looks at the finished texts, so batches and dates that were counted while printing are found too.
pub fn trace(db: &Db, find: &str, patience: Duration) -> Res<Trace> {
    let want = find.trim().to_lowercase();
    let mut out = Trace { hits: vec![], jobs: 0, labels: 0, cut: false };
    if want.is_empty() {
        return Ok(out);
    }
    let start = Instant::now();
    'jobs: for job in db.jobs()?.into_iter().filter(|j| j.status != "failed") {
        if start.elapsed() > patience || out.hits.len() >= 2000 {
            out.cut = true;
            break;
        }
        // One damaged entry must not hide the others.
        let Ok((r, _)) = run::again(db, job.id) else { continue };
        let templates: Vec<&str> = r
            .design
            .objects
            .iter()
            .filter(|o| !o.hidden)
            .filter_map(|o| match &o.kind {
                Kind::Text { text, .. } => Some(text.as_str()),
                Kind::Barcode { data, .. } => Some(data.as_str()),
                _ => None,
            })
            .collect();
        let from = out.hits.len();
        // A stopped job printed only its first labels.
        for (i, u) in r.plan.units.iter().take(job.labels.max(0) as usize).enumerate() {
            if i % 256 == 0 && start.elapsed() > patience {
                out.cut = true;
                break 'jobs;
            }
            let Some(rec) = r.records.get(u.row) else { continue };
            if u.same
                && let Some(h) = out.hits[from..].last_mut()
                && h.row == u.row + 1
            {
                h.labels += 1;
                out.labels += 1;
                continue;
            }
            let ctx = r.plan.ctx(u);
            let found = templates.iter().find_map(|t| template::fill(t, rec, &ctx).ok().map(|t| t.replace("**", "")).filter(|t| t.to_lowercase().contains(&want)));
            let Some(text) = found else { continue };
            out.labels += 1;
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            match out.hits[from..].last_mut() {
                Some(h) if h.row == u.row + 1 && h.text == text => h.labels += 1,
                _ => out.hits.push(Hit { job: job.id, at: job.at, design: job.name.clone(), printer: job.printer.clone(), row: u.row + 1, name: title(rec), labels: 1, text }),
            }
        }
        out.jobs += usize::from(out.hits.len() > from);
    }
    Ok(out)
}

/// For Excel: a mark for UTF-8, and no cell that could run as a formula.
pub fn csv(t: &Trace) -> Vec<u8> {
    let cell = |s: &str| {
        format!("\"{}\"", crate::core::tables::harmless(s).replace('"', "\"\""))
    };
    let mut out = "\u{feff}Printed,Label,Printer,Row,Product,Labels,Text\r\n".to_owned();
    for h in &t.hits {
        let when = jiff::Timestamp::from_second(h.at).map(|t| t.to_zoned_datetime(jiff::tz::TimeZone::system()).strftime("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
        out += &format!("{when},{},{},{},{},{},{}\r\n", cell(&h.design), cell(&h.printer), h.row, cell(&h.name), h.labels, cell(&h.text));
    }
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::job::{Copies, Counter};
    use crate::core::starters;
    use crate::db::Kept;
    #[test]
    fn finds_a_counted_batch_and_a_date() {
        let db = Db::open(std::path::Path::new(":memory:")).unwrap();
        let mut d = starters::all().into_iter().find(|s| s.id == "ingredients").unwrap().design;
        d.id = "d1".into();
        let rec = |n: &str| Record::from([("Name".into(), n.into()), ("Kind".into(), "Jam".into()), ("Ingredients".into(), "Figs".into()), ("Contains".into(), String::new()), ("Storage".into(), "Cool".into()), ("Made".into(), "2026-12-01".into()), ("GTIN".into(), "2000000000015".into())]);
        let kept = Kept { design: d, records: vec![rec("Fig"), rec("=Plum")], copies: Copies::Same { n: 3 }, counters: vec![Counter { name: "Batch".into(), next: 411, step: 1, width: 4, per_label: false }], printer: String::new(), start: 0, when: "2026-12-02T10:00:00".into() };
        db.job_add("Back label", "PDF file", 6, "done", "", &kept, &[]).unwrap();
        db.job_add("Back label", "PDF file", 2, "stopped", "", &kept, &[]).unwrap();
        db.job_add("Back label", "PDF file", 6, "failed", "", &kept, &[]).unwrap();
        let t = |q: &str| trace(&db, q, Duration::from_secs(5)).unwrap();
        let hit = t("batch 0412");
        assert!(hit.jobs == 1 && hit.labels == 3 && hit.hits[0].name == "=Plum" && hit.hits[0].row == 2, "{hit:?}");
        // The stopped job printed two labels of the first batch.
        assert_eq!(t("0411").labels, 5);
        assert_eq!(t("01.09.2027").labels, 8);
        assert!(t("").hits.is_empty() && t("0499").hits.is_empty());
        let c = String::from_utf8(csv(&hit)).unwrap();
        assert!(c.contains("\"'=Plum\",3,"), "{c}");
    }
}
