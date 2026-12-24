// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! GS1 application identifiers: `(01)09501101530003(17)271231(10)LOT7`.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum K {
    /// Digits.
    N,
    /// Letters, digits and the GS1 punctuation.
    X,
    /// GTIN-like with a check digit at the end.
    C,
    /// YYMMDD, day 00 allowed.
    D,
}
use K::*;

/// Prefix, how many digits the whole identifier has, contents, shortest, longest, plain name.
#[rustfmt::skip]
const TABLE: &[(&str, usize, K, usize, usize, &str)] = &[
    ("00", 2, C, 18, 18, "Shipping container"), ("01", 2, C, 14, 14, "Product (GTIN)"), ("02", 2, C, 14, 14, "Contained product"),
    ("10", 2, X, 1, 20, "Batch or lot"), ("11", 2, D, 6, 6, "Production date"), ("12", 2, D, 6, 6, "Due date"), ("13", 2, D, 6, 6, "Packing date"),
    ("15", 2, D, 6, 6, "Best before"), ("16", 2, D, 6, 6, "Sell by"), ("17", 2, D, 6, 6, "Use by"), ("20", 2, N, 2, 2, "Variant"),
    ("21", 2, X, 1, 20, "Serial number"), ("22", 2, X, 1, 20, "Consumer variant"), ("235", 3, X, 1, 28, "Third party serial"),
    ("240", 3, X, 1, 30, "Additional product code"), ("241", 3, X, 1, 30, "Customer part number"), ("242", 3, N, 1, 6, "Made to order variation"),
    ("243", 3, X, 1, 20, "Packaging component"), ("250", 3, X, 1, 30, "Secondary serial"), ("251", 3, X, 1, 30, "Reference to source"),
    ("254", 3, X, 1, 20, "Location extension"), ("30", 2, N, 1, 8, "Count of items"), ("37", 2, N, 1, 8, "Count of contained items"),
    ("310", 4, N, 6, 6, "Net weight, kg"), ("311", 4, N, 6, 6, "Length, m"), ("312", 4, N, 6, 6, "Width, m"), ("313", 4, N, 6, 6, "Height, m"),
    ("314", 4, N, 6, 6, "Area, m²"), ("315", 4, N, 6, 6, "Net volume, l"), ("316", 4, N, 6, 6, "Net volume, m³"), ("320", 4, N, 6, 6, "Net weight, lb"),
    ("32", 4, N, 6, 6, "Measure"), ("33", 4, N, 6, 6, "Logistic measure"), ("34", 4, N, 6, 6, "Logistic measure"), ("35", 4, N, 6, 6, "Measure"), ("36", 4, N, 6, 6, "Measure"),
    ("390", 4, N, 1, 15, "Amount to pay"), ("391", 4, N, 4, 18, "Amount to pay with currency"), ("392", 4, N, 1, 15, "Price"),
    ("393", 4, N, 4, 18, "Price with currency"), ("394", 4, N, 4, 4, "Coupon percentage"), ("395", 4, N, 6, 6, "Price per unit"),
    ("400", 3, X, 1, 30, "Customer order number"), ("401", 3, X, 1, 30, "Consignment number"), ("402", 3, C, 17, 17, "Shipment number"), ("403", 3, X, 1, 30, "Routing code"),
    ("410", 3, C, 13, 13, "Ship to"), ("411", 3, C, 13, 13, "Bill to"), ("412", 3, C, 13, 13, "Purchased from"), ("413", 3, C, 13, 13, "Forward to"),
    ("414", 3, C, 13, 13, "Location"), ("415", 3, C, 13, 13, "Invoicing party"), ("416", 3, C, 13, 13, "Production location"), ("417", 3, C, 13, 13, "Party"),
    ("420", 3, X, 1, 20, "Ship to postal code"), ("421", 3, X, 4, 12, "Ship to postal code with country"), ("422", 3, N, 3, 3, "Country of origin"),
    ("423", 3, N, 3, 15, "Country of first processing"), ("424", 3, N, 3, 3, "Country of processing"), ("425", 3, N, 3, 15, "Country of disassembly"), ("426", 3, N, 3, 3, "Country of full process"),
    ("7001", 4, N, 13, 13, "NATO stock number"), ("7003", 4, N, 10, 10, "Expiry date and time"), ("7004", 4, N, 1, 4, "Active potency"), ("7006", 4, D, 6, 6, "First freeze date"),
    ("7007", 4, N, 6, 12, "Harvest date"), ("703", 4, X, 4, 30, "Processor number"), ("710", 3, X, 1, 20, "Reimbursement number"), ("711", 3, X, 1, 20, "Reimbursement number"),
    ("712", 3, X, 1, 20, "Reimbursement number"), ("713", 3, X, 1, 20, "Reimbursement number"), ("714", 3, X, 1, 20, "Reimbursement number"),
    ("8001", 4, N, 14, 14, "Roll product dimensions"), ("8002", 4, X, 1, 20, "Phone serial"), ("8003", 4, X, 14, 30, "Returnable asset"), ("8004", 4, X, 1, 30, "Individual asset"),
    ("8005", 4, N, 6, 6, "Price per unit"), ("8006", 4, N, 18, 18, "Item component"), ("8007", 4, X, 1, 34, "IBAN"), ("8008", 4, N, 8, 12, "Production date and time"),
    ("8018", 4, C, 18, 18, "Service relation"), ("8020", 4, X, 1, 25, "Payment slip"), ("8200", 4, X, 1, 70, "Extended packaging URL"),
    ("90", 2, X, 1, 30, "Agreed between partners"), ("91", 2, X, 1, 90, "Company use"), ("92", 2, X, 1, 90, "Company use"), ("93", 2, X, 1, 90, "Company use"), ("94", 2, X, 1, 90, "Company use"),
    ("95", 2, X, 1, 90, "Company use"), ("96", 2, X, 1, 90, "Company use"), ("97", 2, X, 1, 90, "Company use"), ("98", 2, X, 1, 90, "Company use"), ("99", 2, X, 1, 90, "Company use"),
];

/// Identifiers whose length the standard fixes. All others need a separator after them.
const FIXED: &[&str] = &["00", "01", "02", "03", "04", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "31", "32", "33", "34", "35", "36", "41"];

#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub ai: String,
    pub value: String,
    pub name: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub parts: Vec<Part>,
}

impl Message {
    /// Groups ready to encode. A separator goes between groups.
    pub fn groups(&self) -> Vec<String> {
        let mut out = vec![String::new()];
        for (i, p) in self.parts.iter().enumerate() {
            if let Some(last) = out.last_mut() {
                last.push_str(&p.ai);
                last.push_str(&p.value);
            }
            if i + 1 < self.parts.len() && !FIXED.contains(&&p.ai[..2]) {
                out.push(String::new());
            }
        }
        out
    }
    pub fn human(&self) -> String {
        self.parts.iter().map(|p| format!("({}){}", p.ai, p.value)).collect::<Vec<_>>().join("")
    }
}

pub fn check_digit(body: &str) -> char {
    let sum: u32 = body.bytes().rev().enumerate().map(|(i, b)| u32::from(b - b'0') * if i % 2 == 0 { 3 } else { 1 }).sum();
    char::from(b'0' + ((10 - sum % 10) % 10) as u8)
}

fn printable(c: char) -> bool {
    c.is_ascii_alphanumeric() || "!\"%&'()*+,-./:;<=>?_".contains(c)
}

pub fn parse(s: &str) -> Result<Message, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("There is nothing to encode yet.".into());
    }
    if !s.starts_with('(') {
        return Err("Start with an identifier in brackets, such as (01) for the product number.".into());
    }
    let mut parts = vec![];
    let mut rest = s;
    while !rest.is_empty() {
        let end = rest.find(')').ok_or("A bracket is not closed.")?;
        let ai = &rest[1..end];
        if ai.is_empty() || !ai.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("“({ai})” is not a GS1 identifier. Identifiers are 2 to 4 digits."));
        }
        let body = &rest[end + 1..];
        // A bracket only starts the next identifier when digits and a closing bracket follow.
        let next = body.char_indices().filter(|(_, c)| *c == '(').map(|(i, _)| i).find(|i| {
            let t = &body[i + 1..];
            t.find(')').is_some_and(|e| (2..=4).contains(&e) && t[..e].bytes().all(|b| b.is_ascii_digit()) && known(&t[..e]).is_some())
        });
        let raw: String = body[..next.unwrap_or(body.len())].trim().into();
        let (kind, min, max, name) = known(ai).ok_or_else(|| format!("({ai}) is not a GS1 identifier this app knows."))?;
        parts.push(Part { ai: ai.into(), value: value(ai, &raw, kind, min, max, name)?, name });
        rest = next.map_or("", |n| &body[n..]);
    }
    let m = Message { parts };
    let n: usize = m.groups().iter().map(String::len).sum::<usize>() + m.groups().len() - 1;
    if m.parts.iter().any(|p| p.ai == "02") != m.parts.iter().any(|p| p.ai == "37") {
        return Err("(02) and (37) belong together: the product inside and how many.".into());
    }
    if n > 2000 {
        return Err("This is far too long for one code.".into());
    }
    Ok(m)
}

fn known(ai: &str) -> Option<(K, usize, usize, &'static str)> {
    // Longest prefix first, so 310 wins over 31.
    TABLE.iter().filter(|t| ai.len() == t.1 && ai.starts_with(t.0)).max_by_key(|t| t.0.len()).map(|t| (t.2, t.3, t.4, t.5))
}

fn value(ai: &str, raw: &str, kind: K, min: usize, max: usize, name: &str) -> Result<String, String> {
    let v: String = if kind == X { raw.into() } else { raw.chars().filter(|c| !c.is_whitespace()).collect() };
    let what = format!("({ai}) {}", name.to_lowercase());
    if v.is_empty() {
        return Err(format!("{what} is empty."));
    }
    if kind != X && !v.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("{what} may only hold digits."));
    }
    if let Some(c) = v.chars().find(|c| !printable(*c)) {
        return Err(format!("{what} cannot hold “{c}”."));
    }
    let v = match kind {
        // A 13-digit EAN becomes a GTIN-14 by adding a zero; a missing check digit is worked out.
        C if ai == "01" || ai == "02" => match v.len() {
            8 | 12 | 13 | 14 => format!("{v:0>14}"),
            n => return Err(format!("{what} needs 8, 12, 13 or 14 digits, not {n}.")),
        },
        C if v.len() + 1 == max => format!("{v}{}", check_digit(&v)),
        _ => v,
    };
    if v.len() < min || v.len() > max {
        let need = if min == max { format!("{min}") } else { format!("{min} to {max}") };
        return Err(format!("{what} needs {need} characters, not {}.", v.len()));
    }
    if kind == C {
        let (body, last) = v.split_at(v.len() - 1);
        let right = check_digit(body);
        if !last.starts_with(right) {
            return Err(format!("{what} has a wrong check digit. It should end in {right}."));
        }
    }
    if kind == D {
        let n = |r: std::ops::Range<usize>| v[r].parse::<i8>().unwrap_or(0);
        let (y, m, d) = (n(0..2), n(2..4), n(4..6));
        if jiff::civil::Date::new(2000 + i16::from(y), m, d.max(1)).is_err() {
            return Err(format!("{what} is not a date. Write it as YYMMDD."));
        }
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn splits_and_separates() {
        let m = parse("(01)09501101530003(17)271231(10)ABC(21)7").unwrap();
        // Fixed fields run together; the batch needs a separator.
        assert_eq!(m.groups(), ["0109501101530003 17271231 10ABC".replace(' ', ""), "217".into()]);
        assert_eq!(m.human(), "(01)09501101530003(17)271231(10)ABC(21)7");
        assert_eq!(parse("(01)9501101530003").unwrap().parts[0].value, "09501101530003");
        assert_eq!(parse("(00)10614141123456789").unwrap().parts[0].value, "106141411234567897");
        assert_eq!(parse("(3103)001250").unwrap().parts[0].name, "Net weight, kg");
        assert_eq!(parse("(10)A(B)").unwrap().parts[0].value, "A(B)");
    }
    #[test]
    fn explains_mistakes() {
        for (s, says) in [
            ("0950", "brackets"),
            ("(01)09501101530004", "end in 3"),
            ("(17)271331", "not a date"),
            ("(10)", "empty"),
            ("(05)1", "knows"),
            ("(01", "closed"),
            ("(10)ä", "cannot hold"),
            ("(10)123456789012345678901", "1 to 20"),
            ("(02)09501101530003", "(37)"),
        ] {
            let e = parse(s).unwrap_err();
            assert!(e.contains(says), "{s}: {e}");
        }
    }
}
