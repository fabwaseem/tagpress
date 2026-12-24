// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Outlines in millimetres, and just enough SVG path reading for the symbol library.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    M(f32, f32),
    L(f32, f32),
    Q(f32, f32, f32, f32),
    C(f32, f32, f32, f32, f32, f32),
    Z,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Path(pub Vec<Seg>);

/// `[a b c d e f]`: x' = a·x + c·y + e, y' = b·x + d·y + f.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tf(pub [f64; 6]);
impl Tf {
    pub const ID: Tf = Tf([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    pub fn at(x: f64, y: f64) -> Tf {
        Tf([1.0, 0.0, 0.0, 1.0, x, y])
    }
    pub fn scale(x: f64, y: f64) -> Tf {
        Tf([x, 0.0, 0.0, y, 0.0, 0.0])
    }
    /// Clockwise on a page whose y runs down.
    pub fn turn(deg: f64, cx: f64, cy: f64) -> Tf {
        let (s, c) = deg.to_radians().sin_cos();
        Tf([c, s, -s, c, cx - c * cx + s * cy, cy - s * cx - c * cy])
    }
    /// `self` first, then `next`.
    pub fn then(self, next: Tf) -> Tf {
        let ([a, b, c, d, e, f], n) = (self.0, next.0);
        Tf([n[0] * a + n[2] * b, n[1] * a + n[3] * b, n[0] * c + n[2] * d, n[1] * c + n[3] * d, n[0] * e + n[2] * f + n[4], n[1] * e + n[3] * f + n[5]])
    }
    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        let t = self.0;
        (t[0] * x + t[2] * y + t[4], t[1] * x + t[3] * y + t[5])
    }
}

impl Path {
    pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
        let (x, y, r, b) = (x as f32, y as f32, (x + w) as f32, (y + h) as f32);
        Path(vec![Seg::M(x, y), Seg::L(r, y), Seg::L(r, b), Seg::L(x, b), Seg::Z])
    }
    pub fn rounded(x: f64, y: f64, w: f64, h: f64, r: f64) -> Path {
        let r = r.min(w / 2.0).min(h / 2.0);
        if r <= 0.0 {
            return Path::rect(x, y, w, h);
        }
        let k = r * 0.447_715_3;
        let f = |v: f64| v as f32;
        let (e, b) = (x + w, y + h);
        Path(vec![
            Seg::M(f(x + r), f(y)),
            Seg::L(f(e - r), f(y)),
            Seg::C(f(e - k), f(y), f(e), f(y + k), f(e), f(y + r)),
            Seg::L(f(e), f(b - r)),
            Seg::C(f(e), f(b - k), f(e - k), f(b), f(e - r), f(b)),
            Seg::L(f(x + r), f(b)),
            Seg::C(f(x + k), f(b), f(x), f(b - k), f(x), f(b - r)),
            Seg::L(f(x), f(y + r)),
            Seg::C(f(x), f(y + k), f(x + k), f(y), f(x + r), f(y)),
            Seg::Z,
        ])
    }
    pub fn oval(x: f64, y: f64, w: f64, h: f64) -> Path {
        let (rx, ry) = (w / 2.0, h / 2.0);
        Path::rounded(-1.0, -1.0, 2.0, 2.0, 1.0).map(Tf::scale(rx, ry).then(Tf::at(x + rx, y + ry)))
    }
    pub fn poly(points: &[(f64, f64)]) -> Path {
        let mut v: Vec<Seg> = points.iter().enumerate().map(|(i, (x, y))| if i == 0 { Seg::M(*x as f32, *y as f32) } else { Seg::L(*x as f32, *y as f32) }).collect();
        v.push(Seg::Z);
        Path(v)
    }
    pub fn map(&self, t: Tf) -> Path {
        let p = |x: f32, y: f32| {
            let (x, y) = t.apply(f64::from(x), f64::from(y));
            (x as f32, y as f32)
        };
        Path(
            self.0
                .iter()
                .map(|s| match *s {
                    Seg::M(x, y) => {
                        let a = p(x, y);
                        Seg::M(a.0, a.1)
                    }
                    Seg::L(x, y) => {
                        let a = p(x, y);
                        Seg::L(a.0, a.1)
                    }
                    Seg::Q(a, b, x, y) => {
                        let (a, z) = (p(a, b), p(x, y));
                        Seg::Q(a.0, a.1, z.0, z.1)
                    }
                    Seg::C(a, b, c, d, x, y) => {
                        let (a, b, z) = (p(a, b), p(c, d), p(x, y));
                        Seg::C(a.0, a.1, b.0, b.1, z.0, z.1)
                    }
                    Seg::Z => Seg::Z,
                })
                .collect(),
        )
    }
    /// Left, top, right, bottom of the control points. Never smaller than the drawing.
    pub fn bounds(&self) -> Option<[f64; 4]> {
        let mut b: Option<[f32; 4]> = None;
        let mut add = |x: f32, y: f32| {
            b = Some(b.map_or([x, y, x, y], |b| [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]));
        };
        for s in &self.0 {
            match *s {
                Seg::M(x, y) | Seg::L(x, y) => add(x, y),
                Seg::Q(a, b, x, y) => {
                    add(a, b);
                    add(x, y);
                }
                Seg::C(a, b, c, d, x, y) => {
                    add(a, b);
                    add(c, d);
                    add(x, y);
                }
                Seg::Z => {}
            }
        }
        b.map(|b| b.map(f64::from))
    }
    pub fn svg(&self) -> String {
        use std::fmt::Write;
        let mut s = String::with_capacity(self.0.len() * 14);
        // A thousandth of a millimetre is plenty for the screen.
        let r = |v: f32| (v * 1000.0).round() / 1000.0;
        for g in &self.0 {
            let _ = match *g {
                Seg::M(x, y) => write!(s, "M{} {}", r(x), r(y)),
                Seg::L(x, y) => write!(s, "L{} {}", r(x), r(y)),
                Seg::Q(a, b, x, y) => write!(s, "Q{} {} {} {}", r(a), r(b), r(x), r(y)),
                Seg::C(a, b, c, d, x, y) => write!(s, "C{} {} {} {} {} {}", r(a), r(b), r(c), r(d), r(x), r(y)),
                Seg::Z => write!(s, "Z"),
            };
        }
        s
    }
    pub fn extend(&mut self, other: Path) {
        self.0.extend(other.0);
    }

    /// Read an SVG path. Returns None if anything is not understood.
    pub fn parse(d: &str) -> Option<Path> {
        let mut t = Tokens { s: d.as_bytes(), i: 0 };
        let mut out = vec![];
        let (mut x, mut y, mut sx, mut sy) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let (mut cmd, mut last) = (b' ', (0.0, 0.0));
        let mut before = b' ';
        while let Some(c) = t.peek() {
            if c.is_ascii_alphabetic() {
                cmd = c;
                t.i += 1;
            } else if cmd == b' ' || cmd.eq_ignore_ascii_case(&b'z') {
                return None;
            }
            let rel = cmd.is_ascii_lowercase();
            let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
            let up = cmd.to_ascii_uppercase();
            let f = |v: f64| v as f32;
            match up {
                b'M' | b'L' => {
                    (x, y) = (ox + t.num()?, oy + t.num()?);
                    if up == b'M' {
                        (sx, sy) = (x, y);
                        out.push(Seg::M(f(x), f(y)));
                        cmd = if rel { b'l' } else { b'L' };
                    } else {
                        out.push(Seg::L(f(x), f(y)));
                    }
                }
                b'H' => {
                    x = ox + t.num()?;
                    out.push(Seg::L(f(x), f(y)));
                }
                b'V' => {
                    y = oy + t.num()?;
                    out.push(Seg::L(f(x), f(y)));
                }
                b'C' | b'S' => {
                    let (a, b) = if up == b'C' {
                        (ox + t.num()?, oy + t.num()?)
                    } else if matches!(before, b'C' | b'S') {
                        (2.0 * x - last.0, 2.0 * y - last.1)
                    } else {
                        (x, y)
                    };
                    last = (ox + t.num()?, oy + t.num()?);
                    (x, y) = (ox + t.num()?, oy + t.num()?);
                    out.push(Seg::C(f(a), f(b), f(last.0), f(last.1), f(x), f(y)));
                }
                b'Q' | b'T' => {
                    last = if up == b'Q' {
                        (ox + t.num()?, oy + t.num()?)
                    } else if matches!(before, b'Q' | b'T') {
                        (2.0 * x - last.0, 2.0 * y - last.1)
                    } else {
                        (x, y)
                    };
                    (x, y) = (ox + t.num()?, oy + t.num()?);
                    out.push(Seg::Q(f(last.0), f(last.1), f(x), f(y)));
                }
                b'A' => {
                    let (rx, ry, tilt) = (t.num()?, t.num()?, t.num()?);
                    let (large, sweep) = (t.flag()?, t.flag()?);
                    let (ex, ey) = (ox + t.num()?, oy + t.num()?);
                    arc(&mut out, (x, y), (rx, ry), tilt, large, sweep, (ex, ey));
                    (x, y) = (ex, ey);
                }
                b'Z' => {
                    out.push(Seg::Z);
                    (x, y) = (sx, sy);
                }
                _ => return None,
            }
            before = up;
        }
        Some(Path(out))
    }
}

struct Tokens<'a> {
    s: &'a [u8],
    i: usize,
}
impl Tokens<'_> {
    fn peek(&mut self) -> Option<u8> {
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
            self.i += 1;
        }
        self.s.get(self.i).copied()
    }
    fn flag(&mut self) -> Option<bool> {
        let c = self.peek()?;
        self.i += 1;
        matches!(c, b'0' | b'1').then_some(c == b'1')
    }
    fn num(&mut self) -> Option<f64> {
        self.peek()?;
        let from = self.i;
        let mut dot = false;
        while let Some(c) = self.s.get(self.i) {
            let ok = c.is_ascii_digit()
                || (matches!(c, b'-' | b'+') && (self.i == from || matches!(self.s[self.i - 1], b'e' | b'E')))
                || (matches!(c, b'e' | b'E') && self.i > from)
                || (*c == b'.' && !std::mem::replace(&mut dot, true));
            if !ok {
                break;
            }
            self.i += 1;
        }
        std::str::from_utf8(&self.s[from..self.i]).ok()?.parse().ok()
    }
}

/// SVG arc to cubics (W3C implementation notes F.6).
fn arc(out: &mut Vec<Seg>, (x1, y1): (f64, f64), (rx, ry): (f64, f64), tilt: f64, large: bool, sweep: bool, (x2, y2): (f64, f64)) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 || (x1 == x2 && y1 == y2) {
        out.push(Seg::L(x2 as f32, y2 as f32));
        return;
    }
    let (s, c) = tilt.to_radians().sin_cos();
    let (dx, dy) = ((x1 - x2) / 2.0, (y1 - y2) / 2.0);
    let (px, py) = (c * dx + s * dy, -s * dx + c * dy);
    let big = (px / rx).powi(2) + (py / ry).powi(2);
    if big > 1.0 {
        rx *= big.sqrt();
        ry *= big.sqrt();
    }
    let den = (rx * py).powi(2) + (ry * px).powi(2);
    let k = (((rx * ry).powi(2) - den) / den).max(0.0).sqrt() * if large == sweep { -1.0 } else { 1.0 };
    let (qx, qy) = (k * rx * py / ry, -k * ry * px / rx);
    let (cx, cy) = (c * qx - s * qy + (x1 + x2) / 2.0, s * qx + c * qy + (y1 + y2) / 2.0);
    let a0 = ((py - qy) / ry).atan2((px - qx) / rx);
    let a1 = ((-py - qy) / ry).atan2((-px - qx) / rx);
    let mut sweep_by = a1 - a0;
    if sweep && sweep_by < 0.0 {
        sweep_by += std::f64::consts::TAU;
    } else if !sweep && sweep_by > 0.0 {
        sweep_by -= std::f64::consts::TAU;
    }
    let n = (sweep_by.abs() / std::f64::consts::FRAC_PI_2).ceil().max(1.0);
    let step = sweep_by / n;
    let t = 4.0 / 3.0 * (step / 4.0).tan();
    let at = |u: f64, v: f64| ((cx + c * rx * u - s * ry * v) as f32, (cy + s * rx * u + c * ry * v) as f32);
    for i in 0..n as usize {
        let (a, b) = (a0 + step * i as f64, a0 + step * (i + 1) as f64);
        let ((sa, ca), (sb, cb)) = (a.sin_cos(), b.sin_cos());
        let (p, q, r) = (at(ca - t * sa, sa + t * ca), at(cb + t * sb, sb - t * cb), at(cb, sb));
        out.push(Seg::C(p.0, p.1, q.0, q.1, r.0, r.1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_packed_svg() {
        let p = Path::parse("M3 7a4 4 0 0 1 4-4h.5.5v1.5L7-3z").unwrap();
        assert!(matches!(p.0[0], Seg::M(3.0, 7.0)));
        assert!(matches!(p.0.last(), Some(Seg::Z)));
        let Some(Seg::C(.., x, y)) = p.0.get(1) else { panic!("{p:?}") };
        assert!((x - 7.0).abs() < 1e-4 && (y - 3.0).abs() < 1e-4);
        assert!(p.0.contains(&Seg::L(7.0, -3.0)));
        assert!(Path::parse("M1 1 X2").is_none());
    }
    #[test]
    fn turns_about_the_middle() {
        let (x, y) = Tf::turn(90.0, 5.0, 5.0).apply(5.0, 0.0);
        assert!((x - 10.0).abs() < 1e-9 && (y - 5.0).abs() < 1e-9);
    }
}
