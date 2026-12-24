// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! What a label is made of. Lengths are millimetres, type sizes are points.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Record = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Design {
    pub id: String,
    pub name: String,
    pub stock: Stock,
    /// The printer sharpness the design is drawn for. Printing uses the real one.
    pub dpi: u32,
    /// Black only, as on a thermal printer.
    pub mono: bool,
    /// Colour of the blank label. Shown on screen, never printed.
    #[serde(default = "white")]
    pub paper: String,
    pub objects: Vec<Obj>,
    /// Where records come from.
    #[serde(default)]
    pub table: Option<String>,
    /// What the label must say, when it goes on food.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub food: Option<super::food::Food>,
}
fn white() -> String {
    "#ffffff".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stock {
    pub id: String,
    pub vendor: String,
    pub code: String,
    pub name: String,
    pub w: f64,
    pub h: f64,
    pub shape: Outline,
    pub media: Media,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutlineKind {
    Rect,
    Oval,
    Tag,
    Arch,
    Hexagon,
    Scallop,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outline {
    pub kind: OutlineKind,
    /// Corner radius.
    #[serde(default)]
    pub r: f64,
    /// Diameter of a punched hole near the top edge. Zero for none.
    #[serde(default)]
    pub hole: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mark {
    Gap,
    Black,
    Continuous,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "type")]
pub enum Media {
    Sheet { page_w: f64, page_h: f64, left: f64, top: f64, pitch_x: f64, pitch_y: f64, cols: u32, rows: u32, #[serde(default)] cut: bool },
    Roll { gap: f64, across: u32, across_gap: f64, mark: Mark },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Obj {
    pub id: String,
    #[serde(default)]
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Degrees clockwise about the middle.
    #[serde(default)]
    pub rot: f64,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub when: Option<When>,
    #[serde(flatten)]
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct When {
    /// Every rule must hold, or any one of them.
    pub all: bool,
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub field: String,
    pub op: Test,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Test {
    Is,
    Not,
    Contains,
    Above,
    Below,
    Empty,
    Filled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Left,
    Center,
    Right,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VAlign {
    Top,
    Middle,
    Bottom,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Fit {
    /// Break lines at the box edge.
    Wrap,
    /// Break lines, then get smaller until everything is inside.
    Shrink,
    /// One line, made smaller if it is too long.
    Line,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Figure {
    Rect,
    Ellipse,
    Line,
    Triangle,
    Hexagon,
    Star,
    Burst,
    Arrow,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PicFit {
    Contain,
    Cover,
    Stretch,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    /// Fine dots, for photos.
    Dots,
    /// Hard black and white, for logos.
    Solid,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Symbology {
    Code128,
    Gs1128,
    Ean13,
    Ean8,
    Upca,
    Upce,
    Itf,
    Itf14,
    Code39,
    Qr,
    Datamatrix,
    Gs1datamatrix,
}
impl Symbology {
    pub const ALL: [Symbology; 12] = [
        Symbology::Code128,
        Symbology::Gs1128,
        Symbology::Ean13,
        Symbology::Ean8,
        Symbology::Upca,
        Symbology::Upce,
        Symbology::Itf,
        Symbology::Itf14,
        Symbology::Code39,
        Symbology::Qr,
        Symbology::Datamatrix,
        Symbology::Gs1datamatrix,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Symbology::Code128 => "Code 128",
            Symbology::Gs1128 => "GS1-128",
            Symbology::Ean13 => "EAN-13",
            Symbology::Ean8 => "EAN-8",
            Symbology::Upca => "UPC-A",
            Symbology::Upce => "UPC-E",
            Symbology::Itf => "ITF",
            Symbology::Itf14 => "ITF-14",
            Symbology::Code39 => "Code 39",
            Symbology::Qr => "QR code",
            Symbology::Datamatrix => "Data Matrix",
            Symbology::Gs1datamatrix => "GS1 Data Matrix",
        }
    }
    pub fn square(self) -> bool {
        matches!(self, Symbology::Qr | Symbology::Datamatrix | Symbology::Gs1datamatrix)
    }
    /// Shop codes carry their quiet zone and outer digits inside the box.
    pub fn retail(self) -> bool {
        matches!(self, Symbology::Ean13 | Symbology::Ean8 | Symbology::Upca | Symbology::Upce)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Human {
    None,
    Below,
    Above,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ecc {
    L,
    M,
    Q,
    H,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "type")]
pub enum Kind {
    Text {
        text: String,
        font: String,
        weight: u16,
        #[serde(default)]
        italic: bool,
        size: f64,
        align: Align,
        valign: VAlign,
        leading: f64,
        /// Thousandths of the type size.
        #[serde(default)]
        tracking: f64,
        fit: Fit,
        color: String,
        #[serde(default)]
        caps: bool,
    },
    Shape {
        shape: Figure,
        fill: Option<String>,
        stroke: Option<String>,
        stroke_w: f64,
        #[serde(default)]
        radius: f64,
        #[serde(default)]
        dash: bool,
    },
    Image {
        asset: String,
        fit: PicFit,
        tone: Tone,
        /// Solid tone: anything darker than this prints. 0 to 255.
        threshold: u8,
    },
    Symbol {
        symbol: String,
        color: String,
        /// Stroke weight, 1 is as drawn.
        #[serde(default = "one")]
        heft: f64,
    },
    Barcode {
        symbology: Symbology,
        data: String,
        human: Human,
        human_size: f64,
        font: String,
        color: String,
        ecc: Ecc,
        /// Solid bars above and below, for cartons.
        #[serde(default)]
        bearer: bool,
    },
}
fn one() -> f64 {
    1.0
}

/// Everything that changes from label to label apart from the record itself.
#[derive(Debug, Clone, Default)]
pub struct Ctx {
    pub now: jiff::civil::DateTime,
    /// One-based position in the job.
    pub record: u64,
    pub records: u64,
    pub copy: u64,
    pub copies: u64,
    /// Counter name to its value on this label, already formatted.
    pub counters: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    /// The label is wrong and should not be printed.
    Stop,
    /// It will print, but may not scan or look right.
    Care,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub level: Level,
    pub object: Option<String>,
    pub code: &'static str,
    pub message: String,
    pub hint: String,
}
impl Issue {
    pub fn new(level: Level, object: Option<&str>, code: &'static str, message: impl Into<String>, hint: impl Into<String>) -> Self {
        Issue { level, object: object.map(str::to_owned), code, message: message.into(), hint: hint.into() }
    }
}
