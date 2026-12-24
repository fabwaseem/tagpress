// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Ready-made designs, each with sample records so it looks finished at once.
use super::food::{Food, Role};
use super::gs1::check_digit;
use super::model::*;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Table {
    pub id: &'static str,
    pub name: &'static str,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}
#[derive(Debug, Clone, Serialize)]
pub struct Starter {
    pub id: &'static str,
    pub group: &'static str,
    pub blurb: &'static str,
    pub design: Design,
}

const INK: &str = "#16130f";
const DISPLAY: &str = "DM Serif Display";
const TIGHT: &str = "Barlow Condensed";
const BODY: &str = "Barlow";

/// The sample row that shows a starter at its best.
pub fn shows(id: &str) -> usize {
    match id {
        "allergens" => 5,
        "ingredients" | "shelf-price" => 1,
        _ => 0,
    }
}

pub fn blank() -> Design {
    Design { id: String::new(), name: "Untitled label".into(), stock: roll("custom", "Label", 80.0, 50.0, OutlineKind::Rect, 2.0, 0.0), dpi: 203, mono: false, paper: "#ffffff".into(), objects: vec![], table: None, food: None }
}

fn roll(id: &str, name: &str, w: f64, h: f64, kind: OutlineKind, r: f64, hole: f64) -> Stock {
    Stock { id: id.into(), vendor: "Custom".into(), code: format!("{w:.0} × {h:.0}"), name: name.into(), w, h, shape: Outline { kind, r, hole }, media: Media::Roll { gap: 3.0, across: 1, across_gap: 0.0, mark: Mark::Gap } }
}
fn shelf(id: &str) -> Stock {
    super::stock::shelves().into_iter().flat_map(|s| s.items).find(|s| s.id == id).unwrap_or_else(|| blank().stock)
}

/// Collects objects and gives them ids.
struct B(Vec<Obj>);
type Box4 = [f64; 4];
impl B {
    fn put(&mut self, name: &str, [x, y, w, h]: Box4, kind: Kind) -> &mut Obj {
        self.0.push(Obj { id: format!("o{}", self.0.len() + 1), name: name.into(), x, y, w, h, rot: 0.0, locked: false, hidden: false, when: None, kind });
        let n = self.0.len() - 1;
        &mut self.0[n]
    }
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, name: &str, b: Box4, text: &str, font: &str, weight: u16, size: f64, align: Align, valign: VAlign, fit: Fit) -> &mut Obj {
        self.put(name, b, Kind::Text { text: text.into(), font: font.into(), weight, italic: false, size, align, valign, leading: if font == DISPLAY { 1.0 } else { 1.18 }, tracking: 0.0, fit, color: INK.into(), caps: false })
    }
    fn caps(&mut self, name: &str, b: Box4, text: &str, size: f64, align: Align, tracking: f64) -> &mut Obj {
        self.put(name, b, Kind::Text { text: text.into(), font: TIGHT.into(), weight: 600, italic: false, size, align, valign: VAlign::Middle, leading: 1.1, tracking, fit: Fit::Line, color: INK.into(), caps: true })
    }
    fn fill(&mut self, name: &str, b: Box4, color: &str, radius: f64) -> &mut Obj {
        self.put(name, b, Kind::Shape { shape: Figure::Rect, fill: Some(color.into()), stroke: None, stroke_w: 0.0, radius, dash: false })
    }
    fn frame(&mut self, name: &str, b: Box4, w: f64, radius: f64) -> &mut Obj {
        self.put(name, b, Kind::Shape { shape: Figure::Rect, fill: None, stroke: Some(INK.into()), stroke_w: w, radius, dash: false })
    }
    fn rule(&mut self, x: f64, y: f64, len: f64, w: f64) -> &mut Obj {
        self.put("Rule", [x, y - w / 2.0, len, w], Kind::Shape { shape: Figure::Line, fill: None, stroke: Some(INK.into()), stroke_w: w, radius: 0.0, dash: false })
    }
    fn symbol(&mut self, name: &str, b: Box4, id: &str, heft: f64) -> &mut Obj {
        self.put(name, b, Kind::Symbol { symbol: id.into(), color: INK.into(), heft })
    }
    fn code(&mut self, name: &str, b: Box4, symbology: Symbology, data: &str, human: Human, human_size: f64) -> &mut Obj {
        self.put(name, b, Kind::Barcode { symbology, data: data.into(), human, human_size, font: BODY.into(), color: "#000000".into(), ecc: Ecc::M, bearer: false })
    }
}
fn paint(o: &mut Obj, c: &str) {
    match &mut o.kind {
        Kind::Text { color, .. } | Kind::Symbol { color, .. } => *color = c.into(),
        Kind::Shape { stroke, .. } => *stroke = Some(c.into()),
        _ => {}
    }
}
fn only_if(o: &mut Obj, field: &str, op: Test, value: &str) {
    o.when = Some(When { all: true, rules: vec![Rule { field: field.into(), op, value: value.into() }] });
}

/// What each food starter leaves to the other label of the pack.
fn food_for(id: &str) -> Option<Food> {
    let apart = |roles: &[Role]| Some(Food { small: true, roles: roles.iter().map(|r| (*r, "elsewhere".to_owned())).collect(), ..Food::default() });
    match id {
        "jar" => apart(&[Role::Ingredients, Role::Maker]),
        "ingredients" => apart(&[Role::Quantity]),
        "allergens" => apart(&[Role::Ingredients, Role::Quantity, Role::Maker]),
        _ => None,
    }
}

pub fn tables() -> Vec<Table> {
    let t = |id, name, cols: &[&str], rows: &[&[&str]]| Table { id, name, columns: cols.iter().map(|c| (*c).into()).collect(), rows: rows.iter().map(|r| r.iter().map(|c| (*c).into()).collect()).collect() };
    // Numbers starting with 2 are kept for use inside one shop, so these never clash with a real product.
    let gtin = |n: u32| {
        let b = format!("2000000{n:05}");
        let c = check_digit(&b);
        format!("{b}{c}")
    };
    let mut food = t(
        "sample-pantry",
        "Sample: Pantry goods",
        &["Name", "Kind", "SKU", "GTIN", "Price", "Was", "Weight", "Per kg", "Ingredients", "Contains", "Storage", "Made", "Labels"],
        &[
            &["Fig & Orange", "Preserve", "FIG-220", "", "6.50", "", "220 g", "29.55", "Figs (52%), sugar, orange juice, orange peel, lemon juice, pectin.", "", "Keep cool once open and eat within 4 weeks.", "2026-12-01", "12"],
            &["Salted Caramel", "Spread", "CAR-200", "", "7.20", "8.90", "200 g", "36.00", "Sugar, whipping cream (milk) 31%, salted butter (milk), glucose syrup, sea salt.", "Milk", "Store at room temperature. Stir before use.", "2026-12-08", "8"],
            &["Smoked Tomato", "Chutney", "TOM-280", "", "5.80", "", "280 g", "20.71", "Tomatoes (61%), onions, cider vinegar (sulphites), sugar, mustard seed, smoked salt.", "Mustard, sulphites", "Keep chilled once open and eat within 6 weeks.", "2026-11-24", "24"],
            &["Roasted Hazelnut", "Butter", "HAZ-190", "", "9.40", "11.00", "190 g", "49.47", "Roasted hazelnuts (99%), sea salt.", "Nuts", "Oil may rise. Stir well.", "2026-12-15", "6"],
            &["Oat & Honey", "Granola", "OAT-450", "", "6.90", "", "450 g", "15.33", "Oats (58%), honey (14%), sunflower seeds, almonds, coconut milk powder, cinnamon.", "Gluten", "Close the bag tightly and keep dry.", "2026-12-18", "18"],
            &["Dark Rye Crisps", "Crackers", "RYE-150", "", "3.95", "", "150 g", "26.33", "Rye flour, wheat flour, rapeseed oil, sesame seeds, barley malt, sea salt.", "Gluten, sesame", "Keep dry.", "2026-12-19", "30"],
        ],
    );
    for (i, r) in food.rows.iter_mut().enumerate() {
        r[3] = gtin(i as u32 + 1);
    }
    let mut wear = t(
        "sample-clothing",
        "Sample: Clothing",
        &["Style", "Colour", "Size", "Price", "GTIN", "Fabric", "Origin"],
        &[
            &["Harbour Overshirt", "Ink", "M", "118", "", "100% organic cotton", "Made in Portugal"],
            &["Harbour Overshirt", "Ink", "L", "118", "", "100% organic cotton", "Made in Portugal"],
            &["Dune Rollneck", "Oat", "S", "142", "", "80% lambswool, 20% recycled nylon", "Made in Scotland"],
            &["Field Trouser", "Olive", "32/32", "129", "", "97% cotton, 3% elastane", "Made in Portugal"],
        ],
    );
    for (i, r) in wear.rows.iter_mut().enumerate() {
        r[4] = gtin(i as u32 + 101);
    }
    let parcels = t(
        "sample-parcels",
        "Sample: Parcels",
        &["Name", "Company", "Street", "City", "Postcode", "Country", "Order", "SSCC", "Weight", "Parcel", "Fragile"],
        &[
            &["Mara Lindqvist", "Lindqvist Keramik", "Bondegatan 48", "Stockholm", "116 33", "SE", "TP-10482", "20000000000004821", "3.4 kg", "1 of 2", "Yes"],
            &["Mara Lindqvist", "Lindqvist Keramik", "Bondegatan 48", "Stockholm", "116 33", "SE", "TP-10482", "20000000000004822", "2.9 kg", "2 of 2", "Yes"],
            &["Tomás Ferreira", "", "Rua das Flores 212, 3.º", "Porto", "4050-265", "PT", "TP-10483", "20000000000004830", "0.8 kg", "1 of 1", "No"],
            &["Aoife Brennan", "The Reading Room", "14 Capel Street", "Dublin", "D01 F8N4", "IE", "TP-10484", "20000000000004847", "6.1 kg", "1 of 1", "No"],
        ],
    );
    let shelves = t(
        "sample-bins",
        "Sample: Shelf places",
        &["Aisle", "Bay", "Level", "Holds"],
        &[&["A", "04", "1", "M6 fixings"], &["A", "04", "2", "M8 fixings"], &["A", "05", "1", "Cable, 2.5 mm²"], &["B", "11", "3", "Spare lamps"]],
    );
    vec![food, wear, parcels, shelves]
}

pub fn all() -> Vec<Starter> {
    use Align::{Center, Left, Right};
    use VAlign::{Bottom, Middle, Top};
    let mut out = vec![];
    let mut add = |id: &'static str, group: &'static str, name: &str, blurb: &'static str, stock: Stock, dpi: u32, mono: bool, paper: &str, table: Option<&str>, b: B| {
        out.push(Starter { id, group, blurb, design: Design { id: String::new(), name: name.into(), stock, dpi, mono, paper: paper.into(), objects: b.0, table: table.map(Into::into), food: food_for(id) } });
    };

    // ---- Jars ----
    let mut b = B(vec![]);
    b.fill("Band", [0.0, 0.0, 90.0, 13.0], "#c4452b", 0.0);
    paint(b.caps("Maker", [6.0, 2.6, 78.0, 5.4], "Your kitchen name", 12.0, Center, 160.0), "#fff6e2");
    paint(b.caps("Place", [6.0, 7.6, 78.0, 3.4], "Small batch, made by hand", 6.5, Center, 120.0), "#fff6e2");
    b.text("Product", [6.0, 15.5, 78.0, 15.5], "{Name}", DISPLAY, 400, 34.0, Center, Middle, Fit::Line);
    b.caps("Kind", [20.0, 31.0, 50.0, 6.0], "{Kind}", 14.0, Center, 260.0);
    b.rule(6.0, 34.0, 17.0, 0.35);
    b.rule(67.0, 34.0, 17.0, 0.35);
    b.text("Weight", [6.0, 41.0, 26.0, 8.0], "{Weight}", TIGHT, 700, 15.0, Left, Middle, Fit::Line);
    b.symbol("Leaf", [40.0, 40.0, 10.0, 10.0], "leaf", 0.75);
    b.text("Best before", [50.0, 41.0, 34.0, 8.0], "Best before\n{Made|add:12m|date:dd MMM yyyy}", BODY, 400, 7.0, Right, Middle, Fit::Shrink);
    add("jar", "Jars and food", "Jar front", "A colour band, a big name and a date a year after it was made.", roll("custom", "Jar label", 90.0, 54.0, OutlineKind::Rect, 3.0, 0.0), 300, false, "#fff6e2", Some("sample-pantry"), b);

    let mut b = B(vec![]);
    b.text("Product", [4.0, 3.2, 72.0, 6.5], "{Name} {Kind|lower}", TIGHT, 700, 15.0, Left, Middle, Fit::Line);
    b.rule(4.0, 10.4, 72.0, 0.5);
    b.text("Ingredients", [4.0, 11.6, 72.0, 13.4], "Ingredients: {Ingredients|allergens}", BODY, 400, 7.6, Left, Top, Fit::Shrink);
    let o = b.text("Allergy note", [4.0, 25.2, 72.0, 3.4], "Allergens are shown in **bold**.", BODY, 400, 6.9, Left, Middle, Fit::Line);
    only_if(o, "Contains", Test::Filled, "");
    b.rule(4.0, 29.4, 72.0, 0.25);
    b.text("Storage", [4.0, 30.4, 32.4, 8.8], "{Storage}", BODY, 400, 6.9, Left, Top, Fit::Shrink);
    b.text("Maker address", [4.0, 40.0, 32.4, 6.0], "Your Kitchen, 4 Mill Road,\nBristol BS1 6XT", BODY, 400, 6.9, Left, Top, Fit::Shrink);
    b.text("Batch", [4.0, 46.8, 34.0, 6.2], "Batch {#counter:Batch}\nBest before {Made|add:9m|date:dd.MM.yyyy}", BODY, 600, 6.9, Left, Bottom, Fit::Wrap);
    b.code("Shop code", [38.6, 31.4, 38.6, 21.0], Symbology::Ean13, "{GTIN}", Human::Below, 7.5);
    add("ingredients", "Jars and food", "Ingredients and allergens", "Allergens in the list turn bold by themselves. Batch counts up.", roll("custom", "Back label", 80.0, 56.0, OutlineKind::Rect, 2.0, 0.0), 300, true, "#ffffff", Some("sample-pantry"), b);

    let mut b = B(vec![]);
    b.fill("Header", [0.0, 0.0, 62.0, 11.0], INK, 0.0);
    paint(b.text("Product", [3.0, 1.0, 56.0, 9.0], "{Name}", TIGHT, 700, 18.0, Left, Middle, Fit::Line), "#ffffff");
    for (i, (word, sym, label)) in [("gluten", "l-wheat", "Gluten"), ("milk", "l-milk", "Milk"), ("egg", "l-egg", "Egg"), ("nut", "l-nut", "Nuts"), ("mustard", "l-sprout", "Mustard"), ("sulphite", "l-wine", "Sulphites")].iter().enumerate() {
        let x = 3.0 + 9.4 * i as f64;
        only_if(b.symbol(label, [x + 0.9, 12.6, 7.2, 7.2], sym, 0.85), "Contains", Test::Contains, word);
        only_if(b.text(label, [x - 0.4, 19.8, 9.8, 3.0], label, TIGHT, 600, 6.4, Center, Middle, Fit::Line), "Contains", Test::Contains, word);
    }
    only_if(b.text("Clear", [3.0, 13.0, 56.0, 9.0], "None of the 14 listed allergens", TIGHT, 600, 11.0, Left, Middle, Fit::Line), "Contains", Test::Empty, "");
    b.rule(3.0, 24.2, 56.0, 0.3);
    b.text("Contains", [3.0, 25.0, 56.0, 6.0], "Contains: {Contains|default:none listed}", BODY, 600, 8.0, Left, Middle, Fit::Shrink);
    b.text("Made", [3.0, 31.6, 27.0, 6.0], "Made {#date|date:EEE dd MMM}", BODY, 400, 8.0, Left, Middle, Fit::Line);
    b.text("Use by", [30.0, 31.6, 29.0, 6.0], "Use by **{#date|add:3d|date:dd MMM}**", BODY, 400, 8.0, Right, Middle, Fit::Line);
    add("allergens", "Jars and food", "Allergen and date label", "Pictures appear only for the allergens a product contains.", shelf_sized("brother-dk-22205", 62.0, 39.0), 300, true, "#ffffff", Some("sample-pantry"), b);

    let mut b = B(vec![]);
    b.put("Ring", [2.0, 2.0, 46.0, 46.0], Kind::Shape { shape: Figure::Ellipse, fill: None, stroke: Some(INK.into()), stroke_w: 0.5, radius: 0.0, dash: false });
    b.put("Inner ring", [3.4, 3.4, 43.2, 43.2], Kind::Shape { shape: Figure::Ellipse, fill: None, stroke: Some(INK.into()), stroke_w: 0.2, radius: 0.0, dash: false });
    b.symbol("Flame", [20.0, 6.5, 10.0, 10.0], "flame", 0.6);
    b.text("Scent", [7.0, 17.5, 36.0, 9.0], "Cedar & Smoke", DISPLAY, 400, 20.0, Center, Middle, Fit::Line);
    b.caps("Kind", [9.0, 27.0, 32.0, 4.0], "Soy wax candle", 8.0, Center, 160.0);
    b.rule(20.0, 32.6, 10.0, 0.3);
    b.text("Details", [12.0, 34.0, 26.0, 8.0], "180 g · 40 hours\nCandle no. {#counter:Candle}", BODY, 400, 6.4, Center, Top, Fit::Shrink);
    add("candle", "Jars and food", "Round candle label", "A die-cut circle with a running number.", roll("custom", "Round label", 50.0, 50.0, OutlineKind::Oval, 0.0, 0.0), 300, false, "#e9d9bd", None, b);

    // ---- Prices ----
    let mut b = B(vec![]);
    b.fill("Side", [0.0, 0.0, 4.0, 40.0], "#ffd100", 0.0);
    b.text("Product", [7.0, 3.0, 62.0, 9.0], "{Name}", TIGHT, 700, 22.0, Left, Middle, Fit::Line);
    b.text("Kind", [7.0, 11.8, 62.0, 5.0], "{Kind}, {Weight}", BODY, 400, 9.5, Left, Middle, Fit::Line);
    b.code("Shop code", [5.6, 19.6, 38.5, 17.4], Symbology::Ean13, "{GTIN}", Human::Below, 7.5);
    b.text("Price", [46.0, 17.0, 51.0, 17.0], "{Price|price:€0.00}", TIGHT, 800, 48.0, Right, Middle, Fit::Line);
    b.text("Unit price", [46.0, 33.4, 51.0, 4.2], "{Per kg|price:€0.00} per kg", BODY, 400, 8.0, Right, Middle, Fit::Line);
    let o = b.fill("Offer", [72.0, 3.0, 25.0, 8.0], INK, 0.8);
    only_if(o, "Was", Test::Filled, "");
    let o = b.caps("Offer text", [73.0, 3.8, 23.0, 6.4], "Was {Was|price:€0.00}", 12.0, Center, 20.0);
    paint(o, "#ffd100");
    only_if(o, "Was", Test::Filled, "");
    add("shelf-price", "Prices", "Shelf price", "The old price shows up only when there is one.", roll("custom", "Shelf strip", 100.0, 40.0, OutlineKind::Rect, 1.0, 0.0), 300, false, "#ffffff", Some("sample-pantry"), b);

    let mut b = B(vec![]);
    b.text("Product", [2.0, 1.6, 53.0, 6.0], "{Name}", TIGHT, 700, 13.0, Center, Middle, Fit::Line);
    b.code("Shop code", [2.2, 8.4, 31.0, 21.0], Symbology::Code128, "{SKU}", Human::Below, 7.0);
    b.text("Price", [34.0, 9.0, 21.5, 13.0], "{Price|price:€0.00}", TIGHT, 800, 27.0, Center, Middle, Fit::Line);
    b.text("Weight", [34.0, 22.0, 21.5, 6.0], "{Weight}", BODY, 400, 9.0, Center, Middle, Fit::Line);
    add("small-price", "Prices", "Small price sticker", "For DYMO 11354 and other small rolls.", shelf("dymo-11354"), 300, true, "#ffffff", Some("sample-pantry"), b);

    // ---- Shipping ----
    let mut b = B(vec![]);
    let (l, w) = (5.0, 91.6);
    b.caps("From heading", [l, 4.0, 20.0, 4.0], "From", 8.0, Left, 60.0);
    b.text("From", [l, 8.0, 55.0, 13.0], "Your Shop\nUnit 7, Old Mill Lane\nBristol BS1 6XT, United Kingdom", BODY, 400, 8.5, Left, Top, Fit::Shrink);
    b.fill("Parcel box", [64.0, 4.0, 32.6, 17.0], INK, 0.0);
    paint(b.text("Parcel", [65.0, 5.2, 30.6, 9.0], "{Parcel}", TIGHT, 800, 26.0, Center, Middle, Fit::Line), "#ffffff");
    paint(b.text("Weight", [65.0, 14.4, 30.6, 5.4], "{Weight}", BODY, 600, 11.0, Center, Middle, Fit::Line), "#ffffff");
    b.rule(l, 23.5, w, 0.8);
    b.caps("To heading", [l, 25.6, 20.0, 5.0], "To", 11.0, Left, 60.0);
    b.text("To", [l, 31.0, 78.0, 34.0], "**{Name}**\n{Company}\n{Street}\n{Postcode} {City}\n{Country}", BODY, 600, 16.0, Left, Top, Fit::Shrink);
    b.rule(l, 68.0, w, 0.8);
    b.caps("Order heading", [l, 70.4, 30.0, 4.0], "Order", 8.0, Left, 60.0);
    b.text("Order", [l, 74.6, 44.0, 9.0], "{Order}", TIGHT, 700, 22.0, Left, Middle, Fit::Line);
    for (i, (s, n)) in [("l-wine", "Fragile"), ("arrow-big-up-lines", "This way up"), ("umbrella", "Keep dry")].iter().enumerate() {
        only_if(b.symbol(n, [l + 15.0 * i as f64, 85.0, 12.0, 12.0], s, 1.0), "Fragile", Test::Is, "yes");
    }
    b.code("Order link", [72.6, 71.0, 24.0, 24.0], Symbology::Qr, "https://example.com/track/{Order}", Human::None, 7.0);
    b.rule(l, 100.5, w, 0.8);
    b.code("Parcel number", [l + 1.6, 105.0, 88.4, 40.0], Symbology::Gs1128, "(00){SSCC}", Human::Below, 11.0);
    add("shipping", "Shipping", "Parcel label", "4 × 6 in, with a GS1 parcel number and signs for fragile goods.", shelf("zebra-4-6"), 203, true, "#ffffff", Some("sample-parcels"), b);

    let mut b = B(vec![]);
    b.text("Address", [6.0, 4.0, 52.0, 30.0], "**{Name}**\n{Street}\n{Postcode} {City}\n{Country}", BODY, 400, 12.0, Left, Middle, Fit::Shrink);
    add("address", "Shipping", "Address sheet", "21 addresses on an A4 sheet, Avery L7160.", shelf("avery-l7160"), 600, false, "#ffffff", Some("sample-parcels"), b);

    // ---- Assets and warehouse ----
    let mut b = B(vec![]);
    b.fill("Header", [0.0, 0.0, 50.8, 6.2], INK, 0.0);
    paint(b.caps("Owner", [2.0, 0.8, 46.8, 4.6], "Property of Your Company", 9.0, Center, 60.0), "#ffffff");
    b.code("Tag code", [2.6, 8.2, 15.0, 15.0], Symbology::Datamatrix, "ASSET-{#counter:Asset}", Human::None, 6.0);
    b.caps("Heading", [20.0, 7.6, 28.0, 3.4], "Asset number", 6.6, Left, 60.0);
    b.text("Number", [20.0, 10.6, 28.8, 8.6], "{#counter:Asset}", TIGHT, 800, 26.0, Left, Middle, Fit::Line);
    b.text("Help", [20.0, 19.4, 28.8, 4.0], "Found it? Call 0117 496 0000", BODY, 400, 5.6, Left, Middle, Fit::Line);
    add("asset", "Assets and warehouse", "Asset tag", "Numbers count up by themselves, with a Data Matrix that survives scratches.", shelf("zebra-2-1"), 300, true, "#ffffff", None, b);

    let mut b = B(vec![]);
    b.fill("Aisle box", [0.0, 0.0, 34.0, 50.8], "#ffd100", 0.0);
    b.text("Aisle", [2.0, 1.0, 30.0, 34.0], "{Aisle}", "Allerta Stencil", 400, 100.0, Center, Middle, Fit::Line);
    b.caps("Aisle heading", [2.0, 38.0, 30.0, 8.0], "Aisle", 16.0, Center, 160.0);
    b.text("Place", [38.0, 3.0, 60.0, 20.0], "{Bay}-{Level}", "Allerta Stencil", 400, 58.0, Left, Middle, Fit::Line);
    b.text("Holds", [38.0, 22.0, 60.0, 7.0], "{Holds}", TIGHT, 600, 15.0, Left, Middle, Fit::Line);
    b.code("Place code", [38.0, 31.0, 58.0, 17.0], Symbology::Code128, "{Aisle}-{Bay}-{Level}", Human::Below, 8.0);
    add("bin", "Assets and warehouse", "Shelf place", "Read from across the aisle, scanned up close.", shelf("zebra-4-2"), 203, false, "#ffffff", Some("sample-bins"), b);

    // ---- Clothing ----
    let mut b = B(vec![]);
    b.caps("Brand", [4.0, 13.0, 37.0, 7.0], "Your label", 15.0, Center, 200.0);
    b.rule(17.5, 22.5, 10.0, 0.4);
    b.text("Style", [4.0, 25.0, 37.0, 11.0], "{Style}", DISPLAY, 400, 14.0, Center, Middle, Fit::Shrink);
    b.text("Colour", [4.0, 36.0, 37.0, 5.0], "{Colour}", BODY, 400, 9.0, Center, Middle, Fit::Line);
    b.frame("Size box", [15.5, 43.0, 14.0, 8.0], 0.4, 0.0);
    b.text("Size", [16.2, 43.4, 12.6, 7.2], "{Size}", TIGHT, 700, 15.0, Center, Middle, Fit::Line);
    b.code("Shop code", [3.2, 54.0, 38.6, 16.0], Symbology::Ean13, "{GTIN}", Human::Below, 7.5);
    b.text("Price", [4.0, 72.0, 37.0, 9.0], "{Price|price:€0}", TIGHT, 700, 22.0, Center, Middle, Fit::Line);
    add("swing-tag", "Clothing", "Swing tag", "Clipped corners and a hole for the string.", roll("custom", "Swing tag", 45.0, 84.0, OutlineKind::Tag, 7.0, 4.0), 300, false, "#f3ead8", Some("sample-clothing"), b);

    let mut b = B(vec![]);
    b.caps("Brand", [3.0, 3.0, 29.0, 6.0], "Your label", 13.0, Center, 160.0);
    b.text("Size", [3.0, 9.6, 29.0, 9.0], "{Size}", TIGHT, 800, 24.0, Center, Middle, Fit::Line);
    b.rule(3.0, 20.0, 29.0, 0.3);
    b.text("Fabric", [3.0, 21.0, 29.0, 9.0], "{Fabric}", BODY, 600, 8.0, Center, Middle, Fit::Shrink);
    for (i, (s, n)) in [("wash-temperature-1", "Wash at 30"), ("bleach-off", "Do not bleach"), ("wash-tumble-off", "Do not tumble dry"), ("ironing-1", "Cool iron")].iter().enumerate() {
        b.symbol(n, [2.7 + 7.6 * i as f64, 32.0, 6.8, 6.8], s, 0.8);
    }
    b.text("Care", [3.0, 40.0, 29.0, 9.0], "Wash dark colours separately. Reshape while damp.", BODY, 400, 6.2, Center, Middle, Fit::Shrink);
    b.text("Origin", [3.0, 49.6, 29.0, 4.0], "{Origin}", BODY, 400, 6.6, Center, Middle, Fit::Line);
    add("care", "Clothing", "Care label", "Size, fabric and washing signs for a sewn-in ribbon.", roll("custom", "Care ribbon", 35.0, 56.0, OutlineKind::Rect, 0.0, 0.0), 300, true, "#ffffff", Some("sample-clothing"), b);
    out
}

fn shelf_sized(id: &str, w: f64, h: f64) -> Stock {
    Stock { w, h, ..shelf(id) }
}

/// Counters the starters use, with sensible first numbers.
pub fn counters() -> Vec<super::job::Counter> {
    let c = |name: &str, next, width, per_label| super::job::Counter { name: name.into(), next, step: 1, width, per_label };
    vec![c("Batch", 412, 4, false), c("Candle", 27, 3, true), c("Asset", 10_041, 6, true)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{check, job, scene, text::Fonts};
    /// The first thing a buyer sees must be free of warnings, and every code must scan.
    #[test]
    fn starters_are_flawless_with_every_sample_record() {
        let f = Fonts::default();
        let tables = tables();
        let (mut seen, mut wrong) = (0, vec![]);
        for s in all() {
            let d = &s.design;
            super::super::stock::check(&d.stock).unwrap();
            let rows: Vec<Record> = d.table.as_ref().map(|t| tables.iter().find(|x| x.id == t).unwrap()).map(|t| t.rows.iter().map(|r| t.columns.iter().cloned().zip(r.iter().cloned()).collect()).collect()).unwrap_or_default();
            let p = job::plan(d, &rows, &job::Copies::Same { n: 1 }, &counters(), jiff::civil::datetime(2026, 12, 24, 9, 0, 0, 0)).unwrap();
            let empty = Record::new();
            for u in &p.units {
                let sc = scene::build(d, rows.get(u.row).unwrap_or(&empty), &p.ctx(u), scene::Device::dpi(d.dpi, d.mono), &f, &|_| None);
                wrong.extend(sc.issues.iter().map(|i| format!("{} record {}: {:?} {}", s.id, u.row + 1, i.object, i.message)));
                for r in check::scan(&sc).unwrap() {
                    if !r.ok {
                        wrong.push(format!("{} record {}: {r:?}", s.id, u.row + 1));
                    }
                    seen += 1;
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert!(seen > 25);
    }
    /// What we hand out as an example must not be a barcode we would warn about.
    #[test]
    fn starters_survive_light_damage() {
        let f = Fonts::default();
        let tables = tables();
        let mut weak = vec![];
        for s in all() {
            let d = &s.design;
            let row: Record = d.table.as_ref().map(|t| tables.iter().find(|x| x.id == t).unwrap()).map(|t| t.columns.iter().cloned().zip(t.rows[0].iter().cloned()).collect()).unwrap_or_default();
            let sc = scene::build(d, &row, &super::super::model::Ctx::default(), scene::Device::dpi(d.dpi, d.mono), &f, &|_| None);
            for c in crate::core::stress::test(&sc).unwrap() {
                let line = format!("{}: {} {} {:?} {}/{} module {:.2} {:?}", s.id, c.kind, c.reads, c.grade, c.passed, c.total, c.module, c.trials.iter().map(|t| (t.harm, t.survived)).collect::<Vec<_>>());
                println!("{line}");
                if c.grade == crate::core::stress::Grade::Weak {
                    weak.push(line);
                }
            }
        }
        assert!(weak.is_empty(), "{}", weak.join("\n"));
    }
}
