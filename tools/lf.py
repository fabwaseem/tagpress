# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

"""Give every text file of the project plain line endings."""
import pathlib
root = pathlib.Path(__file__).resolve().parent.parent
skip = {"node_modules", "target", "dist", ".fixtures", "release", "icons", "gen", ".dev-keys"}
for p in root.rglob("*"):
    if p.is_file() and not skip & set(p.relative_to(root).parts) and p.suffix in {".rs", ".ts", ".tsx", ".css", ".json", ".toml", ".md", ".html", ".mjs", ".py", ".svg", ".yaml", ".ps1"}:
        b = p.read_bytes()
        if b"\r\n" in b:
            p.write_bytes(b.replace(b"\r\n", b"\n"))
            print(p.relative_to(root))
