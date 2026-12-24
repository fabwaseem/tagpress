# Tagpress guide

## Install

1. Download the installer from the [releases page](https://github.com/fabwaseem/tagpress/releases).
2. To check the file, compare the result of this command with the checksum on the release page:

   ```powershell
   Get-FileHash .\Tagpress_0.1.0_x64-setup.exe
   ```

3. Run it. Windows may say "Windows protected your PC", because the installer is not signed. If the checksum matches, choose **More info**, then **Run anyway**.

It installs for your Windows account only and needs no administrator. If WebView2 is missing, the installer gets it from Microsoft.

## Your first label

1. Pick a ready-made label. It opens with sample products.
2. Click a text to change it. `{Name}` puts in the column "Name" of your list.
3. Under **Records**, import a CSV or Excel file, paste rows, or type them.
4. Under **Check**, see what is wrong. Many findings have a button that corrects them.
5. Under **Print**, choose the printer and how many of each.

`Ctrl K` finds any command. `F1` lists the shortcuts.

## Printers

**Office printers** use their Windows driver. If the printer has no paper of the label's size, labels are set out on A4 or Letter with cutting lines. Print at 100 %.

**Label printers** that understand ZPL (Zebra) or TSPL (TSC and others): on the Print screen, add a label printer and give its network address, its Windows queue or a file. Set the sharpness it really has, usually 203 or 300 dpi.

**Lining up:** open the printer's settings, print a test, measure it with a ruler and type what you read. The correction belongs to that printer.

**Part-used sheets:** click the first free place on the sheet.

## The check

| Part | What it does |
|---|---|
| Barcodes | Draws every label as the printer would and reads each code back |
| Wear | Takes the weakest code and adds ink spread, faint print, dead dots, scratches, blur, curve and dirt |
| Food | Looks for what EU, UK or US rules ask for, measures the letters, and compares the ingredients with the allergens shown |
| History | Says when the allergens of a product changed since its last print |
| Photo | Reads a photo or scan of a printed label and finds its row |

It reads only what is on the label. It is not legal advice.

## Privacy

There is no account, telemetry or update check. Labels, lists, pictures and history are in one database in `%APPDATA%\com.tagpress.desktop`. It is not encrypted: anyone who can use your Windows account can read it.

These are the only ways out to a network:

| What | When | Where to |
|---|---|---|
| Printing | You print to a printer set up by address | The address and port you typed |
| Links | You click a rule, the website or the source code | Your browser |
| WebView2 | The installer, only if the PC has none | Microsoft |

**Settings, Your data** saves a backup and brings it back. The backup leaves the print history out. Uninstalling may leave the data folder; delete it yourself if you want it gone.

## Questions

**The label is a little too big or small.** Turn off "Fit to page" in the printer driver, then line the printer up.

**A barcode is called weak.** Make it larger, or choose a sharper printer setting. Red and pale bars do not scan.

**The price or the accents look wrong after an import.** Import the file again and look at the preview before accepting it.

**Can I use the sample barcode numbers?** No. They are examples. Numbers for shops come from GS1.

**May I sell what I print?** Yes. The licence covers the program, not your labels. Care symbols may be trademarks of GINETEX in your country.

## Development

Tauri 2, Rust and React. One scene (`src-tauri/src/core/scene.rs`) feeds the screen, PDF, PNG, Windows printing, ZPL and TSPL, so they cannot disagree.

| Folder | Holds |
|---|---|
| `src` | The interface |
| `src-tauri/src/core` | Labels, barcodes, text, the check. No access to files or printers |
| `src-tauri/src/engine` | Print jobs, printers, exports |
| `src-tauri/src/platform` | Everything written for Windows |
| `e2e`, `tools` | Tests that drive the real app, and helpers |

| Command | Does |
|---|---|
| `tools/checks.ps1` | Types, lint, unit tests, clippy and Rust tests |
| `tools/e2e.ps1` | Drives the real app. `pnpm dev` must be running |
| `node tools/proof.mjs` | After the Rust tests: reads their labels with zxing-cpp, Zebrash and MuPDF |
| `python tools/notices.py` | Rebuilds `THIRD-PARTY.md` |

The PDF tests need Python with `pymupdf`. It is a test tool and is not shipped. `TAGPRESS_DATA_DIR` chooses another data folder, and `TAGPRESS_SAFE_PRINTING=1` holds printing to Microsoft Print to PDF, files and this computer.
