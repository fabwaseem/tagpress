// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Looks at a food label the way an inspector would: is it all there, can it be read, does it agree with itself?
//! Every rule names the text it comes from. It is a second pair of eyes and not legal advice.
use super::allergens::{self, Allergen, How};
use super::model::*;
use super::scene::{Item, Scene};
use super::template;
use super::text::{Fonts, Style2, spans};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Market {
    #[default]
    Eu,
    Uk,
    Us,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Name,
    Ingredients,
    Contains,
    Quantity,
    Date,
    Maker,
    Storage,
    Lot,
    Strength,
    Nutrition,
}
/// Stored with a design.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Food {
    pub market: Market,
    /// Largest side of the pack, in square centimetres.
    pub surface: Option<f64>,
    /// Sold by the maker in small amounts, straight to shoppers or local shops.
    pub small: bool,
    /// Packed where it is sold, before the shopper chooses it.
    pub direct: bool,
    /// An object's id, "elsewhere" for another label on the pack, or "unneeded".
    pub roles: BTreeMap<Role, String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Weight {
    /// The rule named with it asks for this.
    Must,
    /// Tagpress cannot tell; a person should look.
    Look,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Source {
    pub id: &'static str,
    pub label: &'static str,
    #[serde(skip)]
    pub url: &'static str,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fix {
    pub label: String,
    /// These take the place of the objects with the same ids.
    pub objects: Vec<Obj>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub weight: Weight,
    pub code: &'static str,
    pub object: Option<String>,
    pub title: String,
    pub detail: String,
    pub source: Option<Source>,
    pub fix: Option<Fix>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fact {
    pub role: Role,
    /// here, elsewhere, unneeded or missing
    pub state: &'static str,
    pub object: Option<String>,
    pub text: String,
    /// The buyer pointed at it, rather than Tagpress guessing.
    pub chosen: bool,
    pub needed: bool,
}

macro_rules! src {
    ($id:ident, $k:literal, $l:literal, $u:expr) => {
        const $id: Source = Source { id: $k, label: $l, url: $u };
    };
}
src!(FIC9, "fic9", "Regulation 1169/2011, Article 9", "https://www.legislation.gov.uk/eur/2011/1169/article/9");
src!(FIC13, "fic13", "Regulation 1169/2011, Article 13", "https://www.legislation.gov.uk/eur/2011/1169/article/13");
src!(FIC16, "fic16", "Regulation 1169/2011, Article 16", "https://www.legislation.gov.uk/eur/2011/1169/article/16");
src!(FIC21, "fic21", "Regulation 1169/2011, Article 21", "https://www.legislation.gov.uk/eur/2011/1169/article/21");
src!(FICX, "ficx", "Regulation 1169/2011, Annex X", "https://www.legislation.gov.uk/eur/2011/1169/annex/X");
src!(FICV, "ficv", "Regulation 1169/2011, Annex V", "https://www.legislation.gov.uk/eur/2011/1169/annex/V");
src!(LOT, "lot", "Directive 2011/91/EU, Article 5", "https://www.legislation.gov.uk/eudr/2011/91/article/5");
src!(UKQ, "ukq", "Packaged Goods Regulations 2006, regulation 8", "https://www.legislation.gov.uk/uksi/2006/659/regulation/8");
src!(PPDS, "ppds", "UK guidance on food packed for direct sale", "https://www.gov.uk/government/publications/introduction-to-allergen-labelling-for-ppds-food");
src!(US2, "us2", "21 CFR 101.2", "https://www.law.cornell.edu/cfr/text/21/101.2");
src!(US4, "us4", "21 CFR 101.4", "https://www.law.cornell.edu/cfr/text/21/101.4");
src!(US5, "us5", "21 CFR 101.5", "https://www.law.cornell.edu/cfr/text/21/101.5");
src!(US7, "us7", "21 CFR 101.7", "https://www.law.cornell.edu/cfr/text/21/101.7");
src!(FDA, "fda", "FDA page on food allergies", "https://www.fda.gov/food/nutrition-food-labeling-and-critical-foods/food-allergies");
pub const SOURCES: &[Source] = &[FIC9, FIC13, FIC16, FIC21, FICX, FICV, LOT, UKQ, PPDS, US2, US4, US5, US7, FDA];

struct Seen<'a> {
    obj: &'a Obj,
    item: &'a Item,
    /// As printed, without bold marks.
    plain: String,
    bold: Vec<(usize, usize)>,
}

fn seen<'a>(d: &'a Design, s: &'a Scene) -> Vec<Seen<'a>> {
    s.items
        .iter()
        .filter_map(|item| {
            let obj = d.objects.iter().find(|o| o.id == item.id)?;
            let t = item.text.as_ref().filter(|t| matches!(obj.kind, Kind::Text { .. }) && !t.trim().is_empty())?;
            let (mut plain, mut bold) = (String::new(), vec![]);
            for (part, b) in spans(t) {
                if b {
                    bold.push((plain.len(), plain.len() + part.len()));
                }
                plain.push_str(part);
            }
            Some(Seen { obj, item, plain, bold })
        })
        .collect()
}

fn raw(o: &Obj) -> &str {
    if let Kind::Text { text, .. } = &o.kind { text } else { "" }
}
fn has(t: &str, words: &[&str]) -> bool {
    words.iter().any(|w| t.contains(w))
}

const BEST: &[&str] = &["best before", "mindestens haltbar", "à consommer de préférence", "best by", "best if used by"];
const USE_BY: &[&str] = &["use by", "zu verbrauchen bis", "à consommer jusqu"];

/// Which text on the label plays which part. The buyer can overrule it.
fn guess(role: Role, all: &[Seen]) -> Option<usize> {
    let find = |f: &dyn Fn(&Seen, &str, &str) -> bool| {
        all.iter().position(|s| {
            let low = s.plain.to_lowercase();
            let ask = format!("{} {}", s.obj.name.to_lowercase(), template::fields(raw(s.obj)).join(" ").to_lowercase());
            f(s, low.trim(), &ask)
        })
    };
    match role {
        Role::Ingredients => find(&|_, t, _| ["ingredients", "zutaten", "ingrédients"].iter().any(|w| t.starts_with(w))).or_else(|| find(&|_, _, a| has(a, &["ingredient", "zutat"]))),
        Role::Contains => find(&|_, t, _| t.starts_with("contains") || t.starts_with("allergens:") || t.starts_with("enthält") || t.starts_with("contient")).or_else(|| find(&|_, t, _| t.contains("\ncontains"))),
        Role::Quantity => find(&|_, t, a| quantity(t).is_some() && has(a, &["weight", "net", "quantity", "volume", "size", "gewicht"])).or_else(|| find(&|_, t, _| t.len() < 40 && quantity(t).is_some())),
        Role::Date => find(&|_, t, _| has(t, BEST) || has(t, USE_BY)).or_else(|| find(&|_, _, a| has(a, &["best before", "use by", "expiry", "expires", "bbe"]))),
        Role::Maker => find(&|s, _, a| has(a, &["address", "made by", "producer"]) || (has(a, &["maker"]) && has_address(&s.plain))).or_else(|| find(&|s, t, _| has(t, &["made by", "made in", "produced by", "packed by", "packed for", "manufactured", "distributed by", "hergestellt von", "fabriqué par"]) || has_address(&s.plain))),
        Role::Storage => find(&|_, t, a| has(t, &["store ", "keep ", "refrigerat", "once opened", "kühl", "conserver"]) || has(a, &["storage"])),
        Role::Lot => find(&|_, t, a| has(t, &["batch", "lot ", "lot:", "charge"]) || (has(a, &["batch", "lot number"]) && !has(t, BEST) && !has(t, USE_BY))),
        Role::Strength => find(&|_, t, _| has(t, &["% vol", "%vol", "% abv", "% alc", "alc."])),
        Role::Nutrition => find(&|_, t, _| has(t, &["kcal", "nutrition facts", "calories"])),
        Role::Name => {
            let named = find(&|_, _, a| ["product", "name", "title", "item"].iter().any(|w| a.split(|c: char| !c.is_alphanumeric()).any(|x| x == *w)));
            named.or_else(|| {
                let size = |s: &Seen| s.item.size.unwrap_or(0.0);
                (0..all.len()).filter(|i| quantity(&all[*i].plain).is_none()).max_by(|a, b| size(&all[*a]).total_cmp(&size(&all[*b])))
            })
        }
    }
}

/// A postcode or a ZIP code after some words is good enough to call it an address.
fn has_address(t: &str) -> bool {
    let words: Vec<&str> = t.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
    words.len() >= 4
        && words.windows(2).enumerate().any(|(i, w)| {
            let zip = w[0].len() == 5 && w[0].bytes().all(|b| b.is_ascii_digit());
            let state = w[0].len() == 2 && w[0].bytes().all(|b| b.is_ascii_uppercase()) && w[1].len() >= 5 && w[1].bytes().take(5).all(|b| b.is_ascii_digit());
            let uk = (2..=4).contains(&w[0].len()) && w[0].starts_with(|c: char| c.is_ascii_uppercase()) && w[0].bytes().any(|b| b.is_ascii_digit()) && w[1].len() == 3 && w[1].starts_with(|c: char| c.is_ascii_digit()) && w[1].ends_with(|c: char| c.is_ascii_uppercase());
            i > 0 && (zip || state || uk)
        })
}

/// "Net wt 340 g" as grams or millilitres.
pub fn quantity(t: &str) -> Option<f64> {
    let low = t.to_lowercase();
    let b = low.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() || (i > 0 && b[i - 1].is_ascii_alphanumeric()) {
            i += 1;
            continue;
        }
        let from = i;
        while i < b.len() && (b[i].is_ascii_digit() || matches!(b[i], b'.' | b',')) {
            i += 1;
        }
        let n: f64 = low[from..i].trim_end_matches(['.', ',']).replace(',', ".").parse().ok()?;
        let unit: String = low[i..].trim_start().chars().take_while(|c| c.is_alphabetic()).collect();
        let k = match unit.as_str() {
            "g" | "ml" | "gr" | "grams" => 1.0,
            "kg" | "l" | "litre" | "litres" | "liter" => 1000.0,
            "cl" => 10.0,
            "oz" => 28.35,
            "fl" => 29.57,
            "lb" | "lbs" => 453.6,
            _ => continue,
        };
        return Some(n * k);
    }
    None
}

/// What stands after "best before", and whether it holds a day.
fn dated(t: &str) -> Option<(bool, bool, String)> {
    let low = t.to_lowercase();
    let (at, w) = BEST.iter().chain(USE_BY).find_map(|w| low.find(w).map(|i| (i, *w)))?;
    let best = BEST.contains(&w);
    let rest = low[at + w.len()..].trim_start_matches([' ', ':', '\n', '\t']);
    let end = rest.starts_with("end");
    let rest = rest.trim_start_matches("end").trim_start_matches([' ', ':', '\n']);
    Some((best, end, rest.lines().next().unwrap_or("").trim().to_owned()))
}
fn has_day(s: &str) -> bool {
    let small = s.split(|c: char| !c.is_ascii_digit()).filter(|n| matches!(n.len(), 1 | 2)).count();
    let word = s.split(|c: char| !c.is_alphabetic()).any(|w| w.len() >= 3);
    small >= if word { 1 } else { 2 }
}

struct Judge<'a> {
    d: &'a Design,
    f: &'a Food,
    fonts: &'a Fonts,
    all: Vec<Seen<'a>>,
    out: Vec<Finding>,
}

impl Judge<'_> {
    fn say(&mut self, weight: Weight, code: &'static str, object: Option<&str>, title: impl Into<String>, detail: impl Into<String>, source: Source) {
        self.out.push(Finding { weight, code, object: object.map(str::to_owned), title: title.into(), detail: detail.into(), source: Some(source), fix: None });
    }
    fn fix(&mut self, label: &str, o: Obj) {
        if let Some(f) = self.out.last_mut() {
            f.fix = Some(Fix { label: label.into(), objects: vec![o] });
        }
    }

    /// Letters must reach `need` millimetres. Finds room for them if there is any.
    fn tall(&mut self, i: usize, need: f64, figures: bool, what: &str, source: Source) {
        let s = &self.all[i];
        let Some([x, fig]) = s.item.heights else { return };
        let capitals = s.plain.chars().any(char::is_alphabetic) && !s.plain.chars().any(char::is_lowercase);
        let got = if figures || (capitals && self.f.market == Market::Us) { fig } else { x };
        if got + 0.005 >= need || got <= 0.0 {
            return;
        }
        let Kind::Text { font, weight, italic, align, valign, leading, tracking, fit, .. } = &s.obj.kind else { return };
        let size = (s.item.size.unwrap_or(1.0) * need / got * 10.0).ceil() / 10.0;
        let style = Style2 { font, weight: *weight, italic: *italic, size, align: *align, valign: *valign, leading: *leading, tracking: *tracking, fit: if *fit == Fit::Line { Fit::Line } else { Fit::Wrap } };
        let shown = s.item.text.clone().unwrap_or_default();
        let o = s.obj.clone();
        let l = self.fonts.lay(&shown, &style, o.w, 1e4);
        let part = if figures { "Figures" } else if capitals && self.f.market == Market::Us { "Capitals" } else { "A small x" };
        let title = format!("{what} {} too small", if what == "Ingredients" { "are" } else { "is" });
        let mut detail = format!("{part} print{} {got:.2} mm tall. The rule asks for {need:.2} mm, which takes {size:.1} pt in this font.", if part.starts_with('A') { "s" } else { "" });
        let id = o.id.clone();
        let mut done = o.clone();
        if let Kind::Text { size: z, .. } = &mut done.kind {
            *z = size.max(*z);
        }
        let room = (o.rot == 0.0 && l.w <= o.w + 0.05).then(|| self.room(&o)).flatten();
        let ok = match room {
            _ if l.size + 0.01 < size => false,
            _ if o.rot == 0.0 && l.h <= o.h + 0.02 && l.w <= o.w + 0.05 => true,
            Some((top, bottom)) if l.h <= bottom - top => {
                let h = l.h + 0.05;
                done.y = o.y.min(bottom - h).max(top);
                done.h = h;
                true
            }
            _ => false,
        };
        if !ok {
            detail += &format!(" At that size the text needs {:.1} mm of height and has {:.1} mm. Shorten it, move something, or use a larger label.", l.h, o.h);
        }
        self.say(Weight::Must, "small", Some(&id), title, detail, source);
        if ok {
            self.fix("Make it large enough", done);
        }
    }

    /// Free height around an object: from what is above it to what is below.
    fn room(&self, o: &Obj) -> Option<(f64, f64)> {
        let (mut top, mut bottom) = (1.0, self.d.stock.h - 1.0);
        for p in self.d.objects.iter().filter(|p| p.id != o.id && !p.hidden) {
            if p.x + p.w <= o.x + 0.1 || p.x >= o.x + o.w - 0.1 {
                continue;
            }
            // Something behind the whole text, such as a panel, is no obstacle.
            if p.y <= o.y && p.y + p.h >= o.y + o.h {
                top = f64::max(top, p.y);
                bottom = f64::min(bottom, p.y + p.h);
            } else if p.y + p.h <= o.y + 0.3 {
                top = f64::max(top, p.y + p.h + 0.2);
            } else if p.y >= o.y + o.h - 0.3 {
                bottom = f64::min(bottom, p.y - 0.2);
            } else {
                return None;
            }
        }
        (bottom > top).then_some((top, bottom))
    }
}

fn list(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [a] => a.clone(),
        [a @ .., z] => format!("{} and {z}", a.join(", ")),
    }
}

pub struct Verdict {
    pub facts: Vec<Fact>,
    pub findings: Vec<Finding>,
    /// What the ingredients hold, for comparing with earlier prints.
    pub allergens: Vec<Allergen>,
}

/// The allergens named in a record's own columns, whatever the label shows.
pub fn in_record(rec: &Record) -> Vec<Allergen> {
    let mut v: Vec<Allergen> = rec.iter().filter(|(k, _)| has(&k.to_lowercase(), &["ingredient", "zutat"])).flat_map(|(_, t)| allergens::find(&t.replace("**", ""))).map(|h| h.what).collect();
    v.sort();
    v.dedup();
    v
}

#[allow(clippy::too_many_lines)]
pub fn check(d: &Design, f: &Food, rec: &Record, s: &Scene, fonts: &Fonts, today: Date) -> Verdict {
    use Role as R;
    use Weight::*;
    let us = f.market == Market::Us;
    let mut j = Judge { d, f, fonts, all: seen(d, s), out: vec![] };
    let surface = f.surface.filter(|v| *v > 0.0);
    let tiny = surface.is_some_and(|v| v < 10.0);

    // ---- Who is who ----
    let mut at: BTreeMap<Role, usize> = BTreeMap::new();
    let mut facts = vec![];
    let place = |r: Role, all: &[Seen]| match f.roles.get(&r).map(String::as_str) {
        Some("elsewhere") => ("elsewhere", None, true),
        Some("unneeded") => ("unneeded", None, true),
        Some(id) if all.iter().any(|s| s.obj.id == id) => ("here", all.iter().position(|s| s.obj.id == id), true),
        _ => match guess(r, all) {
            Some(i) => ("here", Some(i), false),
            None => ("missing", None, false),
        },
    };
    let name_of = place(R::Name, &j.all).1.map(|i| j.all[i].plain.to_lowercase()).unwrap_or_default();
    let drink = name_of.split(|c: char| !c.is_alphabetic()).any(|w| matches!(w, "wine" | "beer" | "cider" | "gin" | "vodka" | "whisky" | "whiskey" | "rum" | "liqueur" | "ale" | "stout" | "lager" | "mead" | "brandy"));
    for r in [R::Name, R::Ingredients, R::Contains, R::Quantity, R::Date, R::Maker, R::Storage, R::Lot, R::Strength, R::Nutrition] {
        let needed = match r {
            R::Name => true,
            R::Ingredients => !drink && !tiny,
            R::Quantity => !f.direct,
            R::Date => !us && !f.direct,
            R::Maker => !f.direct && !tiny,
            R::Strength => drink && !us,
            _ => false,
        };
        let (state, i, chosen) = place(r, &j.all);
        if let Some(i) = i {
            at.insert(r, i);
        }
        facts.push(Fact { role: r, state, object: i.map(|i| j.all[i].obj.id.clone()), text: i.map(|i| j.all[i].plain.trim().to_owned()).unwrap_or_default(), chosen, needed });
    }
    let state = |r: Role| facts.iter().find(|x| x.role == r).map_or("missing", |x| x.state);

    // ---- Is it all there? ----
    for x in facts.iter().filter(|x| x.needed && x.state == "missing") {
        let (title, detail) = match x.role {
            R::Name => ("No name of the food", "Say what it is: a brand name alone is not enough."),
            R::Ingredients => ("No ingredients list", "List every ingredient, the largest by weight first."),
            R::Quantity => ("No net quantity", "Give the weight or volume without the packaging."),
            R::Date => ("No date", "Add “Best before” with a date, or “Use by” for food that spoils quickly."),
            R::Maker => ("No maker’s name and address", "Add the name and address of the business that answers for the food."),
            _ => ("No alcoholic strength", "Drinks over 1.2% need it, for example “alc. 5.2% vol”."),
        };
        let source = match (us, x.role) {
            (true, R::Ingredients) => US4,
            (true, R::Maker) => US5,
            (true, R::Quantity) => US7,
            (true, _) => US2,
            _ if f.direct => PPDS,
            _ if tiny => FIC16,
            _ => FIC9,
        };
        j.say(Must, match x.role { R::Name => "no-name", R::Ingredients => "no-ingredients", R::Quantity => "no-quantity", R::Date => "no-date", R::Maker => "no-maker", _ => "no-strength" }, None, title, detail, source);
    }
    if state(R::Nutrition) == "missing" && !f.small && !f.direct && !us && surface.is_none_or(|v| v >= 25.0) && !drink {
        j.say(Look, "no-nutrition", None, "No nutrition table", "Most packed food needs one. Small makers who sell directly or to local shops may leave it out: say so in the settings above, and this goes away.", FICV);
    }

    // ---- Allergens ----
    let ing = at.get(&R::Ingredients).copied();
    let said = at.get(&R::Contains).copied().filter(|c| Some(*c) != ing);
    let mut inside: Vec<Allergen> = ing.map(|i| allergens::find(&j.all[i].plain).into_iter().map(|h| h.what).collect()).unwrap_or_default();
    let column = in_record(rec);
    if ing.is_none() {
        inside.clone_from(&column);
    }
    inside.sort();
    inside.dedup();
    if let Some(i) = ing {
        let s = &j.all[i];
        let (id, text) = (s.obj.id.clone(), s.plain.clone());
        let hits = allergens::find(&text);
        let upper = text.chars().filter(|c| c.is_uppercase()).count() * 10 > text.chars().filter(|c| c.is_alphabetic()).count() * 6;
        let Kind::Text { font, weight, italic, .. } = &s.obj.kind else { return Verdict { facts, findings: j.out, allergens: inside } };
        if !us {
            // Bold that looks the same as the rest emphasises nothing.
            let st = || Style2 { font, weight: *weight, italic: *italic, size: 20.0, align: Align::Left, valign: VAlign::Top, leading: 1.0, tracking: 0.0, fit: Fit::Line };
            let shows = fonts.lay("milk", &st(), 200.0, 50.0).path != fonts.lay("**milk**", &st(), 200.0, 50.0).path;
            let mut plain: Vec<String> = hits
                .iter()
                .filter(|h| {
                    let bold = shows && s.bold.iter().any(|b| b.0 < h.at.1 && b.1 > h.at.0);
                    let caps = !upper && h.word.chars().all(|c| !c.is_lowercase()) && h.word.chars().any(char::is_alphabetic);
                    !bold && !caps
                })
                .map(|h| h.word.clone())
                .collect();
            plain.sort();
            plain.dedup();
            if !plain.is_empty() {
                let mut o = s.obj.clone();
                let can = shows && emphasise(&mut o);
                j.say(Must, "plain-allergen", Some(&id), format!("Not emphasised: {}", list(&plain)), if shows { "Allergens must stand out from the other ingredients, for example in bold.".into() } else { format!("Allergens must stand out, but {font} has no bolder weight than this one. Choose a lighter weight or another font.") }, FIC21);
                if can {
                    j.fix("Set allergens in bold", o);
                }
            }
        }
        // A word such as "whey" needs its allergen by name, right where it stands.
        let part = |p: usize| {
            let mut depth = 0;
            let (mut from, mut to) = (0, text.len());
            for (k, c) in text.char_indices() {
                match c {
                    '(' | '[' => depth += 1,
                    ')' | ']' => depth -= 1,
                    ',' | ';' | '.' if depth <= 0 => {
                        if k < p {
                            from = k;
                        } else {
                            to = k;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            (from, to)
        };
        let contains = said.map(|c| allergens::find(&j.all[c].plain)).unwrap_or_default();
        let mut hidden: Vec<String> = vec![];
        for h in &hits {
            let named = |x: &allergens::Hit| x.what == h.what && (x.how == How::Name || (x.how == How::Clear && (!us || h.what != Allergen::Milk))) && (h.what != Allergen::Gluten || !us || x.wheat);
            let (a, b) = part(h.at.0);
            let ok = if us { !h.what.us() || (h.what == Allergen::Gluten && !h.wheat) || hits.iter().chain(&contains).any(named) } else { hits.iter().any(|x| x.at.0 >= a && x.at.1 <= b && named(x)) };
            if !ok {
                let n = format!("{} ({})", h.word, if h.what == Allergen::Nuts { "which nut?" } else if h.what == Allergen::Gluten { if h.wheat { "wheat" } else { "which cereal?" } } else { h.what.name() });
                if !hidden.contains(&n) {
                    hidden.push(n);
                }
            }
        }
        if !hidden.is_empty() {
            j.say(Must, "hidden-allergen", Some(&id), format!("Name the allergen: {}", list(&hidden)), if us { "Put the food source in brackets after the ingredient, or in a “Contains” line next to the list." } else { "A shopper with an allergy may not know this word. Write the allergen next to it, as shown in brackets." }, if us { FDA } else { FIC21 });
        }
        for (w, ask) in allergens::vague(&text) {
            j.say(Look, "vague", Some(&id), format!("“{w}” could hide an allergen"), format!("{ask} Say it in the list."), if us { FDA } else { FIC21 });
        }
    }
    // The label against its own words, and the table against itself.
    if let Some(c) = said {
        let (id, text) = (j.all[c].obj.id.clone(), j.all[c].plain.clone());
        let mut there: Vec<Allergen> = allergens::find(&text).into_iter().map(|h| h.what).collect();
        there.sort();
        there.dedup();
        let known = ing.is_some() || !column.is_empty();
        let left: Vec<String> = inside.iter().filter(|a| (!us || a.us()) && !there.contains(a)).map(|a| a.name().to_owned()).collect();
        if !left.is_empty() {
            j.say(Must, "contains-short", Some(&id), format!("“Contains” leaves out {}", list(&left)), if ing.is_some() { "The ingredients list names it." } else { "The Ingredients column of the table names it." }, if us { FDA } else { FIC21 });
        }
        let more: Vec<String> = there.iter().filter(|a| known && !inside.contains(a)).map(|a| a.name().to_owned()).collect();
        if !more.is_empty() {
            j.say(Look, "contains-long", Some(&id), format!("{} {} not in the ingredients", cap(&list(&more)), if more.len() == 1 { "is" } else { "are" }), "Either the ingredients list misses something, or this line says too much.", if us { FDA } else { FIC21 });
        }
    }
    // A column of the table feeds other labels too, such as pictures of allergens.
    if said.is_none()
        && let Some((name, text)) = rec.iter().find(|(k, _)| matches!(k.trim().to_lowercase().as_str(), "contains" | "allergens" | "allergene" | "allergènes"))
    {
        let there: Vec<Allergen> = allergens::find(text).into_iter().map(|h| h.what).collect();
        let left: Vec<String> = inside.iter().filter(|a| !there.contains(a)).map(|a| a.name().to_owned()).collect();
        if !left.is_empty() {
            j.say(Must, "column-short", None, format!("The {name} column leaves out {}", list(&left)), "The ingredients name it. Correct the table: other labels use that column.", if us { FDA } else { FIC21 });
        }
    }
    let whole: String = j.all.iter().map(|s| s.plain.to_lowercase().replace('-', " ")).collect::<Vec<_>>().join("\n");
    use Allergen as A;
    let claims: &[(&[&str], &str, &[A])] = &[
        (&["gluten free", "glutenfrei", "sans gluten"], "gluten free", &[A::Gluten]),
        (&["dairy free", "milk free", "milchfrei", "sans lait"], "dairy free", &[A::Milk]),
        (&["nut free", "nussfrei"], "nut free", &[A::Nuts, A::Peanuts]),
        (&["egg free"], "egg free", &[A::Eggs]),
        (&["soy free", "soya free"], "soya free", &[A::Soy]),
        (&["vegan"], "vegan", &[A::Milk, A::Eggs, A::Fish, A::Crustaceans, A::Molluscs]),
        (&["none of the 14", "no allergens", "allergen free"], "free of the listed allergens", &[A::Gluten, A::Crustaceans, A::Eggs, A::Fish, A::Peanuts, A::Soy, A::Milk, A::Nuts, A::Celery, A::Mustard, A::Sesame, A::Sulphites, A::Lupin, A::Molluscs]),
    ];
    for (words, claim, not) in claims {
        let Some(w) = words.iter().find(|w| whole.contains(**w)) else { continue };
        let bad: Vec<String> = not.iter().filter(|a| inside.contains(a) || column.contains(a)).map(|a| a.name().to_owned()).collect();
        if !bad.is_empty() {
            let id = j.all.iter().find(|s| s.plain.to_lowercase().replace('-', " ").contains(w)).map(|s| s.obj.id.clone());
            // Oats without gluten exist, so a person has to decide about that one.
            j.say(if *claim == "gluten free" { Look } else { Must }, "claim", id.as_deref(), format!("Says {claim}, but the ingredients name {}", list(&bad)), "One of the two is wrong. Correct it before this label leaves the shop.", if us { FDA } else { FIC21 });
        }
    }

    // ---- Date and lot ----
    if let Some(i) = at.get(&R::Date).copied().filter(|_| !us) {
        let (id, t) = (j.all[i].obj.id.clone(), j.all[i].plain.clone());
        match dated(&t) {
            None => j.say(Must, "date-words", Some(&id), "The date has no words", "Write “Best before” or “Use by” in front of it, so that nobody has to guess.", FICX),
            Some((best, end, rest)) if rest.is_empty() => {
                let _ = (best, end);
                j.say(Look, "date-where", Some(&id), "Is there a date after these words?", "Tagpress found the words but no date behind them. If it is stamped on by hand, leave room for it.", FICX);
            }
            Some((best, end, rest)) => {
                let day = has_day(&rest);
                if best && !end && !day {
                    j.say(Must, "date-end", Some(&id), "Write “Best before end”", "Without a day, the words are “Best before end” and then the month and year.", FICX);
                    let mut o = j.all[i].obj.clone();
                    if let Kind::Text { text, .. } = &mut o.kind
                        && let Some(k) = text.to_lowercase().find("best before")
                        && text.is_char_boundary(k + 11)
                    {
                        text.insert_str(k + 11, " end");
                        j.fix("Add the word", o);
                    }
                } else if best && end && day {
                    j.say(Look, "date-end", Some(&id), "“Best before end” with a day", "“End” is for dates without a day. Take it out, or leave out the day.", FICX);
                }
                if day && let Ok(when) = template::date(&rest) && when < today {
                    j.say(Must, "date-past", Some(&id), "The date has already passed", format!("It says {rest}. Check the date it is counted from."), FICX);
                }
                if !day && state(R::Lot) == "missing" && !f.direct {
                    j.say(Must, "no-lot", None, "No batch or lot number", "A date with day and month can stand in for it. This date has no day, so the label needs a lot number.", LOT);
                }
            }
        }
    }

    // ---- Can it be read? ----
    let need = if us { 25.4 / 16.0 } else if surface.is_some_and(|v| v < 80.0) { 0.9 } else { 1.2 };
    let mut done = vec![];
    for (r, i) in &at {
        let wanted = facts.iter().any(|x| x.role == *r && x.needed) || matches!(r, R::Contains | R::Storage | R::Nutrition | R::Strength);
        if !wanted || done.contains(i) {
            continue;
        }
        done.push(*i);
        let what = match r {
            R::Name => "The name",
            R::Ingredients => "Ingredients",
            R::Contains => "The allergen line",
            R::Quantity => "The quantity",
            R::Date => "The date",
            R::Maker => "The address",
            R::Storage => "The storage advice",
            R::Strength => "The strength",
            _ => "This text",
        };
        if *r == R::Quantity && us {
            // By the area of the front, which is taken to be the largest side.
            let (need, _) = match surface.unwrap_or(0.0) { v if v <= 32.3 => (1.59, ()), v if v <= 161.3 => (3.18, ()), v if v <= 645.2 => (4.76, ()), v if v <= 2580.0 => (6.35, ()), _ => (12.7, ()) };
            j.tall(*i, need, false, what, US7);
        } else if *r == R::Quantity && f.market == Market::Uk && let Some(q) = quantity(&j.all[*i].plain) {
            let need = if q <= 50.0 { 2.0 } else if q <= 200.0 { 3.0 } else if q <= 1000.0 { 4.0 } else { 6.0 };
            j.tall(*i, need, true, what, UKQ);
        } else {
            j.tall(*i, need, false, what, if us { US2 } else { FIC13 });
        }
    }
    if us && surface.is_some_and(|v| v > 32.3)
        && let Some(i) = at.get(&R::Quantity)
        && let Some(ink) = j.all[*i].item.ink
        && ink[1] + ink[3] / 2.0 < s.h * 0.7
    {
        let id = j.all[*i].obj.id.clone();
        j.say(Look, "low", Some(&id), "Net quantity sits high on the label", "On the front of the pack it belongs in the bottom 30 percent.", US7);
    }
    j.out.sort_by_key(|f| f.weight);
    Verdict { facts, findings: j.out, allergens: if inside.is_empty() { column } else { inside } }
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Bold allergens: through the filter for a field, or in the text itself.
fn emphasise(o: &mut Obj) -> bool {
    let Kind::Text { text, .. } = &mut o.kind else { return false };
    let before = text.clone();
    let mut out = String::new();
    let mut rest = before.as_str();
    while let Some(a) = rest.find('{') {
        let Some(b) = rest[a..].find('}').map(|b| a + b) else { break };
        out += &allergens::bold(&rest[..a]);
        let body = &rest[a + 1..b];
        let low = body.to_lowercase();
        if has(&low, &["ingredient", "zutat"]) && !low.contains("|allergens") {
            out += &format!("{{{body}|allergens}}");
        } else {
            out += &rest[a..=b];
        }
        rest = &rest[b + 1..];
    }
    out += &allergens::bold(rest);
    *text = out;
    *text != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::scene::{self, Device};
    use crate::core::starters;
    fn text(id: &str, t: &str, y: f64, h: f64, size: f64) -> Obj {
        Obj { id: id.into(), name: id.into(), x: 3.0, y, w: 74.0, h, rot: 0.0, locked: false, hidden: false, when: None, kind: Kind::Text { text: t.into(), font: "Barlow".into(), weight: 400, italic: false, size, align: Align::Left, valign: VAlign::Top, leading: 1.15, tracking: 0.0, fit: Fit::Wrap, color: "#000000".into(), caps: false } }
    }
    fn good() -> Design {
        let mut d = Design { food: Some(Food { small: true, ..Default::default() }), ..starters::blank() };
        d.stock.h = 60.0;
        d.objects = vec![
            text("name", "Oat and hazelnut biscuits", 2.0, 7.0, 16.0),
            text("list", "Ingredients: {Ingredients|allergens}", 10.0, 14.0, 7.5),
            text("net", "200 g", 26.0, 6.0, 14.0),
            text("when", "Best before 14.02.2031", 33.0, 4.0, 8.0),
            text("who", "Made by Hilltop Bakery, 4 Mill Road, Leeds LS1 4AB", 40.0, 8.0, 8.0),
        ];
        d
    }
    fn look(d: &Design, list: &str) -> Verdict {
        let rec = Record::from([("Ingredients".to_owned(), list.to_owned())]);
        let fonts = Fonts::default();
        let s = scene::build(d, &rec, &Ctx::default(), Device::dpi(300, false), &fonts, &|_| None);
        check(d, d.food.as_ref().unwrap(), &rec, &s, &fonts, jiff::civil::date(2026, 12, 24))
    }
    const LIST: &str = "Oats, sugar, butter (milk), hazelnuts 12%, salt";
    fn codes(l: &Verdict) -> Vec<&'static str> {
        l.findings.iter().map(|f| f.code).collect()
    }
    fn set(d: &mut Design, id: &str, t: &str) {
        if let Some(Kind::Text { text, .. }) = d.objects.iter_mut().find(|o| o.id == id).map(|o| &mut o.kind) {
            *text = t.into();
        }
    }
    #[test]
    fn a_complete_label_has_nothing_to_say() {
        for m in [Market::Eu, Market::Uk] {
            let mut d = good();
            d.food.as_mut().unwrap().market = m;
            let l = look(&d, LIST);
            assert_eq!(l.findings, [], "{m:?}");
            assert_eq!(l.allergens, [Allergen::Gluten, Allergen::Milk, Allergen::Nuts]);
        }
    }
    #[test]
    fn missing_parts_are_named_and_can_be_elsewhere() {
        let mut d = good();
        d.objects.truncate(1);
        assert_eq!(codes(&look(&d, LIST)), ["no-ingredients", "no-quantity", "no-date", "no-maker"]);
        let f = d.food.as_mut().unwrap();
        for r in [Role::Ingredients, Role::Quantity, Role::Date] {
            f.roles.insert(r, "elsewhere".into());
        }
        assert_eq!(codes(&look(&d, LIST)), ["no-maker"]);
        // Packed for direct sale needs only the name and the list.
        *d.food.as_mut().unwrap() = Food { market: Market::Uk, direct: true, ..Default::default() };
        assert_eq!(codes(&look(&d, LIST)), ["no-ingredients"]);
    }
    #[test]
    fn plain_allergens_are_found_and_fixed() {
        let mut d = good();
        set(&mut d, "list", "Ingredients: {Ingredients}");
        let l = look(&d, LIST);
        assert_eq!(codes(&l), ["plain-allergen"]);
        d.objects[1] = l.findings[0].fix.as_ref().unwrap().objects[0].clone();
        assert_eq!(codes(&look(&d, LIST)), [] as [&str; 0]);
        // Typed text and capitals.
        set(&mut d, "list", "Ingredients: oats, MILK, salt");
        let l = look(&d, "");
        assert!(l.findings[0].title.ends_with("oats"), "{:?}", l.findings);
        assert_eq!(raw(&l.findings[0].fix.as_ref().unwrap().objects[0]), "Ingredients: **oats**, **MILK**, salt");
        // Bold on bold shows nothing.
        let mut d = good();
        if let Kind::Text { weight, .. } = &mut d.objects[1].kind {
            *weight = 800;
        }
        let l = look(&d, LIST);
        assert!(l.findings[0].code == "plain-allergen" && l.findings[0].fix.is_none());
    }
    #[test]
    fn hidden_and_vague_words() {
        assert_eq!(codes(&look(&good(), "Oats, whey powder, tahini (sesame)")), ["hidden-allergen"]);
        assert_eq!(codes(&look(&good(), "Flour, sugar")), ["vague"]);
        assert!(look(&good(), "Oats, mixed nuts").findings[0].title.contains("which nut?"));
    }
    #[test]
    fn a_label_must_agree_with_itself() {
        let mut d = good();
        set(&mut d, "name", "Vegan biscuits, gluten-free");
        let l = look(&d, LIST);
        assert_eq!(codes(&l), ["claim", "claim"]);
        assert!(l.findings[0].title.contains("vegan") && l.findings[0].weight == Weight::Must);
        let mut d = good();
        d.objects.push(text("c", "Contains: milk, egg", 50.0, 5.0, 8.0));
        let l = look(&d, LIST);
        assert_eq!(codes(&l), ["contains-short", "contains-long"]);
        assert!(l.findings[0].title.contains("cereals") && l.findings[0].title.contains("nuts"));
    }
    #[test]
    fn dates() {
        let mut d = good();
        set(&mut d, "when", "Best before 02.2031");
        let l = look(&d, LIST);
        assert_eq!(codes(&l), ["date-end", "no-lot"]);
        assert_eq!(raw(&l.findings[0].fix.as_ref().unwrap().objects[0]), "Best before end 02.2031");
        set(&mut d, "when", "Best before 14.02.2024");
        assert_eq!(codes(&look(&d, LIST)), ["date-past"]);
        d.food.as_mut().unwrap().roles.insert(Role::Date, "when".into());
        set(&mut d, "when", "14.02.2031");
        assert_eq!(codes(&look(&d, LIST)), ["date-words"]);
    }
    #[test]
    fn small_print_is_measured_on_the_letters() {
        let mut d = good();
        let size = |d: &mut Design, i: usize, z: f64| {
            if let Kind::Text { size, .. } = &mut d.objects[i].kind {
                *size = z;
            }
        };
        size(&mut d, 1, 5.5);
        let l = look(&d, LIST);
        assert_eq!(codes(&l), ["small"]);
        d.objects[1] = l.findings[0].fix.as_ref().unwrap().objects[0].clone();
        assert_eq!(codes(&look(&d, LIST)), [] as [&str; 0]);
        // A small pack may use smaller letters.
        size(&mut d, 1, 5.5);
        d.food.as_mut().unwrap().surface = Some(60.0);
        assert_eq!(codes(&look(&d, LIST)), [] as [&str; 0]);
        // The figures of a UK weight have their own height.
        let mut d = good();
        d.food.as_mut().unwrap().market = Market::Uk;
        size(&mut d, 2, 9.0);
        assert_eq!(codes(&look(&d, LIST)), ["small"]);
    }
    #[test]
    fn united_states() {
        let mut d = good();
        d.food.as_mut().unwrap().market = Market::Us;
        set(&mut d, "list", "Ingredients: {Ingredients}");
        for o in &mut d.objects {
            if let Kind::Text { size, .. } = &mut o.kind {
                *size = size.max(9.2);
            }
        }
        // Bold is not asked for; a source for whey is.
        let l = look(&d, "Wheat flour, whey, barley");
        assert_eq!(codes(&l), ["hidden-allergen"], "{:?}", l.findings);
        d.objects.push(text("c", "Contains wheat and milk", 52.0, 5.0, 9.2));
        assert_eq!(codes(&look(&d, "Wheat flour, whey")), [] as [&str; 0]);
        assert_eq!(codes(&look(&d, "Wheat flour, whey, egg")), ["contains-short"]);
    }
    #[test]
    fn reads_quantities_and_addresses() {
        assert_eq!(quantity("Net wt 340 g"), Some(340.0));
        assert_eq!(quantity("1,5 l"), Some(1500.0));
        assert_eq!(quantity("12% salt"), None);
        assert_eq!(quantity("B12 g"), None);
        assert!(has_address("Hilltop Bakery, 4 Mill Road, Leeds LS1 4AB") && has_address("Foo Farm, 1 Main St, Portland OR 97201") && !has_address("Small batch, made by hand"));
    }
}
