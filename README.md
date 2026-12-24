<p align="center"><img src="assets/logo.svg" width="96" alt=""></p>
<h1 align="center">Tagpress</h1>
<p align="center">Design labels and barcodes at their true size, fill them from a list, and check them before you print.</p>
<p align="center"><a href="LICENSE"><img src="https://img.shields.io/badge/licence-AGPL--3.0--only-blue" alt="Licence: AGPL-3.0-only"></a></p>

![The check screen: a food label, what is wrong with it, and its barcode damaged in seven ways](docs/screenshots/check.png)

Tagpress is a free Windows desktop app for small shops, makers, food producers and warehouses. Most label programs print whatever you draw. Tagpress also tells you what is wrong with it: a barcode that will not survive a smudge, letters that are too small, an allergen the label leaves out.

It works offline, needs no account and sends nothing anywhere.

## What it does

- **Design in real millimetres or inches.** Text, shapes, pictures, symbols, layers and snapping. Twelve ready-made labels to start from.
- **Barcodes that scan.** Code 128, GS1-128, EAN, UPC, ITF, Code 39, QR and Data Matrix, with check digits, clear space and bars on whole printer dots.
- **Lists.** Fill labels from CSV, Excel or pasted rows, with counters, dates, prices and conditions.
- **The check.** Reads every barcode back, damages it in seven ways to see when it stops reading, and compares food labels with EU, UK and US rules, with a link to each rule.
- **Sheets and rolls.** Avery, Zebra, DYMO, Brother and your own sizes, a start position for used sheets, and a correction for each printer.
- **Printing.** Any Windows printer, plus ZPL and TSPL over the network, through a USB printer queue or to a file. PDF and PNG export.
- **History.** Print the same again, and find which labels carried a batch number.

| Design | Print |
|---|---|
| ![The designer with a label, its layers and the roll of records](docs/screenshots/designer.png) | ![Six labels set out on an A4 sheet](docs/screenshots/print.png) |

![Your labels and the ready-made ones](docs/screenshots/labels.png)

## Download

Installers appear on the [releases page](https://github.com/fabwaseem/tagpress/releases). They are not signed, so Windows shows a warning the first time. The [guide](docs/GUIDE.md) says what to do.

| System | State |
|---|---|
| Windows 10 and 11, 64-bit | Supported |
| Linux, macOS | Not supported yet; contributions are welcome. Printing needs a CUPS version of [`src-tauri/src/platform`](src-tauri/src/platform) |

## Please know

- This is a first release. It has been tested with files, Microsoft Print to PDF and independent barcode and ZPL readers, **not yet on real label printers**. Print one label, measure it and scan it before you print a roll.
- The food check is not legal advice. It does not know your recipe or special local rules, and knows allergen words in English, German and French only.
- Weak, Fair and Strong are Tagpress's own words for a barcode, not an ISO 15416 or 15415 grade.
- EAN, UPC and GS1 numbers for shops must come from GS1.

## Build from source

You need Node 22 or newer, pnpm, Rust with the MSVC tools, and WebView2 (part of Windows 11).

```powershell
pnpm install
pnpm tauri dev
```

`pnpm tauri build` makes the installer. Tests and tools are described in the [guide](docs/GUIDE.md#development).

## Contributing

Bug reports from people with real label printers are the most useful help. See [CONTRIBUTING.md](CONTRIBUTING.md), [SUPPORT.md](SUPPORT.md) and [SECURITY.md](SECURITY.md).

## Licence

Copyright © 2026 [Waseem Anjum](https://fabwaseem.com/). Tagpress is free software under the [GNU Affero General Public License, version 3 only](LICENSE). Software and fonts by others keep their own licences, listed in [THIRD-PARTY.md](THIRD-PARTY.md).
