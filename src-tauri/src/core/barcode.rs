// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Barcodes as rows of bars or squares, before any size is chosen.
use super::gs1::{self, check_digit};
use super::model::{Ecc, Symbology};

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    /// Bar and space widths in modules, starting with a bar.
    Bars(Vec<u8>),
    /// Rows of dark squares.
    Grid { n: usize, m: usize, dark: Vec<bool> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Code {
    pub pattern: Pattern,
    /// What a scanner reports.
    pub reads: String,
    /// What to print for people.
    pub human: String,
    /// Clear space needed left and right (all round for squares), in modules.
    pub quiet: (u32, u32),
    /// Retail codes: digits by position, see `digits`.
    pub digits: Vec<(f32, String)>,
    /// Which modules carry the longer guard bars.
    pub guards: Vec<(u32, u32)>,
    /// For printer languages.
    pub native: Native,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Native {
    /// Code 128 symbol values without start check and stop.
    C128(Vec<u8>),
    Digits(String),
    Code39(String),
    Matrix { text: String, gs1: bool },
    None,
}

impl Code {
    /// Width in modules without the quiet zone.
    pub fn modules(&self) -> u32 {
        match &self.pattern {
            Pattern::Bars(b) => b.iter().map(|w| u32::from(*w)).sum(),
            Pattern::Grid { n, .. } => *n as u32,
        }
    }
    pub fn rows(&self) -> u32 {
        match &self.pattern {
            Pattern::Bars(_) => 1,
            Pattern::Grid { m, .. } => *m as u32,
        }
    }
}

pub fn encode(kind: Symbology, data: &str, ecc: Ecc) -> Result<Code, String> {
    if data.trim().is_empty() {
        return Err("There is nothing to encode yet.".into());
    }
    match kind {
        Symbology::Code128 => {
            let v = code128(&[data.to_owned()], false)?;
            Ok(plain(bars128(&v), data.into(), data.into(), 10, Native::C128(v)))
        }
        Symbology::Gs1128 => {
            let m = gs1::parse(data)?;
            let g = m.groups();
            let n: usize = g.iter().map(String::len).sum::<usize>() + g.len() - 1;
            if n > 48 {
                return Err(format!("GS1-128 holds 48 characters and this has {n}. Split it over two codes, or use a GS1 Data Matrix."));
            }
            let v = code128(&g, true)?;
            Ok(plain(bars128(&v), g.join("\u{1d}"), m.human(), 10, Native::C128(v)))
        }
        Symbology::Ean13 => ean13(&with_check(data, 13, "EAN-13")?),
        Symbology::Ean8 => ean8(&with_check(data, 8, "EAN-8")?),
        Symbology::Upca => upca(&with_check(data, 12, "UPC-A")?),
        Symbology::Upce => upce(data),
        Symbology::Itf => {
            let mut d = digits(data, "Interleaved 2 of 5")?;
            if d.len() > 60 {
                return Err("Keep Interleaved 2 of 5 to 60 digits or fewer.".into());
            }
            // Half of a short code can be read as a whole one.
            if d.len() < 5 {
                return Err("Interleaved 2 of 5 needs at least 5 digits to scan safely.".into());
            }
            if d.len() % 2 == 1 {
                d.insert(0, '0');
            }
            Ok(plain(itf(&d), d.clone(), d.clone(), 10, Native::Digits(d)))
        }
        Symbology::Itf14 => {
            let d = digits(data, "ITF-14")?;
            let d = if matches!(d.len(), 8 | 12) { format!("{d:0>13}") } else { d };
            // Thirteen digits could be an EAN-13 with its check digit, or a case code without one.
            let d = if d.len() == 13 && check_digit(&d[..12]) == d.chars().last().unwrap_or('x') { format!("0{d}") } else { with_check(&d, 14, "ITF-14")? };
            let human = format!("{} {} {} {}", &d[..1], &d[1..3], &d[3..8], &d[8..]);
            Ok(plain(itf(&d), d.clone(), human, 10, Native::Digits(d)))
        }
        Symbology::Code39 => {
            let d = data.to_uppercase();
            Ok(plain(code39(&d)?, d.clone(), d.clone(), 10, Native::Code39(d)))
        }
        Symbology::Qr => {
            use qrcodegen::{QrCode, QrCodeEcc};
            let level = match ecc {
                Ecc::L => QrCodeEcc::Low,
                Ecc::M => QrCodeEcc::Medium,
                Ecc::Q => QrCodeEcc::Quartile,
                Ecc::H => QrCodeEcc::High,
            };
            let q = QrCode::encode_text(data, level).map_err(|_| "This is too long for a QR code. Shorten it, or lower the damage protection.")?;
            let n = q.size() as usize;
            let dark = (0..n * n).map(|i| q.get_module((i % n) as i32, (i / n) as i32)).collect();
            Ok(plain(Pattern::Grid { n, m: n, dark }, data.into(), data.into(), 4, Native::None))
        }
        Symbology::Datamatrix => {
            let m = datamatrix::DataMatrix::encode_str(data, datamatrix::SymbolList::default().enforce_square()).map_err(|_| "This is too long for a Data Matrix.")?;
            let native = if data.is_ascii() && !data.contains('\\') { Native::Matrix { text: data.into(), gs1: false } } else { Native::None };
            Ok(plain(matrix(&m), data.into(), data.into(), 1, native))
        }
        Symbology::Gs1datamatrix => {
            let g = gs1::parse(data)?;
            let parts = g.groups();
            let mut segments = vec![];
            for p in &parts {
                segments.extend([datamatrix::Segment::Fnc1, datamatrix::Segment::Data(p.as_bytes())]);
            }
            let m = datamatrix::DataMatrix::encode_segments(&segments, datamatrix::SymbolList::default().enforce_square()).map_err(|_| "This is too long for a Data Matrix.")?;
            Ok(plain(matrix(&m), parts.join("\u{1d}"), g.human(), 1, Native::Matrix { text: parts.join("\u{1d}"), gs1: true }))
        }
    }
}

fn plain(pattern: Pattern, reads: String, human: String, quiet: u32, native: Native) -> Code {
    Code { pattern, reads, human, quiet: (quiet, quiet), digits: vec![], guards: vec![], native }
}

fn matrix(m: &datamatrix::DataMatrix) -> Pattern {
    let b = m.bitmap();
    Pattern::Grid { n: b.width(), m: b.height(), dark: b.bits().to_vec() }
}

fn digits(data: &str, what: &str) -> Result<String, String> {
    let d: String = data.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    match d.chars().find(|c| !c.is_ascii_digit()) {
        Some(c) => Err(format!("{what} holds digits only, and this has “{c}”.")),
        None if d.is_empty() => Err("There is nothing to encode yet.".into()),
        None => Ok(d),
    }
}

/// Add the check digit, or prove the one given.
fn with_check(data: &str, len: usize, what: &str) -> Result<String, String> {
    let d = digits(data, what)?;
    if d.len() == len - 1 {
        return Ok(format!("{d}{}", check_digit(&d)));
    }
    if d.len() != len {
        return Err(format!("{what} needs {} digits, or {len} with the check digit. This has {}.", len - 1, d.len()));
    }
    let right = check_digit(&d[..len - 1]);
    if d.ends_with(right) { Ok(d) } else { Err(format!("The check digit is wrong. {what} {d} should end in {right}.")) }
}

// ---- EAN and UPC ----

const L: [&str; 10] = ["3211", "2221", "2122", "1411", "1132", "1231", "1114", "1312", "1213", "3112"];
const PARITY: [&str; 10] = ["LLLLLL", "LLGLGG", "LLGGLG", "LLGGGL", "LGLLGG", "LGGLLG", "LGGGLL", "LGLGLG", "LGLGGL", "LGGLGL"];

fn digit(out: &mut Vec<u8>, d: u8, reversed: bool) {
    let w = L[usize::from(d - b'0')].bytes().map(|b| b - b'0');
    if reversed { out.extend(w.rev()) } else { out.extend(w) }
}

fn retail(bars: Vec<u8>, d: String, quiet: (u32, u32), digits: Vec<(f32, String)>, guards: Vec<(u32, u32)>) -> Code {
    Code { pattern: Pattern::Bars(bars), reads: d.clone(), human: d.clone(), quiet, digits, guards, native: Native::Digits(d) }
}

/// Middle of each digit, in modules from the first bar.
fn spread(s: &str, from: f32) -> Vec<(f32, String)> {
    s.chars().enumerate().map(|(i, c)| (from + 7.0 * i as f32 + 3.5, c.to_string())).collect()
}

fn ean13(d: &str) -> Result<Code, String> {
    let b = d.as_bytes();
    let parity = PARITY[usize::from(b[0] - b'0')].as_bytes();
    let mut v = vec![1, 1, 1];
    for i in 0..6 {
        digit(&mut v, b[i + 1], parity[i] == b'G');
    }
    v.extend([1, 1, 1, 1, 1]);
    // The right half is the left pattern with bars and spaces swapped, which the running order does by itself.
    b[7..].iter().for_each(|c| digit(&mut v, *c, false));
    v.extend([1, 1, 1]);
    let mut t = vec![(-6.0, d[..1].to_owned())];
    t.extend(spread(&d[1..7], 3.0));
    t.extend(spread(&d[7..], 50.0));
    Ok(retail(v, d.into(), (11, 7), t, vec![(0, 3), (45, 50), (92, 95)]))
}

fn ean8(d: &str) -> Result<Code, String> {
    let b = d.as_bytes();
    let mut v = vec![1, 1, 1];
    b[..4].iter().for_each(|c| digit(&mut v, *c, false));
    v.extend([1, 1, 1, 1, 1]);
    b[4..].iter().for_each(|c| digit(&mut v, *c, false));
    v.extend([1, 1, 1]);
    let mut t = spread(&d[..4], 3.0);
    t.extend(spread(&d[4..], 36.0));
    Ok(retail(v, d.into(), (7, 7), t, vec![(0, 3), (31, 36), (64, 67)]))
}

fn upca(d: &str) -> Result<Code, String> {
    let mut c = ean13(&format!("0{d}"))?;
    let mut t = vec![(-6.0, d[..1].to_owned())];
    t.extend(spread(&d[1..6], 10.0));
    t.extend(spread(&d[6..11], 50.0));
    t.push((101.0, d[11..].to_owned()));
    // The outer digits' bars run down between the numbers as well.
    c.guards = vec![(0, 10), (45, 50), (85, 95)];
    c.digits = t;
    c.quiet = (9, 9);
    c.reads = d.into();
    c.human = d.into();
    c.native = Native::Digits(d.into());
    Ok(c)
}

/// The full UPC-A behind a six-digit short code.
fn expand(sys: char, s: &str) -> String {
    let b = s.as_bytes();
    let c = |r: std::ops::Range<usize>| &s[r];
    let body = match b[5] {
        b'0'..=b'2' => format!("{}{}0000{}", c(0..2), c(5..6), c(2..5)),
        b'3' => format!("{}00000{}", c(0..3), c(3..5)),
        b'4' => format!("{}00000{}", c(0..4), c(4..5)),
        _ => format!("{}0000{}", c(0..5), c(5..6)),
    };
    format!("{sys}{body}")
}

fn shorten(a: &str) -> Option<String> {
    let (m, p) = (&a[1..6], &a[6..11]);
    let tries = [
        format!("{}{}{}", &m[..2], &p[2..5], &m[2..3]),
        format!("{}{}3", &m[..3], &p[3..5]),
        format!("{}{}4", &m[..4], &p[4..5]),
        format!("{m}{}", &p[4..5]),
    ];
    tries.into_iter().find(|t| expand(a.chars().next().unwrap_or('0'), t) == a[..11])
}

fn upce(data: &str) -> Result<Code, String> {
    let d = digits(data, "UPC-E")?;
    let (sys, six, given) = match d.len() {
        6 => ('0', d.clone(), None),
        7 | 8 if d.starts_with(['0', '1']) => (d.chars().next().unwrap_or('0'), d[1..7].to_owned(), d.chars().nth(7)),
        7 | 8 => return Err("UPC-E numbers start with 0 or 1.".into()),
        11 | 12 => {
            let full = with_check(&d, 12, "UPC-A")?;
            if !full.starts_with(['0', '1']) {
                return Err("Only UPC-A numbers starting with 0 or 1 can be shortened to UPC-E.".into());
            }
            let s = shorten(&full).ok_or("This UPC-A number has too few zeros to be shortened to UPC-E. Use UPC-A instead.")?;
            (full.chars().next().unwrap_or('0'), s, None)
        }
        n => return Err(format!("UPC-E needs 6 digits, or a UPC-A number to shorten. This has {n}.")),
    };
    let full = expand(sys, &six);
    let check = check_digit(&full);
    if given.is_some_and(|g| g != check) {
        return Err(format!("The check digit is wrong. This UPC-E should end in {check}."));
    }
    const E: [&str; 10] = ["GGGLLL", "GGLGLL", "GGLLGL", "GGLLLG", "GLGGLL", "GLLGGL", "GLLLGG", "GLGLGL", "GLGLLG", "GLLGLG"];
    let par = E[usize::from(check as u8 - b'0')].as_bytes();
    let mut v = vec![1, 1, 1];
    for (i, c) in six.bytes().enumerate() {
        digit(&mut v, c, (par[i] == b'G') == (sys == '0'));
    }
    v.extend([1, 1, 1, 1, 1, 1]);
    let all = format!("{sys}{six}{check}");
    let mut t = vec![(-6.0, sys.to_string())];
    t.extend(spread(&six, 3.0));
    t.push((57.0, check.to_string()));
    let mut c = retail(v, all, (9, 7), t, vec![(0, 3), (45, 51)]);
    c.native = Native::None;
    Ok(c)
}

// ---- Interleaved 2 of 5 and Code 39. Wide is three times narrow. ----

fn itf(d: &str) -> Pattern {
    const W: [&str; 10] = ["11331", "31113", "13113", "33111", "11313", "31311", "13311", "11133", "31131", "13131"];
    let mut v = vec![1, 1, 1, 1];
    for p in d.as_bytes().chunks(2) {
        let (a, b) = (W[usize::from(p[0] - b'0')].as_bytes(), W[usize::from(p[1] - b'0')].as_bytes());
        for i in 0..5 {
            v.extend([a[i] - b'0', b[i] - b'0']);
        }
    }
    v.extend([3, 1, 1]);
    Pattern::Bars(v)
}

fn code39(d: &str) -> Result<Pattern, String> {
    const CHARS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%*";
    // Nine bits per character, wide elements set, first element highest.
    const BITS: [u16; 44] = [
        0x034, 0x121, 0x061, 0x160, 0x031, 0x130, 0x070, 0x025, 0x124, 0x064, 0x109, 0x049, 0x148, 0x019, 0x118, 0x058, 0x00D, 0x10C, 0x04C, 0x01C, 0x103, 0x043, 0x142, 0x013, 0x112, 0x052, 0x007, 0x106, 0x046, 0x016,
        0x181, 0x0C1, 0x1C0, 0x091, 0x190, 0x0D0, 0x085, 0x184, 0x0C4, 0x0A8, 0x0A2, 0x08A, 0x02A, 0x094,
    ];
    if d.len() > 48 {
        return Err("Keep Code 39 to 48 characters or fewer. Code 128 holds more in less space.".into());
    }
    let mut v = vec![];
    for c in format!("*{d}*").chars().enumerate().map(|(i, c)| if c == '*' && i != 0 && i != d.chars().count() + 1 { '\0' } else { c }) {
        let i = CHARS.find(c).ok_or_else(|| format!("Code 39 cannot hold “{}”. It takes A to Z, digits and - . $ / + %.", if c == '\0' { '*' } else { c }))?;
        for b in (0..9).rev() {
            v.push(if BITS[i] >> b & 1 == 1 { 3 } else { 1 });
        }
        v.push(1);
    }
    v.pop();
    Ok(Pattern::Bars(v))
}

// ---- Code 128 ----

#[rustfmt::skip]
const C128: [&str; 107] = [
"212222","222122","222221","121223","121322","131222","122213","122312","132212","221213","221312","231212","112232","122132","122231","113222","123122","123221","223211","221132","221231","213212","223112","312131","311222","321122","321221","312212","322112","322211","212123","212321","232121","111323","131123","131321","112313","132113","132311","211313","231113","231311","112133","112331","132131","113123","113321","133121","313121","211331","231131","213113","213311","213131","311123","311321","331121","312113","312311","332111","314111","221411","431111","111224","111422","121124","121421","141122","141221","112214","112412","122114","122411","142112","142211","241211","221114","413111","241112","134111","111242","121142","121241","114212","124112","124211","411212","421112","421211","212141","214121","412121","111143","111341","131141","114113","114311","411113","411311","113141","114131","311141","411131","211412","211214","211232","2331112"];

pub const FNC1: u8 = 102;

/// The shortest run of symbols, found by keeping the best path into each code set.
fn code128(groups: &[String], gs1: bool) -> Result<Vec<u8>, String> {
    // None is a separator.
    let mut s: Vec<Option<u8>> = vec![];
    for (i, g) in groups.iter().enumerate() {
        if i > 0 {
            s.push(None);
        }
        for c in g.chars() {
            if !c.is_ascii() {
                return Err(format!("Code 128 cannot hold “{c}”. Use a QR code for accents and other alphabets."));
            }
            s.push(Some(c as u8));
        }
    }
    if s.len() > 80 {
        return Err(format!("{} characters make a Code 128 too wide to scan. Keep it under 80, or use a QR code.", s.len()));
    }
    type Best = Option<Vec<u8>>;
    let n = s.len();
    let mut best: Vec<[Best; 3]> = vec![[None, None, None]; n + 1];
    for (k, slot) in best[0].iter_mut().enumerate() {
        let mut v = vec![103 + k as u8];
        if gs1 {
            v.push(FNC1);
        }
        *slot = Some(v);
    }
    // To code set A, B, C from any other set.
    const SWITCH: [u8; 3] = [101, 100, 99];
    let better = |slot: &mut Best, v: Vec<u8>| {
        if slot.as_ref().is_none_or(|b| v.len() < b.len()) {
            *slot = Some(v);
        }
    };
    for i in 0..=n {
        // Set B first: on a tie, the usual choice.
        for from in [1, 0, 2] {
            for to in 0..3 {
                if let (true, Some(v)) = (from != to, best[i][from].clone()) {
                    // Switching straight after the start is never shorter than starting there.
                    let mut v = v;
                    v.push(SWITCH[to]);
                    better(&mut best[i][to], v);
                }
            }
        }
        if i == n {
            break;
        }
        for set in [1, 0, 2] {
            let Some(v) = best[i][set].clone() else { continue };
            let (val, step) = match (s[i], set) {
                (None, _) => (FNC1, 1),
                (Some(c @ 0..=31), 0) => (c + 64, 1),
                (Some(c @ 32..=95), 0) => (c - 32, 1),
                (Some(c @ 32..=127), 1) => (c - 32, 1),
                (Some(a @ b'0'..=b'9'), 2) => match s.get(i + 1) {
                    Some(Some(b @ b'0'..=b'9')) => ((a - b'0') * 10 + b - b'0', 2),
                    _ => continue,
                },
                _ => continue,
            };
            let mut v = v;
            v.push(val);
            better(&mut best[i + step][set], v);
        }
    }
    let [a, b, c] = best.pop().unwrap_or_default();
    [b, a, c].into_iter().flatten().min_by_key(Vec::len).ok_or_else(|| "Code 128 cannot hold this text.".into())
}

pub fn sum128(v: &[u8]) -> u8 {
    let sum: u32 = v.iter().enumerate().map(|(i, x)| u32::from(*x) * (i as u32).max(1)).sum();
    (sum % 103) as u8
}

fn bars128(v: &[u8]) -> Pattern {
    let mut out = vec![];
    for x in v.iter().copied().chain([sum128(v), 106]) {
        out.extend(C128[usize::from(x)].bytes().map(|b| b - b'0'));
    }
    Pattern::Bars(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Symbology as S;
    fn ok(k: S, d: &str) -> Code {
        encode(k, d, Ecc::M).unwrap_or_else(|e| panic!("{k:?} {d}: {e}"))
    }
    fn bad(k: S, d: &str) -> String {
        encode(k, d, Ecc::M).unwrap_err()
    }
    #[test]
    fn check_digits() {
        assert_eq!(ok(S::Ean13, "400638133393").reads, "4006381333931");
        assert_eq!(ok(S::Ean8, "7351353").reads, "73513537");
        assert_eq!(ok(S::Upca, "03600029145").reads, "036000291452");
        assert!(bad(S::Ean13, "4006381333932").contains("end in 1"));
        assert!(bad(S::Ean13, "12345").contains("12 digits"));
        assert!(bad(S::Ean13, "40063813339X").contains("“X”"));
        assert_eq!(ok(S::Itf14, "1540014128876").reads, "15400141288763");
        assert_eq!(ok(S::Itf14, "4006381333931").reads, "04006381333931");
        assert_eq!(ok(S::Itf, "12345").reads, "012345");
    }
    #[test]
    fn upce_goes_both_ways() {
        for (short, full) in [("01234505", "012000003455"), ("01234531", "012300000451"), ("01234543", "012340000053"), ("01234558", "012345000058")] {
            assert_eq!(expand('0', &short[1..7]) + &short[7..], full);
            assert_eq!(ok(S::Upce, full).reads, short);
            assert_eq!(ok(S::Upce, &short[1..7]).reads, short);
        }
        assert!(bad(S::Upce, "036000291452").contains("too few zeros"));
    }
    #[test]
    fn widths_are_right() {
        for (k, d, n) in [(S::Ean13, "400638133393", 95), (S::Ean8, "7351353", 67), (S::Upca, "03600029145", 95), (S::Upce, "123450", 51)] {
            assert_eq!(ok(k, d).modules(), n, "{k:?}");
        }
        assert!(C128.iter().take(106).all(|c| c.bytes().map(|b| b - b'0').sum::<u8>() == 11));
        // Start, ten digits as five pairs, check, stop.
        assert_eq!(ok(S::Code128, "1234567890").modules(), 11 * 7 + 13);
    }
    #[test]
    fn code128_is_short() {
        let Native::C128(v) = ok(S::Code128, "AB123456cd").native else { panic!() };
        assert_eq!(v, [104, 33, 34, 99, 12, 34, 56, 100, 67, 68]);
        assert!(bad(S::Code128, "Käse").contains("ä"));
        assert!(bad(S::Code39, "A*B").contains("*"));
    }
}
