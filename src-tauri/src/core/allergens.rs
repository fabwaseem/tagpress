// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The words that name an allergen in an ingredients list, in English, German and French.
//! A list of words can miss something. It never proves that a food is free of an allergen.
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Allergen {
    Gluten,
    Crustaceans,
    Eggs,
    Fish,
    Peanuts,
    Soy,
    Milk,
    Nuts,
    Celery,
    Mustard,
    Sesame,
    Sulphites,
    Lupin,
    Molluscs,
}
/// How well the word tells a shopper which allergen it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    /// It is the name itself: "milk", "wheat".
    Name,
    /// Everybody knows: "butter", "cheese".
    Clear,
    /// It needs the name next to it: "whey", "tahini".
    Hidden,
}
use Allergen::*;
use How::*;

impl Allergen {
    pub fn name(self) -> &'static str {
        match self {
            Gluten => "cereals containing gluten",
            Crustaceans => "crustaceans",
            Eggs => "eggs",
            Fish => "fish",
            Peanuts => "peanuts",
            Soy => "soya",
            Milk => "milk",
            Nuts => "nuts",
            Celery => "celery",
            Mustard => "mustard",
            Sesame => "sesame",
            Sulphites => "sulphites",
            Lupin => "lupin",
            Molluscs => "molluscs",
        }
    }
    /// One of the nine that United States law names. Of the gluten cereals only wheat counts there.
    pub fn us(self) -> bool {
        matches!(self, Gluten | Crustaceans | Eggs | Fish | Peanuts | Soy | Milk | Nuts | Sesame)
    }
}

#[rustfmt::skip]
const WORDS: &[(Allergen, How, &[&str])] = &[
    (Gluten, Name, &["wheat", "rye", "barley", "oat", "oats", "spelt", "kamut", "khorasan", "gluten", "weizen", "roggen", "gerste", "hafer", "dinkel", "blé", "seigle", "orge", "avoine", "épeautre"]),
    (Gluten, Hidden, &["semolina", "couscous", "bulgur", "seitan", "durum", "farro", "freekeh", "malt", "grieß", "semoule"]),
    (Crustaceans, Name, &["crustacean", "crustaceans", "krebstiere", "crustacés"]),
    (Crustaceans, Clear, &["crab", "lobster", "prawn", "prawns", "shrimp", "shrimps", "crayfish", "langoustine", "langoustines", "scampi", "krill", "garnelen", "crevette", "crevettes"]),
    (Eggs, Name, &["egg", "eggs", "ei", "eier", "eigelb", "eiweiß", "vollei", "œuf", "œufs", "oeuf", "oeufs"]),
    (Eggs, Hidden, &["albumen", "albumin", "mayonnaise", "meringue", "aioli", "lysozyme"]),
    (Fish, Name, &["fish", "fisch", "poisson"]),
    (Fish, Clear, &["cod", "salmon", "tuna", "anchovy", "anchovies", "haddock", "mackerel", "sardine", "sardines", "trout", "hake", "lachs", "thunfisch", "saumon", "thon", "anchois"]),
    (Fish, Hidden, &["worcestershire", "worcester", "isinglass"]),
    (Peanuts, Name, &["peanut", "peanuts", "groundnut", "groundnuts", "erdnuss", "erdnüsse", "arachide", "arachides", "cacahuète", "cacahuètes"]),
    (Soy, Name, &["soy", "soya", "soybean", "soybeans", "soja"]),
    (Soy, Hidden, &["tofu", "tempeh", "miso", "edamame", "tamari"]),
    (Milk, Name, &["milk", "buttermilk", "milch", "vollmilch", "magermilch", "buttermilch", "milchpulver", "vollmilchpulver", "magermilchpulver", "lait"]),
    (Milk, Clear, &["butter", "cream", "cheese", "yoghurt", "yogurt", "mozzarella", "cheddar", "parmesan", "mascarpone", "ricotta", "feta", "sahne", "rahm", "käse", "joghurt", "beurre", "crème", "fromage", "yaourt"]),
    (Milk, Hidden, &["whey", "casein", "caseinate", "lactose", "ghee", "custard", "molke", "molkenpulver", "molkenerzeugnis", "laktose", "lactosérum", "caséine"]),
    (Nuts, Name, &["almond", "almonds", "hazelnut", "hazelnuts", "walnut", "walnuts", "cashew", "cashews", "pecan", "pecans", "pistachio", "pistachios", "macadamia", "macadamias",
        "mandel", "mandeln", "haselnuss", "haselnüsse", "walnuss", "walnüsse", "pistazien", "cashewkerne", "amande", "amandes", "noisette", "noisettes", "pistaches", "noix"]),
    (Nuts, Hidden, &["nut", "nuts", "praline", "marzipan", "frangipane", "gianduja", "nougat", "nüsse"]),
    (Celery, Name, &["celery", "celeriac", "sellerie", "céleri"]),
    (Mustard, Name, &["mustard", "senf", "moutarde"]),
    (Sesame, Name, &["sesame", "sesam", "sésame"]),
    (Sesame, Hidden, &["tahini", "halva", "hummus", "houmous"]),
    (Sulphites, Name, &["sulphite", "sulphites", "sulfite", "sulfites", "sulphur", "metabisulphite", "metabisulfite", "sulfit", "sulfite", "schwefeldioxid", "e220", "e221", "e222", "e223", "e224", "e226", "e227", "e228"]),
    (Lupin, Name, &["lupin", "lupine", "lupins", "lupinen"]),
    (Molluscs, Name, &["mollusc", "molluscs", "mollusk", "mollusks", "weichtiere", "mollusques"]),
    (Molluscs, Clear, &["mussel", "mussels", "oyster", "oysters", "squid", "clam", "clams", "scallop", "scallops", "octopus", "calamari", "cuttlefish", "muscheln", "moules", "huîtres"]),
];
/// German joins words: "Weizenmehl", "Haselnusskerne".
#[rustfmt::skip]
const STARTS: &[(Allergen, &str)] = &[
    (Gluten, "weizen"), (Gluten, "roggen"), (Gluten, "gersten"), (Gluten, "hafer"), (Gluten, "dinkel"), (Soy, "soja"), (Sesame, "sesam"), (Mustard, "senf"), (Celery, "sellerie"),
    (Nuts, "haselnuss"), (Nuts, "walnuss"), (Nuts, "mandel"), (Peanuts, "erdnuss"), (Milk, "milch"), (Milk, "vollmilch"), (Milk, "magermilch"), (Lupin, "lupinen"),
];
/// "Coconut milk" and "cocoa butter" name no milk.
const PLANTS: &[&str] = &["coconut", "cocoa", "cacao", "peanut", "oat", "almond", "cashew", "hazelnut", "soy", "soya", "rice", "shea", "nut", "hemp", "mango", "pea", "vegan"];
const DAIRY: &[&str] = &["milk", "butter", "cream", "cheese", "yoghurt", "yogurt"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub what: Allergen,
    pub how: How,
    pub word: String,
    /// Bytes in the text.
    pub at: (usize, usize),
    /// Which gluten cereal does not matter in the EU, but it does in the United States.
    pub wheat: bool,
}

/// Every word that names an allergen. Bold marks are allowed in the text.
pub fn find(text: &str) -> Vec<Hit> {
    let mut words: Vec<(usize, usize, String)> = vec![];
    let mut from = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_alphanumeric(), from) {
            (true, None) => from = Some(i),
            (false, Some(f)) => {
                words.push((f, i, text[f..i].to_lowercase()));
                from = None;
            }
            _ => {}
        }
    }
    // Only spaces, hyphens and bold marks between two words.
    let near = |a: usize, b: usize| words.get(b).is_some_and(|w| text[words[a].1..w.0].chars().all(|c| matches!(c, ' ' | '-' | '\u{a0}' | '\n' | '*')));
    let mut out = vec![];
    for i in 0..words.len() {
        let (f, t, w) = &words[i];
        let Some((what, how)) = WORDS.iter().find_map(|(a, h, l)| l.contains(&w.as_str()).then_some((*a, *h))).or_else(|| STARTS.iter().find(|(_, s)| w.starts_with(s) && !w.starts_with("milchsäure") && !w.starts_with("mandelin")).map(|(a, _)| (*a, Name))) else { continue };
        let before = (i > 0 && near(i - 1, i)).then(|| words[i - 1].2.as_str());
        let after = near(i, i + 1).then(|| words[i + 1].2.as_str());
        if DAIRY.contains(&w.as_str()) && before.is_some_and(|b| PLANTS.contains(&b)) {
            continue;
        }
        // "Gluten-free", "butter beans", "cream of tartar", "malt vinegar" stays: it is made from barley.
        if matches!(after, Some("free" | "frei")) || (w == "butter" && matches!(after, Some("bean" | "beans" | "nut"))) || (w == "cream" && after == Some("of") && words.get(i + 2).is_some_and(|x| x.2 == "tartar")) {
            continue;
        }
        // "Pine nuts" and "tiger nuts" are not among the nuts that the law lists.
        if matches!(w.as_str(), "nut" | "nuts") && matches!(before, Some("pine" | "tiger" | "kola")) {
            continue;
        }
        let brazil = w.starts_with("nut") && matches!(before, Some("brazil" | "queensland" | "macadamia" | "pecan"));
        out.push(Hit { what, how: if brazil { Name } else { how }, word: text[*f..*t].to_owned(), at: (*f, *t), wheat: matches!(w.as_str(), "wheat" | "spelt" | "kamut" | "khorasan" | "durum" | "semolina" | "couscous" | "bulgur" | "seitan" | "farro" | "freekeh" | "weizen" | "dinkel" | "blé") || w.starts_with("weizen") || w.starts_with("dinkel") });
    }
    out
}

/// Words that may hide an allergen, with the question they leave open.
pub fn vague(text: &str) -> Vec<(&'static str, &'static str)> {
    let low = text.to_lowercase().replace("**", "");
    let near = |w: &str, ok: &[&str]| {
        low.match_indices(w).any(|(i, _)| {
            let whole = low[..i].chars().next_back().is_none_or(|c| !c.is_alphabetic());
            // The answer usually stands right before the word or in brackets after it.
            let mut f = i.saturating_sub(24);
            while !low.is_char_boundary(f) {
                f -= 1;
            }
            let mut t = (i + w.len() + 24).min(low.len());
            while !low.is_char_boundary(t) {
                t += 1;
            }
            let left = low[f..i].rsplit([',', ';', '(']).next().unwrap_or("");
            let right = low[i + w.len()..t].split([',', ';']).next().unwrap_or("");
            whole && !ok.iter().any(|o| left.contains(o) || right.contains(o))
        })
    };
    let flour = ["wheat", "rye", "barley", "oat", "spelt", "rice", "corn", "maize", "almond", "coconut", "chickpea", "gram", "tapioca", "potato", "buckwheat", "lupin", "soy", "teff", "sorghum", "gluten", "nut", "millet"];
    let mut out = vec![];
    if near("flour", &flour) {
        out.push(("flour", "Which grain is it made from?"));
    }
    if near("lecithin", &["soy", "sunflower", "rapeseed", "egg", "e322"]) {
        out.push(("lecithin", "Is it from soya, egg or sunflower?"));
    }
    if near("vegetable protein", &["soy", "pea", "wheat", "potato", "rice", "maize", "corn"]) {
        out.push(("vegetable protein", "Is it from soya, wheat or peas?"));
    }
    out
}

/// The text with its allergens in bold. Text that is bold already is left alone.
pub fn bold(v: &str) -> String {
    if v.contains("**") {
        return v.to_owned();
    }
    let mut out = String::new();
    let mut at = 0;
    for h in find(v) {
        out.push_str(&v[at..h.at.0]);
        out.push_str(&format!("**{}**", &v[h.at.0..h.at.1]));
        at = h.at.1;
    }
    out + &v[at..]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn set(t: &str) -> Vec<Allergen> {
        let mut v: Vec<_> = find(t).into_iter().map(|h| h.what).collect();
        v.sort();
        v.dedup();
        v
    }
    #[test]
    fn finds_the_allergens_and_not_their_lookalikes() {
        assert_eq!(set("Sugar, coconut milk, cocoa butter, buckwheat, nutmeg, butter beans, cream of tartar, butternut squash, pine nuts, gluten-free starch, milk free chocolate"), []);
        assert_eq!(set("Flour (wheat), whey powder, tahini, tofu"), [Gluten, Soy, Milk, Sesame]);
        assert_eq!(set("peanut butter"), [Peanuts]);
        assert_eq!(set("almond milk"), [Nuts]);
        assert_eq!(set("WEIZENMEHL, Vollmilchpulver, Haselnüsse"), [Gluten, Milk, Nuts]);
        assert_eq!(set("Preservative: E223, œufs"), [Eggs, Sulphites]);
        assert_eq!(find("Brazil nuts")[0].how, Name);
        assert_eq!(find("mixed nuts")[0].how, Hidden);
    }
    #[test]
    fn asks_about_vague_words() {
        assert_eq!(vague("Flour, sugar").len(), 1);
        assert!(vague("**Wheat** flour, rice flour, flour (wheat), sunflower lecithin").is_empty());
        assert_eq!(vague("Wheat flour, emulsifier: lecithin")[0].0, "lecithin");
        assert!(vague("cauliflour").is_empty());
    }
    #[test]
    fn bolds_once() {
        assert_eq!(bold("Oats, honey, whole milk"), "**Oats**, honey, whole **milk**");
        assert_eq!(bold("**Oats**, milk"), "**Oats**, milk");
    }
}
